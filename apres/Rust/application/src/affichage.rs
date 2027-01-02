//! Les écrans : lire leur résolution, leur fréquence, leur place et leur HDR, et les changer. Même façon de faire que `Affichage.cs` de la 1.11.3.
use crate::donnees::{A_BLANC, NOTES};
use crate::langue::{t, tf};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;

/// Une résolution proposée par Windows, avec les fréquences acceptées.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Definition {
    /// « 2560x1440 »
    pub cle: String,
    pub frequences: Vec<u32>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ecran {
    /// Le chemin matériel du moniteur : il ne change pas.
    pub id: String,
    /// `\\.\DISPLAY1`
    pub sortie: String,
    pub titre: String,
    pub nom: String,
    pub largeur: i32,
    pub hauteur: i32,
    pub frequence: u32,
    /// Acceptées à la résolution du moment.
    pub frequences: Vec<u32>,
    /// De la plus grande à la plus petite.
    pub resolutions: Vec<Definition>,
    /// Celle de la dalle ; vide si l'écran ne la donne pas.
    pub native: String,
    /// De la carte graphique où il est branché : AMD, NVIDIA, Intel ou vide.
    pub marque: String,
    pub principal: bool,
    pub x: i32,
    pub y: i32,
    pub hdr_possible: bool,
    pub hdr: bool,
    /// Un jeu en plein écran impose son image : ce n'est pas le réglage du bureau.
    pub temporaire: bool,
}

pub fn format_taille(s: &str) -> String {
    s.replace('x', " × ")
}
pub fn format_mode(taille: &str, hz: u32) -> String {
    if taille.is_empty() { format!("{hz} Hz") } else { format!("{}, {hz} Hz", format_taille(taille)) }
}
/// Largeur et hauteur. `None` : ne pas changer.
pub fn couper(taille: &str) -> Option<(i32, i32)> {
    let (l, h) = taille.split_once('x')?;
    let n = |s: &str| (3..=5).contains(&s.len()).then(|| s.parse::<i32>().ok()).flatten();
    Some((n(l)?, n(h)?))
}
/// La fréquence voulue si elle est proposée, sinon la plus proche ; à égalité, la plus haute.
pub fn voisine(proposees: &[u32], voulue: u32) -> Option<u32> {
    proposees.iter().copied().min_by_key(|f| (f.abs_diff(voulue), u32::MAX - f))
}
/// 143 ou 144 : certains pilotes arrondissent.
pub fn meme(a: u32, b: u32) -> bool {
    a.abs_diff(b) <= 1
}

impl Ecran {
    pub fn ici(&self) -> String {
        format!("{}x{}", self.largeur, self.hauteur)
    }
    /// Les fréquences acceptées dans une résolution. `None` : l'écran ne la propose pas.
    pub fn frequences_a(&self, taille: &str) -> Option<&[u32]> {
        if taille == self.ici() {
            return Some(&self.frequences);
        }
        self.resolutions.iter().find(|r| r.cle == taille).map(|r| r.frequences.as_slice())
    }
    /// Les résolutions à proposer, et leur texte. Celle de la dalle d'abord, puis les plus petites. Les plus grandes, que le pilote réduit, à la fin.
    pub fn options(&self, voulue: &str) -> Vec<(String, String)> {
        let ici = self.ici();
        let mut v: Vec<String> = self.resolutions.iter().map(|r| r.cle.clone()).collect();
        if !v.contains(&ici) {
            v.insert(0, ici);
        }
        if !voulue.is_empty() && !v.iter().any(|t| t == voulue) {
            v.push(voulue.into());
        }
        let dalle = couper(&self.native);
        let rang = |t: &String| {
            if *t == self.native {
                0
            } else if dalle.zip(couper(t)).is_some_and(|((l, h), (a, b))| a > l || b > h) {
                2
            } else {
                1
            }
        };
        v.sort_by_key(rang);
        v.into_iter()
            .map(|t_| {
                let fin = match rang(&t_) {
                    0 => t(" (native)"),
                    2 => t(" (réduite)"),
                    _ => String::new(),
                };
                (t_.clone(), format_taille(&t_) + &fin)
            })
            .collect()
    }
    /// La forme de la dalle ne change pas avec la résolution.
    pub fn forme(&self) -> (f32, f32) {
        let (l, h) = couper(&self.native).unwrap_or((self.largeur, self.hauteur));
        (l.max(1) as f32, h.max(1) as f32)
    }
}

