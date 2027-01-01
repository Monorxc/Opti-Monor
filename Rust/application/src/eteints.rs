//! Éteindre un seul écran, puis le rallumer, câble en place. Certains écrans en DisplayPort se disent toujours là quand leur bouton les éteint :
//! Windows continue d'y envoyer la souris et les fenêtres. Ici, c'est à Windows qu'on le dit : l'écran sort du bureau, ne reçoit plus d'image et se met en veille.
use crate::affichage::{Ecran, FAUX};
use crate::donnees::{A_BLANC, NOTES};
use crate::langue::t;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Mutex;
use std::time::Duration;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{DISPLAYCONFIG_PATH_ACTIVE, DISPLAYCONFIG_PATH_MODE_IDX_INVALID};

pub const TEXTES: &[(&str, &str)] = &[
    ("Éteindre cet écran", "Turn off this display"),
    ("Éteindre %1", "Turn off %1"),
    ("Il se met en veille et sort du bureau : la souris et les fenêtres n'y vont plus. Tu le rallumes ici.", "It goes to sleep and leaves the desktop: the mouse and windows no longer go there. You turn it back on here."),
    ("Rallumer", "Turn back on"),
    ("Rallumer %1", "Turn %1 back on"),
    ("Éteint", "Off"),
    ("La souris et les fenêtres n'y vont pas.", "The mouse and windows do not go there."),
    ("%1 est éteint : il est sorti du bureau.", "%1 is off: it left the desktop."),
    ("%1 est rallumé.", "%1 is back on."),
    ("L'écran principal reste allumé.", "The main display stays on."),
    ("Cet écran montre la même image qu'un autre. Choisis d'abord « Étendre » avec Windows + P.", "This display shows the same picture as another one. First choose \"Extend\" with Windows + P."),
    ("Windows a refusé d'éteindre cet écran.", "Windows refused to turn off this display."),
    ("Windows a refusé de le rallumer. Allume l'écran avec son bouton, puis essaie Windows + P et « Étendre ».", "Windows refused to turn it back on. Turn the display on with its button, then try Windows + P and \"Extend\"."),
    ("Un jeu règle lui-même un de tes écrans. Ferme-le, puis réessaie.", "A game controls one of your displays. Close it, then try again."),
    ("Écran éteint", "Display off"),
    ("« %1 » : tu le rallumes dans l'onglet Écrans.", "\"%1\": you turn it back on in the Displays tab."),
    ("Éteindre un seul écran", "Turn off a single display"),
    ("Il reste éteint jusqu'à ce que tu le rallumes, dans l'onglet Écrans.", "It stays off until you turn it back on, in the Displays tab."),
    ("Ouvrir Écrans", "Open Displays"),
    ("Tous les écrans s'éteignent. Bouge la souris pour les rallumer.", "All displays turn off. Move the mouse to turn them back on."),
];

/// Un écran branché, mais que Windows n'utilise pas.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Eteint {
    /// Le même que celui d'`Ecran`.
    pub id: String,
    pub nom: String,
    /// Le double de son milieu, quand il était allumé : pour le montrer à la même place. `None` : éteint avant l'ouverture d'Opti Monor.
    pub place: Option<i32>,
}

type Chemin = DISPLAYCONFIG_PATH_INFO;
type Mode = DISPLAYCONFIG_MODE_INFO;
/// La disposition des écrans.
#[derive(Clone, Default)]
struct Plan(Vec<Chemin>, Vec<Mode>);
/// Celles d'avant et d'après, pour chaque écran éteint ici.
static AVANT: Mutex<Vec<(String, Plan, Plan)>> = Mutex::new(vec![]);
/// Pendant les essais : les faux écrans éteints.
static FAUX_ETEINTS: Mutex<Vec<Ecran>> = Mutex::new(vec![]);

