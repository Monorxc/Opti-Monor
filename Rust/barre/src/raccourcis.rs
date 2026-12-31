//! Le reste des raccourcis de Windows qui mouraient avec l'Explorateur. `touches` les demande et les rend avec les siens ; ici, ce que chacun fait.
//!
//! Trois sortes de réponses : la nôtre, tout de suite ; un outil de Windows qui s'ouvre encore ; et, pour ce que seul l'Explorateur sait faire
//! (dictée, widgets…), il revient un moment et la même touche lui est rejouée. Les bureaux virtuels partent avec lui : la barre a les siens (`bureaux`).
//! Le tableau complet, touche par touche, est en bas de ce fichier et dans la notice ; un essai vérifie que les trois se suivent.
use crate::avis::Clic;
use crate::barre::Cible;
use crate::langue::t;
use crate::panneau::Detail;
use crate::ranger::Fleche;
use crate::reglages::Genre;
use crate::saisie::{self, Sorte};
use crate::touches::{self, Touche};
use crate::{alttab, avec, bureaux_ici, capture, fenetres, interface, materiel, menu_x, noter, ranger, sous_la_souris, T_AILLEURS, T_BASCULE};
use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Autre {
    MenuX,
    /// `choisir`, `tout` ou `devant` (voir `capture`).
    Capture(&'static str),
    /// Toutes les fenêtres, et la liste reste ouverte.
    Fenetres,
    Calendrier,
    /// La liste des notifications récentes.
    Notifications,
    Icones,
    Programmes,
    Zones,
    /// La moitié du haut, ou celle du bas.
    Moitie(bool),
    /// Réduire toutes les autres, puis les remettre.
    Seule,
    Remettre,
    /// Le bureau, tant que la touche Windows est tenue.
    CoupDOeil,
    /// Le programme numéro n : nouvelle fenêtre, en administrateur, sa dernière fenêtre, son menu.
    Neuve(usize),
    Admin(usize),
    Derniere(usize),
    Menu(usize),
    Ouvrir(&'static str),
    /// Les émojis, ou l'historique du presse-papiers.
    Saisie(Sorte),
    /// Seul l'Explorateur sait le faire : il revient, puis reçoit la même touche.
    Rejouer(u32, u16),
    /// Les bureaux de la barre : un de plus, fermer celui-ci, celui d'à côté (vrai : à droite), y emporter la fenêtre de devant.
    BureauNeuf,
    BureauFerme,
    BureauVoisin(bool),
    BureauEmporte(bool),
}
use Autre::*;

/// Demandés à Windows par `touches`, avec les siens.
pub fn liste() -> Vec<(HOT_KEY_MODIFIERS, VIRTUAL_KEY, Touche)> {
    let (w, maj, ctrl, alt) = (MOD_WIN, MOD_WIN | MOD_SHIFT, MOD_WIN | MOD_CONTROL, MOD_WIN | MOD_ALT);
    let rien = HOT_KEY_MODIFIERS(0);
    let mut v: Vec<(HOT_KEY_MODIFIERS, VIRTUAL_KEY, Autre)> = vec![
        (w, VK_X, MenuX),
        (w, VK_TAB, Fenetres),
        (MOD_CONTROL | MOD_ALT, VK_TAB, Fenetres),
        (w, VK_N, Notifications),
        (alt, VK_D, Calendrier),
        (w, VK_B, Icones),
        (w, VK_T, Programmes),
        (w, VK_Z, Zones),
        (alt, VK_UP, Moitie(true)),
        (alt, VK_DOWN, Moitie(false)),
        (w, VK_HOME, Seule),
        (maj, VK_M, Remettre),
        (w, VK_OEM_COMMA, CoupDOeil),
        (rien, VK_SNAPSHOT, Capture(capture::CHOISIR)),
        (w, VK_SNAPSHOT, Capture(capture::TOUT)),
        (alt, VK_SNAPSHOT, Capture(capture::DEVANT)),
        (w, VK_V, Saisie(Sorte::Presse)),
        (w, VK_OEM_PERIOD, Saisie(Sorte::Emojis)),
        (w, VK_OEM_1, Saisie(Sorte::Emojis)),
        (w, VK_PAUSE, Ouvrir("ms-settings:about")),
        (ctrl, VK_N, Ouvrir("ms-settings:easeofaccess-narrator")),
        (ctrl, VK_O, Ouvrir("osk.exe")),
        (ctrl, VK_Q, Ouvrir("ms-quick-assist:")),
        (ctrl, VK_L, Ouvrir("LiveCaptions.exe")),
        (ctrl, VK_S, Ouvrir("voiceaccess.exe")),
        (ctrl, VK_M, Ouvrir("ms-settings:easeofaccess-magnifier")),
        (ctrl, VK_D, BureauNeuf),
        (ctrl, VK_LEFT, BureauVoisin(false)),
        (ctrl, VK_RIGHT, BureauVoisin(true)),
        (ctrl, VK_F4, BureauFerme),
        (ctrl | MOD_SHIFT, VK_LEFT, BureauEmporte(false)),
        (ctrl | MOD_SHIFT, VK_RIGHT, BureauEmporte(true)),
    ];
    let a_lui = [
        (w, VK_H),
        (w, VK_W),
        (w, VK_F),
        (w, VK_F1),
        (w, VK_G),
        (alt, VK_G),
        (alt, VK_R),
        (alt, VK_M),
        (alt, VK_T),
        (alt, VK_B),
        (alt, VK_K),
        (maj, VK_R),
        (maj, VK_T),
        (ctrl, VK_C),
        (ctrl, VK_F),
        (alt, VK_F),
    ];
    v.extend(a_lui.map(|(m, k)| (m, k, Rejouer(m.0, k.0))));
    // La touche Office de certains claviers : ces quatre-là ensemble, et une lettre.
    let office = MOD_WIN | MOD_CONTROL | MOD_ALT | MOD_SHIFT;
    v.extend([VK_D, VK_L, VK_N, VK_O, VK_P, VK_T, VK_W, VK_X, VK_Y].map(|k| (office, k, Rejouer(office.0, k.0))));
    // La dixième est sur le 0, comme dans Windows.
    for n in 0..10 {
        let k = VIRTUAL_KEY(VK_0.0 + (n as u16 + 1) % 10);
        v.extend([(maj, k, Neuve(n)), (ctrl, k, Derniere(n)), (alt, k, Menu(n)), (ctrl | MOD_SHIFT, k, Admin(n))]);
    }
    let mut v: Vec<_> = v.into_iter().map(|(m, k, a)| (m, k, Touche::Autre(a))).collect();
    v.extend([(w, VK_0, Touche::Programme(9)), (alt, VK_LEFT, Touche::Ranger(Fleche::Gauche, false)), (alt, VK_RIGHT, Touche::Ranger(Fleche::Droite, false))]);
    v
}
/// Impr. écran n'ouvre la capture que si la personne l'a laissée faire dans les Paramètres ; sinon Windows copie l'écran lui-même.
pub fn voulue(t: Touche, avec: HOT_KEY_MODIFIERS) -> bool {
    if t != Touche::Autre(Capture(capture::CHOISIR)) || avec.0 != 0 {
        return true;
    }
    let (mut v, mut l) = (1u32, 4u32);
    // Absent : allumé, comme dans Windows 11.
    let lu = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Control Panel\\Keyboard"), w!("PrintScreenKeyForSnippingEnabled"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut l)) };
    lu.is_err() || v != 0
}
/// « Win + Maj + S », pour le journal.
pub fn nom(avec: HOT_KEY_MODIFIERS, k: VIRTUAL_KEY) -> String {
    let mut v: Vec<String> = [(MOD_WIN, "Win"), (MOD_CONTROL, "Ctrl"), (MOD_ALT, "Alt"), (MOD_SHIFT, "Maj")].iter().filter(|m| avec.contains(m.0)).map(|m| m.1.to_string()).collect();
    v.push(char::from_u32(k.0 as u32).filter(char::is_ascii_alphanumeric).filter(|_| k.0 < 0x5b).map_or_else(|| format!("touche {:#x}", k.0), |c| c.to_string()));
    v.join(" + ")
}

pub fn faire(a: Autre) -> Option<Result<()>> {
    let ici = sous_la_souris();
    // Par-dessus un jeu, l'Explorateur ne revient pas pour une touche effleurée ; la Game Bar est faite pour ça, elle.
    let jeu = avec(ici, |b| b.cachee).unwrap_or(false);
    match a {
        MenuX => Some(menu_x::ouvrir(ici, true)),
        Capture(quoi) => {
            capture::demander(quoi);
            None
        }
        Fenetres => avec(ici, |b| toutes_les_fenetres(b)),
        Notifications if jeu => None,
        Notifications => {
            crate::notifications::basculer(ici);
            None
        }
        Calendrier if jeu => None,
        Calendrier => {
            let montre = avec(ici, |b| {
                let avant = b.panneau.ouvert;
                b.fermer_recherche()?;
                b.ouvrir(Detail::Ilot(Genre::Heure))?;
                if b.panneau.ouvert.is_some() {
                    b.compter(T_AILLEURS, 60);
                }
                Ok(avant.is_some() || b.panneau.ouvert.is_some())
            })?;
            // L'heure n'est pas sur cette barre : le vrai volet, alors.
            Some(montre.map(|m| if !m { rendre_et_rejouer(MOD_WIN.0, VK_N.0) }))
        }
        Icones => Some(icones(ici)),
        Programmes => Some(programmes(ici)),
        Zones => Some(zones(ici)),
        Moitie(haut) => {
            ranger::zone(unsafe { GetForegroundWindow() }, (0, if haut { 1 } else { 2 }));
            None
        }
        Seule => {
            une_seule();
            None
        }
        Remettre => {
            for f in fenetres::toutes().into_iter().rev().filter(|f| fenetres::compte(fenetres::h(*f)) && reduite(*f)) {
                let _ = unsafe { ShowWindowAsync(fenetres::h(f), SW_SHOWNOACTIVATE) };
            }
            None
        }
        CoupDOeil if jeu => None,
        CoupDOeil => {
            // Rien à écarter : le bureau se voit déjà.
            if fenetres::toutes().into_iter().any(|f| fenetres::compte(fenetres::h(f)) && !reduite(f)) {
                touches::montrer_le_bureau();
                unsafe { SetTimer(None, 0, 60, Some(fin_du_coup_d_oeil)) };
            }
            None
        }
        Neuve(n) | Admin(n) => avec(ici, |b| {
            if let Some(e) = b.entrees.get(n) {
                let q = if matches!(a, Admin(_)) && !e.chemin.is_empty() { format!("{}{}", fenetres::ADMIN, e.chemin) } else { e.nouvelle_fenetre() };
                b.ouvrir_programme(&q);
            }
            Ok(())
        }),
        Derniere(n) => avec(ici, |b| match b.entrees.get(n).map(|e| e.fenetres.first().copied()) {
            Some(Some(f)) => b.mettre_devant(f),
            Some(None) => b.agir_sur(Cible::Programme(n)),
            None => Ok(()),
        }),
        Menu(n) => Some(menu_du_programme(ici, n)),
        Ouvrir(q) => avec(ici, |b| if !(jeu && q.starts_with("ms-")) { b.ouvrir_programme(q) }).map(Ok),
        Saisie(_) if jeu => None,
        Saisie(s) => Some(saisie::basculer(s)),
        Rejouer(_, k) if jeu && ![VK_G.0, VK_R.0, VK_M.0, VK_T.0].contains(&k) => None,
        Rejouer(m, k) => {
            rendre_et_rejouer(m, k);
            None
        }
        BureauNeuf | BureauFerme | BureauVoisin(_) | BureauEmporte(_) => {
            // Une liste ouverte montrerait des fenêtres qui viennent de partir.
            avec(ici, |b| b.fermer_bascule());
            match a {
                BureauNeuf => bureaux_ici::creer(),
                BureauFerme => bureaux_ici::fermer(None),
                BureauVoisin(droite) => bureaux_ici::a_cote(droite),
                BureauEmporte(droite) => bureaux_ici::emporter(droite),
                _ => {}
            }
            None
        }
    }
}
fn reduite(f: isize) -> bool {
    unsafe { IsIconic(fenetres::h(f)) }.as_bool()
}

// ------------------------------------------------------------ La touche rejouée ------

const TOUCHE: &str = "touche:";
/// La fenêtre où la personne écrivait ou jouait en appuyant : c'est là que la dictée doit écrire.
static ECRIVAIT: AtomicIsize = AtomicIsize::new(0);
fn rendre_et_rejouer(m: u32, k: u16) {
    // Seulement pour ce qui sert à cette fenêtre : devant elle, l'aide ou les widgets s'ouvriraient cachés.
    let touche = VIRTUAL_KEY(k);
    let pour_elle = m == (MOD_WIN | MOD_ALT).0 && touche != VK_F || m == MOD_WIN.0 && [VK_H, VK_G].contains(&touche);
    ECRIVAIT.store(if pour_elle { unsafe { GetForegroundWindow() }.0 as isize } else { 0 }, Ordering::Relaxed);
    interface::faire_revenir_pour(&format!("{TOUCHE}{m}:{k}"));
}
/// Ce que `Commun::ouvrir` va ouvrir, ou rien si c'est déjà fait autrement.
pub fn detourner(quoi: &str) -> Option<&str> {
    if let Some((m, k)) = quoi.strip_prefix(TOUCHE).and_then(|q| q.split_once(':')) {
        if let (Ok(m), Ok(k)) = (m.parse(), k.parse()) {
            *A_REJOUER.lock().unwrap_or_else(|e| e.into_inner()) = Some((m, k, Instant::now()));
            unsafe { SetTimer(None, 0, 150, Some(rejouer)) };
        }
        return None;
    }
    // Sans l'Explorateur, l'outil de Microsoft se lance mais ne montre rien.
    if interface::tenue() && quoi.starts_with("ms-screenclip:") {
        capture::demander(capture::CHOISIR);
        return None;
    }
    Some(quoi)
}
static A_REJOUER: Mutex<Option<(u32, u16, Instant)>> = Mutex::new(None);
/// L'Explorateur reprend ses touches quelques secondes après son retour : rejouée trop tôt, la nôtre se perdrait.
unsafe extern "system" fn rejouer(_: HWND, _: u32, moi: usize, _: u32) {
    const ESSAI: i32 = 99;
    const TROP: Duration = Duration::from_secs(8);
    let mut g = A_REJOUER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((m, k, depuis)) = *g {
        let libre = RegisterHotKey(None, ESSAI, HOT_KEY_MODIFIERS(m) | MOD_NOREPEAT, k as u32).map(|_| UnregisterHotKey(None, ESSAI)).is_ok();
        if libre && depuis.elapsed() < TROP {
            return;
        }
        // En revenant, l'Explorateur met son bureau devant. Un tour de plus, pour que l'autre fenêtre ait repris le clavier.
        let avant = ECRIVAIT.swap(0, Ordering::Relaxed);
        if avant != 0 && au_bureau(GetForegroundWindow()) && !au_bureau(fenetres::h(avant)) && IsWindow(Some(fenetres::h(avant))).as_bool() {
            #[cfg(not(feature = "scenario"))]
            taper(&[une(PERSONNE, false), une(PERSONNE, true)]); // Windows laisse passer devant qui vient d'appuyer
            let _ = SetForegroundWindow(fenetres::h(avant));
            return;
        }
        if libre {
            noter(&format!("{} : Windows n'a rien pour cette touche sur ce PC", nom(HOT_KEY_MODIFIERS(m), VIRTUAL_KEY(k))));
        } else {
            appuyer(HOT_KEY_MODIFIERS(m), VIRTUAL_KEY(k));
        }
    }
    *g = None;
    let _ = KillTimer(None, moi);
}
/// Rien devant, ou une fenêtre de l'Explorateur qui n'est pas un dossier.
pub fn au_bureau(f: HWND) -> bool {
    f.is_invalid() || {
        let mut n = [0u16; 32];
        let l = unsafe { GetClassNameW(f, &mut n) } as usize;
        matches!(String::from_utf16_lossy(&n[..l]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd")
    }
}
/// Une touche qui n'existe pas.
#[cfg(not(feature = "scenario"))]
const PERSONNE: VIRTUAL_KEY = VIRTUAL_KEY(0xe8);
pub fn une(k: VIRTUAL_KEY, monte: bool) -> INPUT {
    let plus = if k == VK_LWIN { KEYEVENTF_EXTENDEDKEY } else { KEYBD_EVENT_FLAGS(0) };
    INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, dwFlags: if monte { plus | KEYEVENTF_KEYUP } else { plus }, ..Default::default() } } }
}
/// Faux : Windows les a refusées.
#[cfg(not(feature = "scenario"))]
pub fn taper(v: &[INPUT]) -> bool {
    unsafe { SendInput(v, size_of::<INPUT>() as i32) == v.len() as u32 }
}
#[cfg(feature = "scenario")]
pub fn taper(v: &[INPUT]) -> bool {
    crate::scenario::noter_ouverture(&format!("{} touches", v.len()));
    true
}
fn appuyer(avec: HOT_KEY_MODIFIERS, k: VIRTUAL_KEY) {
    #[cfg(feature = "scenario")]
    crate::scenario::noter_ouverture(&nom(avec, k));
    #[cfg(not(feature = "scenario"))]
    {
        let tenues: Vec<_> = [(MOD_WIN, VK_LWIN), (MOD_CONTROL, VK_CONTROL), (MOD_ALT, VK_MENU), (MOD_SHIFT, VK_SHIFT)].into_iter().filter(|m| avec.contains(m.0)).map(|m| m.1).chain([k]).collect();
        // `PERSONNE` avant de relâcher Windows : sinon, son menu Démarrer s'ouvre parfois en plus.
        let monter = tenues.iter().rev().enumerate().flat_map(|(n, k)| [(n == 1).then(|| une(PERSONNE, false)), (n == 1).then(|| une(PERSONNE, true)), Some(une(*k, true))]).flatten();
        let v: Vec<INPUT> = tenues.iter().map(|k| une(*k, false)).chain(monter).collect();
        taper(&v);
    }
}

// ------------------------------------------------------------------ Les nôtres ------

/// La liste d'Alt + Tab, qui reste ouverte : flèches et Entrée, ou un clic. Un second appui la referme.
fn toutes_les_fenetres(b: &mut crate::barre::Barre) -> Result<()> {
    if b.bascule.is_some() {
        return b.fermer_bascule();
    }
    let h = fenetres::h;
    let devant = unsafe { GetForegroundWindow() };
    if fenetres::compte(devant) {
        b.c.passee_devant(devant.0 as isize);
    }
    let v = fenetres::toutes().into_iter().filter(|f| fenetres::listee(h(*f)) && !fenetres::a_nous(h(*f))).collect();
    let v = alttab::recentes(v, &b.c.recentes.borrow());
    if v.is_empty() {
        return Ok(());
    }
    let _ = (b.fermer_apercu(), b.fermer_panneau(), b.fermer_recherche());
    b.montrer_bascule(v, 0)?;
    // Personne ne tient Alt : rien ne doit choisir à sa place.
    b.arreter(T_BASCULE);
    Ok(())
}
/// Windows + B : les icônes près de l'heure, celles de la flèche comprises.
fn icones(ici: HWND) -> Result<()> {
    let Some(v) = avec(ici, |b| {
        let une = |a: &crate::avis::Avis, c: Cible| {
            let p = b.place_de(c);
            (a.clone(), POINT { x: p.cx() as i32, y: (p.y + p.h / 2.0) as i32 })
        };
        b.avis.iter().enumerate().map(|(n, a)| une(a, Cible::Avis(n))).chain(b.caches.iter().map(|a| une(a, Cible::Caches))).collect::<Vec<_>>()
    }) else {
        return Ok(());
    };
    let noms = v.iter().map(|(a, _)| (nom_de_l_icone(&a.texte, &a.chemin), false)).collect::<Vec<_>>();
    if let Some((a, p)) = menu_x::choisir(ici, Cible::Ilot(Genre::Avis), &noms)?.and_then(|n| v.get(n)) {
        avec(ici, |b| b.suivi_avis.cliquer(a, Clic::Gauche, *p));
    }
    Ok(())
}
/// Sa bulle peut avoir plusieurs lignes, ou être vide.
fn nom_de_l_icone(texte: &str, chemin: &str) -> String {
    let l = texte.lines().map(str::trim).find(|l| !l.is_empty()).map(|l| l.chars().take(60).collect());
    l.unwrap_or_else(|| std::path::Path::new(chemin).file_stem().map_or_else(|| "?".into(), |n| n.to_string_lossy().into_owned()))
}
/// Windows + T : les programmes de la barre.
fn programmes(ici: HWND) -> Result<()> {
    let Some(noms) = avec(ici, |b| {
        let e = b.entrees.clone();
        e.iter().map(|e| (b.nom_de(e), e.fenetres.contains(&b.devant))).collect::<Vec<_>>()
    }) else {
        return Ok(());
    };
    match menu_x::choisir(ici, Cible::Ilot(Genre::Programmes), &noms)? {
        Some(n) => avec(ici, |b| b.agir_sur(Cible::Programme(n))).unwrap_or(Ok(())),
        None => Ok(()),
    }
}
/// Windows + Z : où mettre la fenêtre de devant.
fn zones(ici: HWND) -> Result<()> {
    let f = unsafe { GetForegroundWindow() };
    if !fenetres::compte(f) {
        return Ok(());
    }
    let v = [
        (t("Moitié gauche"), (1, 0)),
        (t("Moitié droite"), (2, 0)),
        (t("Moitié du haut"), (0, 1)),
        (t("Moitié du bas"), (0, 2)),
        (t("Coin en haut à gauche"), (1, 1)),
        (t("Coin en haut à droite"), (2, 1)),
        (t("Coin en bas à gauche"), (1, 2)),
        (t("Coin en bas à droite"), (2, 2)),
    ];
    let mut noms: Vec<_> = v.iter().map(|z| (z.0.to_string(), false)).collect();
    noms.push((t("Tout l'écran").to_string(), unsafe { IsZoomed(f) }.as_bool()));
    match menu_x::choisir(ici, Cible::Ilot(Genre::Programmes), &noms)? {
        Some(n) if n < v.len() => ranger::zone(f, v[n].1),
        Some(_) => _ = unsafe { ShowWindowAsync(f, SW_MAXIMIZE) },
        None => {}
    }
    Ok(())
}
/// Windows + Alt + numéro : les listes récentes de chaque programme sont dans l'Explorateur. Reste ce que la barre sait faire.
fn menu_du_programme(ici: HWND, n: usize) -> Result<()> {
    let Some(Some((e, nom, epingle))) = avec(ici, |b| {
        let e = b.entrees.get(n).cloned()?;
        let epingle = b.epingles.iter().any(|x| x.cle.eq_ignore_ascii_case(&e.cle) || !x.chemin.is_empty() && x.chemin.eq_ignore_ascii_case(&e.chemin));
        Some((e.clone(), b.nom_de(&e), epingle))
    }) else {
        return Ok(());
    };
    let mut v = vec![(nom, false), (if epingle { t("Désépingler de la barre") } else { t("Épingler à la barre") }.to_string(), false)];
    if !e.fenetres.is_empty() {
        v.push((if e.fenetres.len() > 1 { t("Fermer toutes les fenêtres") } else { t("Fermer la fenêtre") }.to_string(), false));
    }
    let choix = menu_x::choisir(ici, Cible::Programme(n), &v)?;
    avec(ici, |b| match choix {
        Some(0) => {
            b.ouvrir_programme(&e.nouvelle_fenetre());
            Ok(())
        }
        // La barre a pu changer pendant que le menu était ouvert.
        Some(1) => b.entrees.iter().position(|x| x.id == e.id).map_or(Ok(()), |n| b.epingler(n)),
        Some(_) => {
            e.fenetres.iter().for_each(|f| b.fermer_fenetre(*f));
            Ok(())
        }
        None => Ok(()),
    })
    .unwrap_or(Ok(()))
}
/// Windows + Espace : Windows garde la touche, et prévient seulement qui tient sa barre. Avec Maj, dans l'autre sens.
pub fn langue(envers: bool) {
    let devant = unsafe { GetForegroundWindow() }.0 as isize;
    let (v, ici) = (materiel::claviers(), materiel::clavier_de(devant));
    let n = v.iter().position(|k| *k == ici).map_or(0, |n| (n + if envers { v.len() - 1 } else { 1 }) % v.len());
    if let Some(k) = v.get(n).filter(|_| v.len() > 1) {
        materiel::changer_de_clavier(devant, *k);
        capture::dire_a_part(&materiel::en_entier(*k));
    }
}
/// Windows + Origine.
fn une_seule() {
    static REDUITES: Mutex<Vec<isize>> = Mutex::new(vec![]);
    let mut r = REDUITES.lock().unwrap_or_else(|e| e.into_inner());
    let devant = unsafe { GetForegroundWindow() }.0 as isize;
    let autres: Vec<isize> = fenetres::toutes().into_iter().filter(|f| *f != devant && fenetres::compte(fenetres::h(*f)) && !reduite(*f)).collect();
    r.retain(|f| reduite(*f));
    if autres.is_empty() {
        // De la plus basse à la plus haute, pour retrouver le même ordre.
        r.drain(..).rev().for_each(|f| _ = unsafe { ShowWindowAsync(fenetres::h(f), SW_SHOWNOACTIVATE) });
        return;
    }
    for f in autres {
        if unsafe { GetWindowLongPtrW(fenetres::h(f), GWL_STYLE) } as u32 & WS_MINIMIZEBOX.0 != 0 && unsafe { ShowWindowAsync(fenetres::h(f), SW_SHOWMINNOACTIVE) }.as_bool() {
            r.push(f);
        }
    }
}
unsafe extern "system" fn fin_du_coup_d_oeil(_: HWND, _: u32, moi: usize, _: u32) {
    if [VK_LWIN, VK_RWIN].iter().all(|k| GetAsyncKeyState(k.0 as i32) >= 0) {
        let _ = KillTimer(None, moi);
        touches::montrer_le_bureau();
    }
}

/// Les touches de plus de certains claviers : elles arrivent ici quand aucun programme n'en a voulu.
pub fn du_clavier(commande: u32) -> Result<()> {
    use windows::Win32::System::SystemServices::*;
    if APPCOMMAND_ID(commande) == APPCOMMAND_BROWSER_SEARCH {
        return crate::chercher_ici().unwrap_or(Ok(()));
    }
    let q = match APPCOMMAND_ID(commande) {
        APPCOMMAND_LAUNCH_APP1 => crate::dossier::CE_PC.to_string(),
        APPCOMMAND_LAUNCH_APP2 => "calculator:".into(),
        APPCOMMAND_LAUNCH_MAIL => "mailto:".into(),
        APPCOMMAND_LAUNCH_MEDIA_SELECT => "mswindowsmusic:".into(),
        APPCOMMAND_BROWSER_HOME | APPCOMMAND_BROWSER_FAVORITES => match materiel::navigateur() {
            Some(n) => n,
            None => return Ok(()),
        },
        _ => return Ok(()),
    };
    // Du Store, elles se lancent sans rien montrer tant que l'Explorateur n'est pas là.
    if interface::tenue() && matches!(q.as_str(), "calculator:" | "mswindowsmusic:") {
        interface::faire_revenir_pour(&q);
    } else {
        avec(crate::chef(), |b| b.ouvrir_programme(&q));
    }
    Ok(())
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Qui répond à cette touche pendant le remplacement.
    #[derive(Clone, Copy, PartialEq, Debug)]
    enum Qui {
        /// Une ligne de `touches::liste`.
        Nous(HOT_KEY_MODIFIERS, VIRTUAL_KEY),
        /// Un autre endroit de la barre : la touche Windows seule, Alt + Tab, les touches de plus du clavier.
        Barre,
        /// Windows y répond encore sans l'Explorateur, vu sur Windows 11.
        Windows,
        /// Windows la garde sans plus rien en faire. Le reste de la ligne dit quoi faire à la place.
        Morte,
        /// Aucun effet sur ce genre de PC, même avec l'Explorateur.
        SansObjet,
    }
    use Qui::*;
    const W: HOT_KEY_MODIFIERS = MOD_WIN;
    const M: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_SHIFT.0);
    const C: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_CONTROL.0);
    const A: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_ALT.0);
    const CM: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_CONTROL.0 | MOD_SHIFT.0);
    const RIEN: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(0);
    const OFFICE: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_WIN.0 | MOD_CONTROL.0 | MOD_ALT.0 | MOD_SHIFT.0);
    const CA: HOT_KEY_MODIFIERS = HOT_KEY_MODIFIERS(MOD_CONTROL.0 | MOD_ALT.0);
    /// Tous les raccourcis de la page de Microsoft que l'Explorateur, Windows ou un de ses programmes tient. Ceux des dossiers, des textes et des
    /// fenêtres (Ctrl + C, Alt + F4…) sont faits par chaque programme.
    const TABLEAU: &[(&str, Qui)] = &[
        ("Windows", Barre),
        ("Ctrl + Échap", Barre),
        ("Windows + A", Windows),
        ("Windows + Alt + B", Nous(A, VK_B)),
        ("Windows + B", Nous(W, VK_B)),
        ("Windows + C", Windows),
        ("Windows + Ctrl + C", Nous(C, VK_C)),
        ("Windows + D", Nous(W, VK_D)),
        ("Windows + Alt + D", Nous(A, VK_D)),
        ("Windows + E", Nous(W, VK_E)),
        ("Windows + F", Nous(W, VK_F)),
        ("Windows + Ctrl + F", Nous(C, VK_F)),
        ("Windows + G", Nous(W, VK_G)),
        ("Windows + Alt + G", Nous(A, VK_G)),
        ("Windows + Alt + R", Nous(A, VK_R)),
        ("Windows + Alt + M", Nous(A, VK_M)),
        ("Windows + Alt + T", Nous(A, VK_T)),
        ("Windows + Alt + Impr. écran", Nous(A, VK_SNAPSHOT)),
        ("Windows + H", Nous(W, VK_H)),
        ("Windows + I", Nous(W, VK_I)),
        ("Windows + J", SansObjet),
        ("Windows + K", Windows),
        ("Windows + Alt + K", Nous(A, VK_K)),
        ("Windows + L", Windows),
        ("Windows + M", Nous(W, VK_M)),
        ("Windows + Maj + M", Nous(M, VK_M)),
        ("Windows + N", Nous(W, VK_N)),
        ("Windows + Ctrl + N", Nous(C, VK_N)),
        ("Windows + O", Windows),
        ("Windows + Ctrl + O", Nous(C, VK_O)),
        ("Windows + P", Windows),
        ("Windows + Ctrl + Q", Nous(C, VK_Q)),
        ("Windows + R", Nous(W, VK_R)),
        ("Windows + Maj + R", Nous(M, VK_R)),
        ("Windows + S", Nous(W, VK_S)),
        ("Windows + Q", Nous(W, VK_Q)),
        ("Windows + Maj + S", Nous(M, VK_S)),
        ("Windows + Ctrl + S", Nous(C, VK_S)),
        ("Windows + T", Nous(W, VK_T)),
        ("Windows + Maj + T", Nous(M, VK_T)),
        ("Windows + U", Morte),
        ("Windows + V", Nous(W, VK_V)),
        ("Windows + Ctrl + V", Windows),
        ("Windows + Maj + V", SansObjet),
        ("Windows + W", Nous(W, VK_W)),
        ("Windows + X", Nous(W, VK_X)),
        ("Windows + Y", SansObjet),
        ("Windows + Z", Nous(W, VK_Z)),
        ("Windows + point", Nous(W, VK_OEM_PERIOD)),
        ("Windows + point-virgule", Nous(W, VK_OEM_1)),
        ("Windows + virgule", Nous(W, VK_OEM_COMMA)),
        ("Windows + Pause", Nous(W, VK_PAUSE)),
        ("Windows + Impr. écran", Nous(W, VK_SNAPSHOT)),
        ("Impr. écran", Nous(RIEN, VK_SNAPSHOT)),
        ("Alt + Impr. écran", Windows),
        ("Windows + Tab", Nous(W, VK_TAB)),
        ("Ctrl + Alt + Tab", Nous(CA, VK_TAB)),
        ("Alt + Tab", Barre),
        ("Alt + Échap", Windows),
        ("Alt + F4 sur le bureau", Barre),
        ("Windows + Origine", Nous(W, VK_HOME)),
        ("Windows + F1", Nous(W, VK_F1)),
        ("Windows + 1", Nous(W, VK_1)),
        ("Windows + 0", Nous(W, VK_0)),
        ("Windows + Maj + 1", Nous(M, VK_1)),
        ("Windows + Ctrl + 1", Nous(C, VK_1)),
        ("Windows + Alt + 1", Nous(A, VK_1)),
        ("Windows + Ctrl + Maj + 1", Nous(CM, VK_1)),
        ("Windows + flèches", Morte),
        ("Windows + Maj + gauche ou droite", Morte),
        ("Windows + Maj + haut ou bas", Windows),
        ("Windows + Alt + haut ou bas", Nous(A, VK_UP)),
        ("Windows + Alt + gauche ou droite", Nous(A, VK_LEFT)),
        ("Windows + Ctrl + D", Nous(C, VK_D)),
        ("Windows + Ctrl + gauche ou droite", Nous(C, VK_LEFT)),
        ("Windows + Ctrl + F4", Nous(C, VK_F4)),
        ("Windows + Ctrl + Maj + gauche ou droite", Nous(CM, VK_LEFT)),
        ("Windows + Espace", Barre),
        ("Windows + Maj + Espace", Barre),
        ("Windows + Ctrl + Espace", Barre),
        ("Touche Office et une lettre", Nous(OFFICE, VK_W)),
        ("Windows + Alt + F", Nous(A, VK_F)),
        ("Alt + Maj", Windows),
        ("Windows + Ctrl + L", Nous(C, VK_L)),
        ("Windows + Ctrl + M", Nous(C, VK_M)),
        ("Alt + Maj + Tab", Barre),
        ("Windows + plus", Windows),
        ("Windows + Ctrl + Entrée", Windows),
        ("Windows + Ctrl + Maj + B", Windows),
        ("Ctrl + Maj + Échap", Windows),
        ("Touches Calculatrice, Courrier, Navigateur, Musique et Ce PC", Barre),
        ("Touches de volume et de lecture", Barre),
    ];
    /// Chaque raccourci du tableau a une réponse, et aucune touche n'est prise sans être dite.
    #[test]
    fn chaque_raccourci_a_une_reponse() {
        let prises: Vec<_> = touches::liste().into_iter().map(|t| (t.0, t.1)).collect();
        for (nom, qui) in TABLEAU {
            if let Nous(m, k) = qui {
                assert!(prises.contains(&(*m, *k)), "{nom} n'est demandé à Windows nulle part");
            }
        }
        // Les numéros et les flèches vont par famille : la première dit toutes les autres.
        let famille = |k: VIRTUAL_KEY| match k {
            k if (VK_2.0..=VK_9.0).contains(&k.0) => VK_1,
            VK_0 => VK_1,
            VK_RIGHT => VK_LEFT,
            VK_DOWN => VK_UP,
            k => k,
        };
        let prises: Vec<_> = prises.into_iter().map(|(m, k)| (m, if m == OFFICE { VK_W } else { k })).collect();
        let dites: Vec<_> = TABLEAU.iter().filter_map(|t| if let Nous(m, k) = t.1 { Some((m, famille(k))) } else { None }).collect();
        for (m, k) in &prises {
            let fleche = matches!(*k, VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN);
            // Windows + flèches : demandées avec deux touches de plus quand Windows les refuse (voir `touches`).
            assert!(dites.contains(&(*m, famille(*k))) || fleche && (*m == W || *m == M), "{} est pris sans être dans le tableau", nom(*m, *k));
        }
    }
    #[test]
    fn jamais_deux_fois_la_meme() {
        let mut v: Vec<_> = touches::liste().into_iter().map(|t| (t.0 .0, t.1 .0)).collect();
        let n = v.len();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), n);
    }
    /// La notice dit tout, et rien d'autre.
    #[test]
    fn la_notice_suit() {
        let notice = include_str!("../LISEZMOI.md");
        let lignes: Vec<&str> = notice.lines().filter_map(|l| l.strip_prefix("| **")?.split_once("** |").map(|x| x.0)).collect();
        let noms: Vec<&str> = TABLEAU.iter().map(|t| t.0).collect();
        let manque: Vec<_> = noms.iter().filter(|n| !lignes.contains(n)).collect();
        let en_trop: Vec<_> = lignes.iter().filter(|n| !noms.contains(n)).collect();
        assert!(manque.is_empty() && en_trop.is_empty(), "absents de LISEZMOI.md : {manque:?}, de trop : {en_trop:?}");
    }
    #[test]
    fn touche_a_rejouer() {
        let Rejouer(m, k) = liste().into_iter().find_map(|t| if let Touche::Autre(a @ Rejouer(..)) = t.2 { Some(a) } else { None }).unwrap() else { panic!() };
        assert_eq!(nom(HOT_KEY_MODIFIERS(m), VIRTUAL_KEY(k)), "Win + H");
        assert_eq!(detourner("notepad.exe"), Some("notepad.exe"));
        assert_eq!(nom_de_l_icone("\r\n Son : 40 %\r\nHaut-parleurs", ""), "Son : 40 %");
        assert_eq!(nom_de_l_icone(" ", "C:\\a\\discord.exe"), "discord");
    }
}