// ----------------------------------------------------------------- Lire ------

fn texte(u: &[u16]) -> String {
    String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())])
}
fn mode_de(sortie: &str, n: ENUM_DISPLAY_SETTINGS_MODE) -> Option<DEVMODEW> {
    let mut m = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
    unsafe { EnumDisplaySettingsExW(&HSTRING::from(sortie), n, &mut m, ENUM_DISPLAY_SETTINGS_FLAGS(0)) }.as_bool().then_some(m)
}

/// Pendant les essais : de faux écrans, copiés des vrais, qui changent sans que rien ne bouge pour de bon.
pub static FAUX: Mutex<Option<Vec<Ecran>>> = Mutex::new(None);

/// Les écrans allumés, de gauche à droite comme sur le bureau. Le principal s'appelle « First screen », les autres suivent.
pub fn lire() -> Vec<Ecran> {
    if A_BLANC.load(Relaxed) {
        return FAUX.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_with(vrais).clone();
    }
    vrais()
}
fn vrais() -> Vec<Ecran> {
    const PLUS_PETITE: u32 = 1024 * 720; // en dessous, l'interface de Windows ne tient plus à l'écran
    let marques = marques();
    let mut v: Vec<Ecran> = vec![];
    for m in moniteurs() {
        // En mode « dupliquer », plusieurs moniteurs partagent la même sortie : un seul réglage pour tous.
        if let Some(e) = v.iter_mut().find(|e| e.sortie == m.sortie) {
            e.nom = format!("{} + {}", e.nom, m.nom);
            e.hdr |= m.hdr;
            e.hdr_possible |= m.hdr_possible;
            continue;
        }
        let Some(a) = mode_de(&m.sortie, ENUM_CURRENT_SETTINGS) else { continue };
        let ici = (a.dmPelsWidth, a.dmPelsHeight);
        let mut modes: BTreeMap<(u32, u32), Vec<u32>> = BTreeMap::from([(ici, vec![])]);
        for i in 0.. {
            let Some(x) = mode_de(&m.sortie, ENUM_DISPLAY_SETTINGS_MODE(i)) else { break };
            let cle = (x.dmPelsWidth, x.dmPelsHeight);
            if x.dmBitsPerPel != a.dmBitsPerPel || unsafe { x.Anonymous2.dmDisplayFlags } & 2 != 0 || (cle != ici && cle.0 * cle.1 < PLUS_PETITE) {
                continue;
            }
            modes.entry(cle).or_default().push(x.dmDisplayFrequency);
        }
        let mut resolutions: Vec<((u32, u32), Vec<u32>)> = modes.into_iter().map(|(c, f)| (c, nettoyer(&f, if c == ici { a.dmDisplayFrequency } else { f.iter().copied().max().unwrap_or(0) }))).collect();
        resolutions.sort_by_key(|((l, h), _)| std::cmp::Reverse((l * h, *l)));
        let g = unsafe { a.Anonymous1.Anonymous2 };
        let garde = mode_de(&m.sortie, ENUM_REGISTRY_SETTINGS);
        let tourne = g.dmDisplayOrientation.0 & 1 != 0;
        v.push(Ecran {
            id: m.id,
            nom: m.nom,
            titre: String::new(),
            largeur: ici.0 as i32,
            hauteur: ici.1 as i32,
            frequence: a.dmDisplayFrequency,
            frequences: resolutions.iter().find(|r| r.0 == ici).map(|r| r.1.clone()).unwrap_or_default(),
            resolutions: resolutions.into_iter().map(|((l, h), frequences)| Definition { cle: format!("{l}x{h}"), frequences }).collect(),
            native: m.native.map_or(String::new(), |(l, h)| if tourne { format!("{h}x{l}") } else { format!("{l}x{h}") }),
            marque: marques.get(&m.sortie).cloned().unwrap_or_default(),
            principal: g.dmPosition.x == 0 && g.dmPosition.y == 0,
            x: g.dmPosition.x,
            y: g.dmPosition.y,
            hdr_possible: m.hdr_possible,
            hdr: m.hdr,
            temporaire: garde.is_some_and(|r| differe((ici.0, ici.1, a.dmDisplayFrequency), (r.dmPelsWidth, r.dmPelsHeight, r.dmDisplayFrequency))),
            sortie: m.sortie,
        });
    }
    ranger(v)
}
/// Windows liste souvent 59 et 60 Hz pour un seul vrai mode (59,94) : on garde le plus haut, sauf si l'autre est celui en cours.
fn nettoyer(brutes: &[u32], active: u32) -> Vec<u32> {
    let toutes: BTreeSet<u32> = brutes.iter().copied().filter(|f| *f > 1).chain([active]).collect();
    toutes.iter().copied().filter(|f| *f == active || !toutes.contains(&(f + 1))).collect()
}
/// Le mode en cours n'est pas celui que Windows garde. Un écran tourné peut donner largeur et hauteur dans l'autre ordre ; 0 : rien de gardé.
fn differe(a: (u32, u32, u32), garde: (u32, u32, u32)) -> bool {
    if garde.0 == 0 || garde.1 == 0 {
        return false;
    }
    a.0.max(a.1) != garde.0.max(garde.1) || a.0.min(a.1) != garde.0.min(garde.1) || (garde.2 > 1 && a.2.abs_diff(garde.2) > 1)
}