fn plan(quoi: QUERY_DISPLAY_CONFIG_FLAGS) -> Option<Plan> {
    for _ in 0..5 {
        let (mut n, mut m) = (0, 0);
        if unsafe { GetDisplayConfigBufferSizes(quoi, &mut n, &mut m) } != ERROR_SUCCESS {
            return None;
        }
        let mut p = Plan(vec![Chemin::default(); n as usize], vec![Mode::default(); m as usize]);
        match unsafe { QueryDisplayConfig(quoi, &mut n, p.0.as_mut_ptr(), &mut m, p.1.as_mut_ptr(), None) } {
            ERROR_SUCCESS => {
                p.0.truncate(n as usize);
                p.1.truncate(m as usize);
                return Some(p);
            }
            ERROR_INSUFFICIENT_BUFFER => {} // un écran vient d'être branché entre les deux appels
            _ => return None,
        }
    }
    None
}
type Cible = (u32, i32, u32);
fn cible(p: &Chemin) -> Cible {
    (p.targetInfo.adapterId.LowPart, p.targetInfo.adapterId.HighPart, p.targetInfo.id)
}
fn source(p: &Chemin) -> Cible {
    (p.sourceInfo.adapterId.LowPart, p.sourceInfo.adapterId.HighPart, p.sourceInfo.id)
}
/// Le chemin matériel et le nom.
fn identite(p: &Chemin) -> Option<(String, String)> {
    let mut x = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
    x.header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of_val(&x) as u32, adapterId: p.targetInfo.adapterId, id: p.targetInfo.id };
    if unsafe { DisplayConfigGetDeviceInfo(&mut x.header) } != 0 {
        return None;
    }
    let texte = |u: &[u16]| String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]).trim().to_string();
    let nom = texte(&x.monitorFriendlyDeviceName);
    let integre = matches!(x.outputTechnology.0 as u32, 0x8000_0000 | 6 | 11 | 13);
    Some((texte(&x.monitorDevicePath), if nom.is_empty() { t(if integre { "Écran intégré" } else { "Écran" }) } else { nom })).filter(|x| !x.0.is_empty())
}
fn est(p: &Chemin, id: &str) -> bool {
    identite(p).is_some_and(|x| x.0 == id)
}
/// Où l'image commence, et sa taille.
fn image<'a>(p: &Chemin, modes: &'a [Mode]) -> Option<&'a DISPLAYCONFIG_SOURCE_MODE> {
    let m = modes.get(unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize)?;
    (m.infoType == DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE).then(|| unsafe { &m.Anonymous.sourceMode })
}
fn place(p: &Chemin, modes: &[Mode]) -> Option<(i32, i32)> {
    image(p, modes).map(|m| (m.position.x, m.position.y))
}
fn cadre(p: &Chemin, de: &Plan) -> Option<(i32, i32, i32, i32)> {
    image(p, &de.1).map(|m| (m.position.x, m.position.y, m.width as i32, m.height as i32))
}

impl Plan {
    /// Ajoute un écran d'un autre plan, avec ses modes.
    fn ajouter(&mut self, p: &Chemin, modes: &[Mode]) {
        let mut p = *p;
        let mut garder = |i: u32| {
            modes.get(i as usize).map_or(DISPLAYCONFIG_PATH_MODE_IDX_INVALID, |m| {
                // Deux écrans qui montrent la même image partagent le même mode : Windows le refuse en double.
                let meme = |x: &Mode| (x.infoType, x.id, x.adapterId) == (m.infoType, m.id, m.adapterId);
                self.1.iter().position(meme).unwrap_or_else(|| {
                    self.1.push(*m);
                    self.1.len() - 1
                }) as u32
            })
        };
        unsafe {
            p.sourceInfo.Anonymous.modeInfoIdx = garder(p.sourceInfo.Anonymous.modeInfoIdx);
            p.targetInfo.Anonymous.modeInfoIdx = garder(p.targetInfo.Anonymous.modeInfoIdx);
        }
        self.0.push(p);
    }
    fn sans(&self, qui: Cible) -> Plan {
        let mut r = Plan::default();
        self.0.iter().filter(|p| cible(p) != qui).for_each(|p| r.ajouter(p, &self.1));
        r
    }
    /// Les autres écrans n'ont pas bougé ni changé de taille depuis qu'il a été éteint (`apres`) : on peut tout remettre comme avant.
    fn pareil(&self, apres: &Plan) -> bool {
        self.0.iter().all(|p| {
            let (ici, la) = (cadre(p, self), apres.0.iter().find(|x| cible(x) == cible(p)).map(|x| cadre(x, apres)));
            ici.is_some() && la.is_none_or(|la| la == ici)
        })
    }
    /// Celui-ci, plus un écran comme il était dans le plan d'avant. Les autres gardent leur mode du moment et reprennent leur place d'avant.
    fn avec(&self, qui: Cible, avant: &Plan) -> Option<Plan> {
        let retour = avant.0.iter().find(|p| cible(p) == qui)?;
        // Sa sortie sert maintenant à un autre : Windows choisira.
        if self.0.iter().any(|p| cible(p) == qui || source(p) == source(retour)) {
            return None;
        }
        let mut r = self.clone();
        for p in &self.0 {
            if let Some(m) = avant.0.iter().find(|x| cible(x) == cible(p)).and_then(|x| image(x, &avant.1)) {
                image(p, &self.1)?;
                r.1[unsafe { p.sourceInfo.Anonymous.modeInfoIdx } as usize].Anonymous.sourceMode.position = m.position;
            }
        }
        // Un écran revenu entre-temps a pu prendre sa place.
        let (x, y, l, h) = cadre(retour, avant)?;
        let touche = |(x2, y2, l2, h2): (i32, i32, i32, i32)| x < x2 + l2 && x2 < x + l && y < y2 + h2 && y2 < y + h;
        if r.0.iter().filter_map(|p| cadre(p, &r)).any(touche) {
            return None;
        }
        r.ajouter(retour, &avant.1);
        Some(r)
    }
    /// Celui-ci, plus un écran dont Windows choisit le mode et la place.
    fn avec_un_nouveau(&self, p: &Chemin) -> Plan {
        let mut r = self.clone();
        r.ajouter(p, &[]);
        if let Some(p) = r.0.last_mut() {
            p.flags |= DISPLAYCONFIG_PATH_ACTIVE;
        }
        r
    }
    /// Noté par Windows, pour qu'une mise en veille ou un redémarrage n'y change rien.
    fn poser(&self, f: SET_DISPLAY_CONFIG_FLAGS) -> bool {
        unsafe { SetDisplayConfig(Some(&self.0), Some(&self.1), SDC_APPLY | SDC_USE_SUPPLIED_DISPLAY_CONFIG | SDC_SAVE_TO_DATABASE | f) == 0 }
    }
}

/// Les écrans branchés que Windows n'utilise pas.
pub fn lire() -> Vec<Eteint> {
    if A_BLANC.load(Relaxed) {
        return FAUX_ETEINTS.lock().unwrap_or_else(|e| e.into_inner()).iter().map(|e| Eteint { id: e.id.clone(), nom: e.nom.clone(), place: Some(2 * e.x + e.largeur) }).collect();
    }
    let Some(tous) = plan(QDC_ALL_PATHS) else { return vec![] };
    let actif = |p: &Chemin| p.flags & DISPLAYCONFIG_PATH_ACTIVE != 0;
    let allumes: Vec<&Chemin> = tous.0.iter().filter(|p| actif(p)).collect();
    let mut vus: Vec<_> = allumes.iter().map(|p| cible(p)).collect();
    let mut ids: Vec<String> = allumes.iter().filter_map(|p| identite(p)).map(|x| x.0).collect();
    let avant = AVANT.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut v = vec![];
    for p in tous.0.iter().filter(|p| p.targetInfo.targetAvailable.as_bool()) {
        if vus.contains(&cible(p)) {
            continue;
        }
        vus.push(cible(p));
        let Some((id, nom)) = identite(p).filter(|x| !ids.contains(&x.0)) else { continue };
        ids.push(id.clone());
        let place = avant.iter().find(|a| a.0 == id).and_then(|(_, a, _)| image(a.0.iter().find(|x| cible(x) == cible(p))?, &a.1)).map(|m| 2 * m.position.x + m.width as i32);
        v.push(Eteint { id, nom, place });
    }
    v
}