/// Numéros d'abord (le principal, puis de gauche à droite), puis l'ordre du bureau : ce qui est à gauche du principal, lui, le reste.
pub fn ranger(mut v: Vec<Ecran>) -> Vec<Ecran> {
    v.sort_by_key(|e| (!e.principal, e.x, e.y));
    const RANGS: [&str; 6] = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth"];
    for (i, e) in v.iter_mut().enumerate() {
        e.titre = RANGS.get(i).map_or_else(|| format!("Screen {}", i + 1), |r| format!("{r} screen"));
    }
    let Some(centre) = v.first().map(|e| 2 * e.x + e.largeur) else { return v };
    let premier = v[0].id.clone();
    v.sort_by_key(|e| (if e.id == premier { 1 } else if 2 * e.x + e.largeur < centre { 0 } else { 2 }, e.x, e.y));
    v
}

/// Le fabricant de la carte graphique de chaque sortie, d'après son numéro PCI.
fn marques() -> BTreeMap<String, String> {
    let mut v = BTreeMap::new();
    for i in 0.. {
        let mut d = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        if !unsafe { EnumDisplayDevicesW(None, i, &mut d, 0) }.as_bool() {
            break;
        }
        let id = texte(&d.DeviceID).to_uppercase();
        let nom = [("VEN_1002", "AMD"), ("VEN_10DE", "NVIDIA"), ("VEN_8086", "Intel")].iter().find(|x| id.contains(x.0)).map_or("", |x| x.1);
        v.insert(texte(&d.DeviceName), nom.to_string());
    }
    v
}

struct Moniteur {
    sortie: String,
    id: String,
    nom: String,
    carte: LUID,
    cible: u32,
    hdr_possible: bool,
    hdr: bool,
    native: Option<(u32, u32)>,
}
fn moniteurs() -> Vec<Moniteur> {
    unsafe {
        let (mut chemins, mut modes) = (vec![], vec![]);
        for _ in 0..5 {
            let (mut n, mut m) = (0, 0);
            if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut m) != ERROR_SUCCESS {
                return vec![];
            }
            chemins = vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize];
            modes = vec![DISPLAYCONFIG_MODE_INFO::default(); m as usize];
            let r = QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, chemins.as_mut_ptr(), &mut m, modes.as_mut_ptr(), None);
            chemins.truncate(n as usize);
            if r == ERROR_SUCCESS {
                break;
            }
            chemins.clear(); // un écran vient d'être branché : la liste a changé entre les deux appels
        }
        drop(modes);
        chemins
            .iter()
            .filter_map(|c| {
                let tete = |genre, size: usize, carte, id| DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: genre, size: size as u32, adapterId: carte, id };
                let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
                s.header = tete(DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, size_of_val(&s), c.sourceInfo.adapterId, c.sourceInfo.id);
                if DisplayConfigGetDeviceInfo(&mut s.header) != 0 {
                    return None;
                }
                let sortie = texte(&s.viewGdiDeviceName);
                let (carte, cible) = (c.targetInfo.adapterId, c.targetInfo.id);
                let mut x = DISPLAYCONFIG_TARGET_DEVICE_NAME::default();
                x.header = tete(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size_of_val(&x), carte, cible);
                let connu = DisplayConfigGetDeviceInfo(&mut x.header) == 0;
                let mut nom = if connu { texte(&x.monitorFriendlyDeviceName).trim().to_string() } else { String::new() };
                if nom.is_empty() {
                    let integre = connu && matches!(x.outputTechnology.0 as u32, 0x8000_0000 | 6 | 11 | 13);
                    nom = t(if integre { "Écran intégré" } else { "Écran" });
                }
                let id = if connu { texte(&x.monitorDevicePath) } else { String::new() };
                let mut p = DISPLAYCONFIG_TARGET_PREFERRED_MODE::default();
                p.header = tete(DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_PREFERRED_MODE, size_of_val(&p), carte, cible);
                let native = (DisplayConfigGetDeviceInfo(&mut p.header) == 0 && p.width > 0 && p.height > 0).then_some((p.width, p.height));
                let (hdr_possible, hdr) = hdr(carte, cible);
                Some(Moniteur { id: if id.is_empty() { sortie.clone() } else { id }, sortie, nom, carte, cible, hdr_possible, hdr, native })
            })
            .collect()
    }
}