/// L'écran sort du bureau. Le principal reste toujours : il y a donc toujours un écran pour le rallumer.
pub fn eteindre(id: &str) -> Result<(), String> {
    if A_BLANC.load(Relaxed) {
        return faux(id, false);
    }
    let absent = || t("Windows ne voit plus cet écran.");
    let avant = plan(QDC_ONLY_ACTIVE_PATHS).ok_or_else(absent)?;
    let p = avant.0.iter().find(|p| est(p, id)).ok_or_else(absent)?;
    if avant.0.iter().filter(|x| source(x) == source(p)).count() > 1 {
        return Err(t("Cet écran montre la même image qu'un autre. Choisis d'abord « Étendre » avec Windows + P."));
    }
    if avant.0.len() < 2 || place(p, &avant.1).is_none_or(|p| p == (0, 0)) {
        return Err(t("L'écran principal reste allumé."));
    }
    // Ce qu'un jeu en plein écran impose serait gardé comme réglage du bureau.
    if crate::affichage::lire().iter().any(|e| e.temporaire) {
        return Err(t("Un jeu règle lui-même un de tes écrans. Ferme-le, puis réessaie."));
    }
    let apres = avant.sans(cible(p));
    // Entre deux autres écrans, il laisse un trou que Windows doit pouvoir refermer.
    if !apres.poser(SET_DISPLAY_CONFIG_FLAGS(0)) && !apres.poser(SDC_ALLOW_CHANGES) {
        return Err(t("Windows a refusé d'éteindre cet écran."));
    }
    if !attendre(id, false) {
        return Err(t("Windows a refusé d'éteindre cet écran."));
    }
    let apres = plan(QDC_ONLY_ACTIVE_PATHS).unwrap_or(apres);
    let mut a = AVANT.lock().unwrap_or_else(|e| e.into_inner());
    a.retain(|x| x.0 != id);
    a.push((id.into(), avant, apres));
    Ok(())
}