/// Possible, activé. D'abord la question des Windows récents (24H2), puis l'ancienne.
fn hdr(carte: LUID, id: u32) -> (bool, bool) {
    #[repr(C)]
    #[derive(Default)]
    struct Couleur {
        tete: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        valeur: u32,
        reste: [u32; 3],
    }
    let lire = |genre: i32, taille: u32| {
        let mut c = Couleur { tete: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(genre), size: taille, adapterId: carte, id }, ..Default::default() };
        (unsafe { DisplayConfigGetDeviceInfo(&mut c.tete) } == 0).then_some(c.valeur)
    };
    match lire(15, 36) {
        Some(v) => (v & 0x10 != 0, v & 0x20 != 0),
        None => lire(9, 32).map_or((false, false), |v| (v & 1 != 0 && v & 8 == 0, v & 2 != 0)),
    }
}

// -------------------------------------------------------------- Changer ------

/// Ce qu'on demande à un écran. Sans résolution, elle ne change pas.
#[derive(Clone, Debug, PartialEq)]
pub struct Demande {
    pub sortie: String,
    pub taille: Option<(i32, i32)>,
    pub hz: u32,
    /// Windows s'en souviendra. Sinon, un redémarrage suffit à revenir en arrière.
    pub garder: bool,
}
/// Un écran qui n'a pas supporté sa fréquence peut disparaître un instant : d'où plusieurs tentatives.
pub fn appliquer(d: &Demande, tentatives: u32) -> std::result::Result<(), String> {
    if A_BLANC.load(Relaxed) {
        return faire_semblant(d);
    }
    let mut i = 1;
    loop {
        let r = changer(d);
        if r.is_ok() || i >= tentatives {
            return r;
        }
        i += 1;
        std::thread::sleep(Duration::from_secs(1));
    }
}
fn est_en(m: &DEVMODEW, (l, h): (i32, i32), hz: u32) -> bool {
    m.dmPelsWidth as i32 == l && m.dmPelsHeight as i32 == h && meme(m.dmDisplayFrequency, hz)
}
/// On repart du mode actuel : position et rotation restent identiques, et la résolution aussi si elle n'est pas demandée.
fn demander(mut m: DEVMODEW, d: &Demande) -> DEVMODEW {
    m.dmDisplayFrequency = d.hz;
    m.dmFields |= DM_DISPLAYFREQUENCY;
    if let Some((l, h)) = d.taille {
        (m.dmPelsWidth, m.dmPelsHeight) = (l as u32, h as u32);
        m.dmFields |= DM_PELSWIDTH | DM_PELSHEIGHT;
    }
    m
}
fn changer(d: &Demande) -> std::result::Result<(), String> {
    let s = HSTRING::from(&d.sortie);
    let Some(actuel) = mode_de(&d.sortie, ENUM_CURRENT_SETTINGS) else { return Err(t("Windows ne voit plus cet écran.")) };
    let garde = || mode_de(&d.sortie, ENUM_REGISTRY_SETTINGS);
    match d.taille {
        // Retour à ce que Windows garde : il remet tout, y compris la place des autres écrans, que la résolution d'essai a pu décaler.
        Some(taille) if !d.garder && garde().is_some_and(|m| est_en(&m, taille, d.hz)) => {
            let remis = unsafe { ChangeDisplaySettingsExW(PCWSTR::null(), None, None, CDS_TYPE(0), None) } == DISP_CHANGE_SUCCESSFUL;
            if remis && mode_de(&d.sortie, ENUM_CURRENT_SETTINGS).is_some_and(|m| est_en(&m, taille, d.hz)) {
                return Ok(());
            }
        }
        // Garder la fréquence garde aussi la résolution : pas celle qu'un jeu impose pour l'instant.
        None if d.garder && garde().is_some_and(|m| differe((actuel.dmPelsWidth, actuel.dmPelsHeight, 0), (m.dmPelsWidth, m.dmPelsHeight, 0))) => {
            return Err(t("Un jeu a changé la résolution de cet écran. Ferme-le, puis réessaie."));
        }
        _ => {}
    }
    let m = demander(actuel, d);
    let essayer = |c: CDS_TYPE| unsafe { ChangeDisplaySettingsExW(&s, Some(&m), None, c, None) };
    let mut code = essayer(CDS_TEST);
    if code == DISP_CHANGE_SUCCESSFUL {
        code = essayer(if d.garder { CDS_UPDATEREGISTRY } else { CDS_TYPE(0) });
    }
    match code {
        DISP_CHANGE_SUCCESSFUL => {}
        DISP_CHANGE_BADMODE => return Err(refus(d)),
        DISP_CHANGE_RESTART => return Err(t("Windows demande un redémarrage pour ce réglage.")),
        c => return Err(tf("Windows a refusé le changement (code %1).", &[&c.0])),
    }
    // Certains pilotes arrondissent (143 pour 144) : un écart de 1 Hz n'est pas un échec.
    let Some(o) = mode_de(&d.sortie, ENUM_CURRENT_SETTINGS) else { return Ok(()) };
    if d.taille.is_some_and(|(l, h)| (o.dmPelsWidth as i32, o.dmPelsHeight as i32) != (l, h)) {
        return Err(tf("Windows est resté en %1 × %2.", &[&o.dmPelsWidth, &o.dmPelsHeight]));
    }
    if !meme(o.dmDisplayFrequency, d.hz) {
        return Err(tf("Windows est resté à %1 Hz.", &[&o.dmDisplayFrequency]));
    }
    Ok(())
}
fn refus(d: &Demande) -> String {
    match d.taille {
        Some((l, h)) => tf("L'écran ou le pilote refuse %1 × %2 à %3 Hz.", &[&l, &h, &d.hz]),
        None => tf("L'écran ou le pilote refuse %1 Hz.", &[&d.hz]),
    }
}
/// La question seule : rien ne change à l'écran.
#[cfg(test)]
fn accepte(d: &Demande) -> bool {
    mode_de(&d.sortie, ENUM_CURRENT_SETTINGS).is_some_and(|m| unsafe { ChangeDisplaySettingsExW(&HSTRING::from(&d.sortie), Some(&demander(m, d)), None, CDS_TEST, None) } == DISP_CHANGE_SUCCESSFUL)
}