/// L'écran revient où il était, avec le même mode ; à défaut, comme Windows s'en souvient.
pub fn rallumer(id: &str) -> Result<(), String> {
    if A_BLANC.load(Relaxed) {
        return faux(id, true);
    }
    let absent = || t("Windows ne voit plus cet écran.");
    let ici = plan(QDC_ONLY_ACTIVE_PATHS).ok_or_else(absent)?;
    if ici.0.iter().any(|p| est(p, id)) {
        return Ok(());
    }
    let tous = plan(QDC_ALL_PATHS).ok_or_else(absent)?;
    let possibles: Vec<&Chemin> = tous.0.iter().filter(|p| p.targetInfo.targetAvailable.as_bool() && est(p, id)).collect();
    let qui = cible(possibles.first().ok_or_else(absent)?);
    let avant = AVANT.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|x| x.0 == id).map(|x| (x.1.clone(), x.2.clone()));
    let bouge = avant.as_ref().is_some_and(|(_, apres)| !ici.pareil(apres));
    let exact = || avant.as_ref().filter(|_| !bouge).and_then(|(a, _)| ici.avec(qui, a)).is_some_and(|p| p.poser(SET_DISPLAY_CONFIG_FLAGS(0)) || p.poser(SDC_ALLOW_CHANGES));
    let libre = possibles.iter().find(|p| !ici.0.iter().any(|x| source(x) == source(p)));
    let memoire = || libre.is_some_and(|p| souvenir(&ici, p));
    let nouveau = || libre.is_some_and(|p| ici.avec_un_nouveau(p).poser(SDC_ALLOW_CHANGES));
    // La disposition a changé pendant qu'il était éteint : la mémoire de Windows la remettrait comme avant, elle ne passe donc qu'après.
    let fait = exact()
        || if bouge { nouveau() || memoire() } else { memoire() || nouveau() }
        // « Étendre » rallume tout ce qui est branché : seulement s'il n'y a que lui.
        || (lire().len() == 1 && unsafe { SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_EXTEND) } == 0);
    if !fait || !attendre(id, true) {
        return Err(t("Windows a refusé de le rallumer. Allume l'écran avec son bouton, puis essaie Windows + P et « Étendre »."));
    }
    AVANT.lock().unwrap_or_else(|e| e.into_inner()).retain(|x| x.0 != id);
    Ok(())
}
/// Demande à Windows la dernière disposition qu'il connaît pour exactement ces écrans-là.
fn souvenir(ici: &Plan, p: &Chemin) -> bool {
    let mut v: Vec<Chemin> = ici.0.iter().copied().chain([*p]).collect();
    for x in &mut v {
        x.flags |= DISPLAYCONFIG_PATH_ACTIVE;
        x.sourceInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
        x.targetInfo.Anonymous.modeInfoIdx = DISPLAYCONFIG_PATH_MODE_IDX_INVALID;
    }
    unsafe { SetDisplayConfig(Some(&v), None, SDC_APPLY | SDC_TOPOLOGY_SUPPLIED | SDC_ALLOW_PATH_ORDER_CHANGES) == 0 }
}
/// Un écran met parfois une ou deux secondes à arriver ou à partir.
fn attendre(id: &str, allume: bool) -> bool {
    for _ in 0..40 {
        if plan(QDC_ONLY_ACTIVE_PATHS).is_some_and(|p| p.0.iter().any(|p| est(p, id)) == allume) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

fn faux(id: &str, allume: bool) -> Result<(), String> {
    crate::affichage::lire(); // les faux écrans existent à partir d'ici
    NOTES.lock().unwrap_or_else(|e| e.into_inner()).push(format!("écran {} : {id}", if allume { "rallumé" } else { "éteint" }));
    let (mut a, mut e) = (FAUX.lock().unwrap_or_else(|e| e.into_inner()), FAUX_ETEINTS.lock().unwrap_or_else(|e| e.into_inner()));
    let a = a.get_or_insert_default();
    let (de, vers) = if allume { (&mut *e, a) } else { (a, &mut *e) };
    let Some(n) = de.iter().position(|x| x.id == id) else { return Err(t("Windows ne voit plus cet écran.")) };
    if de[n].principal {
        return Err(t("L'écran principal reste allumé."));
    }
    vers.push(de.remove(n));
    if allume {
        *vers = crate::affichage::ranger(std::mem::take(vers));
    }
    Ok(())
}

#[cfg(test)]
mod essais {
    use super::*;
    /// (écran, sortie, place, taille)
    fn un(v: &[(u32, u32, (i32, i32), (u32, u32))]) -> Plan {
        let mut r = Plan::default();
        for (c, s, (x, y), (l, h)) in v {
            let mut p = Chemin::default();
            (p.targetInfo.id, p.sourceInfo.id) = (*c, *s);
            p.sourceInfo.Anonymous.modeInfoIdx = 0;
            p.targetInfo.Anonymous.modeInfoIdx = 1;
            let mut m = Mode { infoType: DISPLAYCONFIG_MODE_INFO_TYPE_SOURCE, id: *s, ..Default::default() };
            m.Anonymous.sourceMode = DISPLAYCONFIG_SOURCE_MODE { width: *l, height: *h, position: POINTL { x: *x, y: *y }, ..Default::default() };
            r.ajouter(&p, &[m, Mode { infoType: DISPLAYCONFIG_MODE_INFO_TYPE_TARGET, id: *c, ..Default::default() }]);
        }
        r
    }
    fn dire(p: &Plan) -> Vec<(u32, (i32, i32), u32)> {
        p.0.iter().map(|c| (c.targetInfo.id, place(c, &p.1).unwrap(), p.1[unsafe { c.targetInfo.Anonymous.modeInfoIdx } as usize].id)).collect()
    }
    const GAUCHE: (u32, u32, (i32, i32), (u32, u32)) = (7, 1, (-1920, 0), (1920, 1080));
    const CENTRE: (u32, u32, (i32, i32), (u32, u32)) = (8, 0, (0, 0), (2560, 1440));
    const DROITE: (u32, u32, (i32, i32), (u32, u32)) = (9, 2, (2560, 0), (1920, 1080));
    #[test]
    fn partir_et_revenir() {
        let avant = un(&[GAUCHE, CENTRE, DROITE]);
        let apres = avant.sans((0, 0, 7));
        assert_eq!(dire(&apres), [(8, (0, 0), 8), (9, (2560, 0), 9)], "les autres gardent leur mode");
        assert_eq!(dire(&apres.avec((0, 0, 7), &avant).unwrap()), [(8, (0, 0), 8), (9, (2560, 0), 9), (7, (-1920, 0), 7)]);
    }
    #[test]
    fn le_trou_se_referme_puis_se_rouvre() {
        let avant = un(&[CENTRE, DROITE, (7, 1, (4480, 0), (1920, 1080))]);
        let colle = un(&[CENTRE, (7, 1, (2560, 0), (1920, 1080))]); // Windows a rapproché le dernier
        assert_eq!(dire(&colle.avec((0, 0, 9), &avant).unwrap()), [(8, (0, 0), 8), (7, (4480, 0), 7), (9, (2560, 0), 9)]);
    }
    #[test]
    fn rien_au_hasard() {
        let avant = un(&[GAUCHE, CENTRE]);
        let qui = (0, 0, 7);
        let apres = un(&[CENTRE]);
        assert!(!un(&[(8, 0, (0, 0), (1920, 1080))]).pareil(&apres), "l'autre a changé de taille");
        assert!(!un(&[(8, 0, (1920, 0), (2560, 1440))]).pareil(&apres), "le principal a changé");
        assert!(un(&[CENTRE]).pareil(&apres) && un(&[CENTRE, DROITE]).pareil(&apres), "un autre est revenu : rien n'a bougé");
        assert!(un(&[(8, 1, (0, 0), (2560, 1440))]).avec(qui, &avant).is_none(), "sa sortie est prise");
        assert!(un(&[CENTRE]).avec((0, 0, 5), &avant).is_none(), "jamais vu");
        assert!(un(&[CENTRE, GAUCHE]).avec(qui, &avant).is_none(), "déjà là");
        assert!(un(&[(9, 2, (0, 0), (1920, 1080))]).avec((0, 0, 8), &avant).is_none(), "deux écrans principaux");
        assert!(un(&[CENTRE, (9, 2, (-1280, 0), (1280, 720))]).avec(qui, &avant).is_none(), "sa place est prise");
    }
    #[test]
    fn la_meme_image_n_est_dite_qu_une_fois() {
        let r = un(&[CENTRE, (5, 0, (0, 0), (2560, 1440)), GAUCHE]).sans((0, 0, 7));
        let source = |n: usize| unsafe { r.0[n].sourceInfo.Anonymous.modeInfoIdx };
        assert_eq!((r.1.len(), source(0), source(1)), (3, 0, 0));
    }
    #[test]
    fn windows_choisit() {
        let r = un(&[CENTRE]).avec_un_nouveau(&un(&[GAUCHE]).0[0]);
        assert_eq!((r.0.len(), r.1.len(), unsafe { r.0[1].sourceInfo.Anonymous.modeInfoIdx }), (2, 2, DISPLAYCONFIG_PATH_MODE_IDX_INVALID));
    }
    #[test]
    fn vrais_ecrans() {
        // Une lecture seulement : rien ne bouge. Un écran allumé n'est jamais dit éteint.
        let v = lire();
        assert!(crate::affichage::lire().iter().all(|e| !v.iter().any(|x| x.id == e.id)), "{v:?}");
        assert!(v.iter().all(|x| !x.id.is_empty() && !x.nom.is_empty()));
    }
    /// Éteint et rallume vraiment un écran : jamais lancé tout seul. `OPTI_ECRAN` : ce qu'il faut faire ; `OPTI_NOM` : le nom de l'écran.
    /// En deux fois (« eteindre », puis « rallumer »), c'est comme si Opti Monor avait été fermé entre-temps.
    #[test]
    #[ignore = "touche aux vrais écrans"]
    fn pour_de_vrai() {
        let (quoi, nom) = (std::env::var("OPTI_ECRAN").unwrap(), std::env::var("OPTI_NOM").unwrap());
        let dire = |s: &str| {
            let v: Vec<String> = crate::affichage::lire().iter().map(|e| format!("{} {} {} Hz en {},{} HDR {}{}", e.nom, e.ici(), e.frequence, e.x, e.y, e.hdr, if e.principal { " principal" } else { "" })).collect();
            println!("{s} : allumés {v:?}, éteints {:?}", lire());
            v
        };
        let debut = dire("avant");
        if quoi != "rallumer" {
            let e = crate::affichage::lire().into_iter().find(|e| e.nom.contains(&nom)).expect("écran éteint ou absent");
            println!("eteindre {:?}", eteindre(&e.id));
            dire("éteint");
        }
        if quoi != "eteindre" {
            std::thread::sleep(Duration::from_secs(3));
            let e = lire().into_iter().find(|e| e.nom.contains(&nom)).expect("écran pas éteint");
            println!("rallumer {:?}", rallumer(&e.id));
            let fin = dire("rallumé");
            assert!(quoi == "rallumer" || fin == debut);
        }
    }
}