pub fn regler_hdr(sortie: &str, actif: bool) -> std::result::Result<(), String> {
    if A_BLANC.load(Relaxed) {
        noter(format!("HDR {} sur {sortie}", if actif { "activé" } else { "désactivé" }));
        simuler(sortie, |e| e.hdr = actif);
        return Ok(());
    }
    #[repr(C)]
    struct Voulu {
        tete: DISPLAYCONFIG_DEVICE_INFO_HEADER,
        valeur: u32,
    }
    let cibles: Vec<Moniteur> = moniteurs().into_iter().filter(|m| m.sortie == sortie && m.hdr_possible).collect();
    if cibles.is_empty() {
        return Err(t("Cet écran ne propose pas le HDR."));
    }
    for c in &cibles {
        // D'abord la demande des Windows récents (24H2), puis l'ancienne.
        let essayer = |genre: i32| {
            let v = Voulu { tete: DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(genre), size: 24, adapterId: c.carte, id: c.cible }, valeur: actif as u32 };
            unsafe { DisplayConfigSetDeviceInfo(&v.tete) }
        };
        let mut code = essayer(16);
        if code != 0 {
            code = essayer(10);
        }
        if code != 0 {
            return Err(tf("Windows a refusé de changer le HDR (code %1).", &[&code]));
        }
    }
    // L'écran met parfois une ou deux secondes à basculer.
    for _ in 0..30 {
        if moniteurs().iter().filter(|m| m.sortie == sortie && m.hdr_possible).all(|m| m.hdr == actif) {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(t("Le HDR n'a pas changé."))
}

fn noter(s: String) {
    NOTES.lock().unwrap_or_else(|e| e.into_inner()).push(s);
}
fn simuler(sortie: &str, f: impl FnOnce(&mut Ecran)) {
    lire();
    if let Some(e) = FAUX.lock().unwrap_or_else(|e| e.into_inner()).iter_mut().flatten().find(|e| e.sortie == sortie) {
        f(e);
    }
}
fn faire_semblant(d: &Demande) -> std::result::Result<(), String> {
    let taille = d.taille.map(|(l, h)| format!("{l}x{h}")).unwrap_or_default();
    noter(format!("{} sur {}{}", format_mode(&taille, d.hz), d.sortie, if d.garder { ", gardé" } else { "" }));
    let mut r = Ok(());
    simuler(&d.sortie, |e| {
        let voulue = if taille.is_empty() { e.ici() } else { taille };
        match e.frequences_a(&voulue).map(|f| f.to_vec()).filter(|f| f.iter().any(|f| meme(*f, d.hz))) {
            Some(f) => {
                if let Some((l, h)) = couper(&voulue) {
                    (e.largeur, e.hauteur) = (l, h);
                }
                (e.frequence, e.frequences) = (d.hz, f);
            }
            None => r = Err(refus(d)),
        }
    });
    r
}

#[cfg(test)]
mod essais {
    use super::*;
    fn e(id: &str, x: i32, largeur: i32, principal: bool) -> Ecran {
        Ecran { id: id.into(), x, largeur, principal, ..Default::default() }
    }
    #[test]
    fn ordre_des_ecrans() {
        let v = ranger(vec![e("droite", 2560, 1920, false), e("p", 0, 2560, true), e("gauche", -1920, 1920, false)]);
        assert_eq!(v.iter().map(|e| format!("{} {}", e.id, e.titre)).collect::<Vec<_>>(), ["gauche Second screen", "p First screen", "droite Third screen"]);
        assert!(ranger(vec![]).is_empty());
    }
    #[test]
    fn frequences() {
        assert_eq!(nettoyer(&[59, 60, 119, 120, 1, 0, 60], 60), [60, 120]);
        assert_eq!(nettoyer(&[59, 60, 120], 59), [59, 60, 120], "celle en cours reste");
        assert_eq!(voisine(&[60, 120, 144], 132), Some(144), "à égalité, la plus haute... la plus proche d'abord");
        assert_eq!(voisine(&[60, 120, 144, 240], 90), Some(120));
        assert_eq!(voisine(&[], 60), None);
        assert!(differe((1920, 1080, 60), (2560, 1440, 60)) && !differe((1440, 2560, 60), (2560, 1440, 59)) && !differe((1, 1, 1), (0, 0, 0)));
    }
    #[test]
    fn resolutions() {
        crate::langue::forcer(None);
        let d = |c: &str| Definition { cle: c.into(), frequences: vec![60] };
        let e = Ecran { largeur: 1920, hauteur: 1080, native: "2560x1440".into(), resolutions: vec![d("5120x2880"), d("2560x1440"), d("1920x1080"), d("1280x1024")], ..Default::default() };
        assert_eq!(e.options("1720x1080").iter().map(|o| o.1.as_str()).collect::<Vec<_>>(), ["2560 × 1440 (native)", "1920 × 1080", "1280 × 1024", "1720 × 1080", "5120 × 2880 (réduite)"]);
        assert_eq!((couper("2560x1440"), couper("12x3"), couper("")), (Some((2560, 1440)), None, None));
        assert_eq!(format_mode("2560x1440", 240), "2560 × 1440, 240 Hz");
    }
    #[test]
    fn vrais_ecrans() {
        let v = vrais();
        assert!(!v.is_empty() && v.iter().filter(|e| e.principal).count() == 1, "{v:?}");
        for e in &v {
            assert!(e.frequence > 0 && !e.nom.is_empty() && e.frequences.contains(&e.frequence), "{e:?}");
            // Une question seulement : l'écran ne bouge pas.
            assert!(accepte(&Demande { sortie: e.sortie.clone(), taille: couper(&e.ici()), hz: e.frequence, garder: false }));
            assert!(!accepte(&Demande { sortie: e.sortie.clone(), taille: Some((1234, 777)), hz: 37, garder: false }));
        }
    }
}
