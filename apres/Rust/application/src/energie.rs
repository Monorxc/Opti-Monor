//! L'alimentation de Windows : l'extinction de l'écran, la mise en veille, le mode et le plan. Même logique qu'Energie.cs et Alimentation.ps1. Rien ne demande d'autorisation.
//! Une durée est en secondes, 0 = jamais. Sur un PC portable elle s'écrit « secteur,batterie ».
use crate::choix::Ligne;
use crate::donnees::effet;
use crate::langue::{t, tf};
use crate::pc::{self, Rendu};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::GUID;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const DUREES: [u32; 15] = [0, 60, 120, 180, 300, 600, 900, 1200, 1800, 2700, 3600, 7200, 10800, 14400, 18000];
/// Les noms des Paramètres de Windows, puis en un mot. Le dernier n'existe que sur certains PC : montré, mais pas proposé.
pub const MODES: [(&str, &str, &str); 4] = [
    ("961cc777-2547-4f9d-8174-7d86181b8a7a", "Meilleure efficacité énergétique", "économe"),
    ("00000000-0000-0000-0000-000000000000", "Équilibré", "équilibré"),
    ("ded574b5-45a0-4f42-8737-46345c09c238", "Meilleures performances", "performances"),
    ("3af9b8d9-7c97-431d-ad78-34a8bfea439f", "Performances supérieures", "performances +"),
];
/// Ce qu'un profil peut retenir.
pub const CLES: [(&str, &str); 3] = [("Ecran", "Extinction de l'écran"), ("Veille", "Mise en veille du PC"), ("Mode", "Mode d'alimentation")];
pub fn nom(cle: &str) -> String {
    CLES.iter().find(|c| c.0 == cle).map(|c| t(c.1)).unwrap_or_default()
}

const VIDEO: GUID = GUID::from_u128(0x7516b95f_f776_4464_8c53_06167f40cc99);
const ECRAN_ETEINT: GUID = GUID::from_u128(0x3c0bc021_c8a8_4e07_a973_6b14cbcb2b7e);
const SOMMEIL: GUID = GUID::from_u128(0x238c9fa8_0aad_41ed_83f4_97be242c8f20);
const VEILLE_APRES: GUID = GUID::from_u128(0x29f6c1db_86da_48c5_9fdb_f2b67b1f44da);
const SANS_GROUPE: GUID = GUID::from_u128(0xfea3413e_7e05_4911_9a71_700331f1c294);
const TYPE_PLAN: GUID = GUID::from_u128(0x245d8541_3943_4422_b025_13a784f679b7);

// Pas dans la bibliothèque de Microsoft, mais utilisées par les Paramètres de Windows.
windows::core::link!("powrprof.dll" "system" fn PowerGetActualOverlayScheme(guid: *mut GUID) -> u32);
windows::core::link!("powrprof.dll" "system" fn PowerSetActiveOverlayScheme(guid: GUID) -> u32);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub id: String,
    pub nom: String,
    pub actif: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Alimentation {
    pub plans: Vec<Plan>,
    /// Vide : ce plan a sa propre puissance.
    pub mode: String,
    pub ecran: String,
    pub veille: String,
    pub portable: bool,
    /// Branché, « 1 » ou « 0 ».
    pub secteur: String,
    pub veille_possible: bool,
    pub veille_moderne: bool,
}
impl Alimentation {
    pub fn valeur(&self, cle: &str) -> &str {
        match cle {
            "Ecran" => &self.ecran,
            "Veille" => &self.veille,
            "Mode" => &self.mode,
            _ => "",
        }
    }
    /// À la façon de ce PC : une durée sur un PC fixe, deux sur un portable.
    pub fn a_ma_facon(&self, cle: &str, v: &str) -> String {
        if cle == "Mode" {
            return v.into();
        }
        let (a, b) = couper(v);
        if self.portable { format!("{a},{b}") } else { a }
    }
}
/// Sur secteur, puis sur batterie. Un profil fait sur un PC fixe n'a qu'une durée : elle vaut pour les deux.
pub fn couper(v: &str) -> (String, String) {
    let (a, b) = v.split_once(',').unwrap_or((v, v));
    (a.into(), b.into())
}

pub fn dire_duree(v: &str) -> String {
    let Ok(s) = v.trim().parse::<u64>() else { return t("inconnu") };
    match s {
        0 => t("jamais"),
        1..60 => format!("{s} s"),
        60..3600 => format!("{} min", (s as f64 / 60.0).round_ties_even()),
        _ => {
            let reste = ((s % 3600) as f64 / 60.0).round_ties_even();
            if reste > 0.0 { format!("{} h {reste:02}", s / 3600) } else { format!("{} h", s / 3600) }
        }
    }
}
/// `cle` : Ecran, Veille ou Mode.
pub fn dire(cle: &str, v: &str) -> String {
    if cle == "Mode" {
        return t(MODES.iter().find(|m| m.0.eq_ignore_ascii_case(v)).map_or("inconnu", |m| m.2));
    }
    match v.split_once(',') {
        Some((a, b)) if a != b => tf("%1, %2 sur batterie", &[&dire_duree(a), &dire_duree(b)]),
        Some((a, _)) => dire_duree(a),
        None => dire_duree(v),
    }
}

/// Pendant un essai : ce qui aurait été demandé à Windows.
static FAUX: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
fn dire_guid(g: &GUID) -> String {
    format!("{g:?}").to_lowercase()
}
fn guid(s: &str) -> Option<GUID> {
    let h: String = s.chars().filter(|c| *c != '-').collect();
    (h.len() == 32).then(|| u128::from_str_radix(&h, 16).ok()).flatten().map(GUID::from_u128)
}
fn verifier(r: WIN32_ERROR) -> Rendu<()> {
    if r.is_ok() { Ok(()) } else { Err(windows::core::Error::from(r.to_hresult()).message().trim().trim_end_matches('.').to_string()) }
}
fn plan_actif() -> Rendu<GUID> {
    unsafe {
        let mut p = std::ptr::null_mut();
        verifier(PowerGetActiveScheme(None, &mut p))?;
        let g = *p;
        let _ = LocalFree(Some(HLOCAL(p as _)));
        Ok(g)
    }
}
fn plans() -> Vec<GUID> {
    let mut v = vec![];
    loop {
        let (mut g, mut n) = (GUID::zeroed(), size_of::<GUID>() as u32);
        if unsafe { PowerEnumerate(None, None, None, ACCESS_SCHEME, v.len() as u32, Some(&mut g as *mut _ as *mut u8), &mut n) }.is_err() {
            return v;
        }
        v.push(g);
    }
}
fn nom_plan(g: &GUID) -> String {
    let mut o = vec![0u8; 1024];
    let mut n = o.len() as u32;
    if unsafe { PowerReadFriendlyName(None, Some(g), None, None, Some(o.as_mut_ptr()), &mut n) }.is_err() {
        return dire_guid(g);
    }
    pc::u16z(&o[..n as usize].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>())
}
/// Sur secteur, puis sur batterie.
fn duree(plan: &GUID, groupe: &GUID, reglage: &GUID) -> Option<(u32, u32)> {
    let (mut a, mut b) = (0, 0);
    unsafe {
        verifier(PowerReadACValueIndex(None, Some(plan), Some(groupe), Some(reglage), &mut a)).ok()?;
        verifier(WIN32_ERROR(PowerReadDCValueIndex(None, Some(plan), Some(groupe), Some(reglage), &mut b))).ok()?;
    }
    Some((a, b))
}

pub fn lire() -> Rendu<Alimentation> {
    let actif = plan_actif()?;
    let mut c = SYSTEM_POWER_CAPABILITIES::default();
    let mut s = SYSTEM_POWER_STATUS::default();
    let connu = unsafe { GetPwrCapabilities(&mut c) };
    let _ = unsafe { GetSystemPowerStatus(&mut s) };
    let moderne = c.AoAc;
    let portable = c.SystemBatteriesPresent && !c.BatteriesAreShortTerm;
    let dire2 = |v: Option<(u32, u32)>| v.map_or(String::new(), |(a, b)| if portable { format!("{a},{b}") } else { a.to_string() });
    let mode = {
        let mut g = GUID::zeroed();
        // Les modes ne valent que pour le plan « Utilisation normale » (type 2).
        let normal = duree(&actif, &SANS_GROUPE, &TYPE_PLAN).is_some_and(|d| d.0 == 2);
        if normal && unsafe { PowerGetActualOverlayScheme(&mut g) } == 0 { dire_guid(&g) } else { String::new() }
    };
    let mut a = Alimentation {
        plans: plans().iter().map(|g| Plan { id: dire_guid(g), nom: nom_plan(g), actif: *g == actif }).collect(),
        mode,
        ecran: dire2(duree(&actif, &VIDEO, &ECRAN_ETEINT)),
        veille: dire2(duree(&actif, &SOMMEIL, &VEILLE_APRES)),
        portable,
        secteur: if s.ACLineStatus == 0 { "0" } else { "1" }.into(),
        veille_possible: !connu || c.SystemS1 || c.SystemS2 || c.SystemS3 || moderne,
        veille_moderne: moderne,
    };
    for (k, v) in FAUX.lock().unwrap_or_else(|e| e.into_inner()).iter() {
        match k.as_str() {
            "Plan" => a.plans.iter_mut().for_each(|p| p.actif = p.id == *v),
            "Ecran" => a.ecran = v.clone(),
            "Veille" => a.veille = v.clone(),
            _ => a.mode = v.clone(),
        }
    }
    Ok(a)
}
/// `valeurs` : Plan, Mode, Ecran, Veille. Le plan d'abord : les autres se règlent dedans.
pub fn regler(valeurs: &[(String, String)]) -> Rendu<()> {
    if pc::a_blanc() {
        FAUX.lock().unwrap_or_else(|e| e.into_inner()).extend_from_slice(valeurs);
    }
    effet(&format!("alimentation {}", valeurs.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join(" ")), || {
        let v = |k: &str| valeurs.iter().find(|x| x.0 == k).map(|x| x.1.as_str());
        let faux = || t("Valeur d'alimentation inconnue.");
        if let Some(p) = v("Plan") {
            let g = guid(p).ok_or_else(faux)?;
            verifier(unsafe { PowerSetActiveScheme(None, Some(&g)) })?;
        }
        if let Some(m) = v("Mode") {
            verifier(WIN32_ERROR(unsafe { PowerSetActiveOverlayScheme(guid(m).ok_or_else(faux)?) }))?;
        }
        let plan = plan_actif()?;
        for (k, groupe, reglage) in [("Ecran", VIDEO, ECRAN_ETEINT), ("Veille", SOMMEIL, VEILLE_APRES)] {
            let Some(d) = v(k) else { continue };
            let (a, b) = couper(d);
            let n = |s: &str| s.parse::<u32>().map_err(|_| faux());
            unsafe {
                verifier(PowerWriteACValueIndex(None, &plan, Some(&groupe), Some(&reglage), n(&a)?))?;
                verifier(WIN32_ERROR(PowerWriteDCValueIndex(None, &plan, Some(&groupe), Some(&reglage), n(&b)?)))?;
            }
        }
        // Une durée ne compte qu'une fois le plan remis en place.
        verifier(unsafe { PowerSetActiveScheme(None, Some(&plan)) })
    })
}
/// L'écran s'éteint. L'attente laisse le temps de lâcher la souris.
pub fn eteindre() {
    let _ = effet("écran éteint", || {
        std::thread::sleep(Duration::from_millis(700));
        let _ = unsafe { SendNotifyMessageW(HWND_BROADCAST, WM_SYSCOMMAND, WPARAM(SC_MONITORPOWER as usize), LPARAM(2)) };
        std::thread::sleep(Duration::from_millis(200));
        Ok::<_, String>(())
    });
}
/// Le PC se met en veille. Ne rend la main qu'au réveil, ou tout de suite si Windows refuse.
pub fn dormir() -> Rendu<()> {
    effet("PC en veille", || {
        std::thread::sleep(Duration::from_millis(700));
        if unsafe { SetSuspendState(false, false, false) } { Ok(()) } else { Err(t("Windows a refusé la mise en veille. Essaie depuis le menu Démarrer : s'il refuse aussi, un pilote l'empêche.")) }
    })
}

/// Ce que donne la partie Alimentation d'un profil, ou de ce qui attendait.
#[derive(Default)]
pub struct Fait {
    pub lignes: Vec<Ligne>,
    /// Les clés à remettre une autre fois.
    pub refaire: Vec<String>,
    pub lu: Option<Alimentation>,
}
/// Met ces valeurs en place, à part. `secteur` : au retour en Bureautique, comment le PC était branché quand le jeu a été lancé ; `profil_mode` : le profil choisit lui-même le mode.
pub fn mettre(cible: &[(String, String)], secteur: Option<&str>, profil_mode: bool) -> Fait {
    let mut f = Fait::default();
    let general = |souci: String| Ligne::souci(t("Alimentation"), souci);
    let Ok(a) = lire() else {
        f.refaire = cible.iter().map(|c| c.0.clone()).collect();
        f.lignes.push(general(t("Windows n'a pas répondu : rien n'a été changé.")));
        return f;
    };
    let mut cible = cible.to_vec();
    // Un portable a un mode pour le secteur et un pour la batterie, et Windows ne laisse changer que celui du moment.
    if let Some(s) = secteur.filter(|s| !s.is_empty() && *s != a.secteur) {
        let texte = if s == "1" { "Rebranche le PC, puis applique encore ce profil : le jeu a été lancé sur secteur, et ce mode-là n'est pas encore remis." } else { "Débranche le PC, puis applique encore ce profil : le jeu a été lancé sur batterie, et ce mode-là n'est pas encore remis." };
        f.lignes.push(Ligne::souci(nom("Mode"), t(texte)));
        f.refaire.push("Mode".into());
        if !profil_mode {
            cible.retain(|c| c.0 != "Mode");
        }
    }
    let ecarts: Vec<(String, String)> = CLES.iter().filter_map(|(k, _)| {
        let v = cible.iter().find(|c| c.0 == *k)?;
        let v = a.a_ma_facon(k, &v.1);
        (!v.is_empty() && !a.valeur(k).is_empty() && v != a.valeur(k)).then(|| (k.to_string(), v))
    }).collect();
    if ecarts.is_empty() {
        f.lu = Some(a);
        return f;
    }
    if let Err(e) = regler(&ecarts) {
        f.lignes.push(general(e));
        f.refaire.extend(ecarts.iter().map(|e| e.0.clone()));
        f.lu = lire().ok();
        return f;
    }
    let apres = lire().unwrap_or_default();
    for (k, v) in &ecarts {
        if apres.valeur(k) == v {
            f.lignes.push(Ligne { nom: nom(k), avant: dire(k, a.valeur(k)), apres: dire(k, v), souci: String::new() });
        } else {
            f.lignes.push(Ligne::souci(nom(k), t("Windows n'a pas gardé ce changement.")));
            f.refaire.push(k.clone());
        }
    }
    f.lu = Some(apres);
    f
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn les_mots() {
        crate::langue::forcer(None);
        assert_eq!(["", "0", "45", "60", "5400", "18000", "3660"].map(dire_duree), ["inconnu", "jamais", "45 s", "1 min", "1 h 30", "5 h", "1 h 01"]);
        assert_eq!((dire("Ecran", "600,600"), dire("Ecran", "600,0"), dire("Mode", "00000000-0000-0000-0000-000000000000"), dire("Mode", "x")), ("10 min".into(), "10 min, jamais sur batterie".into(), "équilibré".into(), "inconnu".into()));
        let g = guid(MODES[0].0).unwrap();
        assert_eq!(dire_guid(&g), MODES[0].0);
        let portable = Alimentation { portable: true, ..Default::default() };
        assert_eq!((portable.a_ma_facon("Ecran", "60"), Alimentation::default().a_ma_facon("Ecran", "60,120")), ("60,60".into(), "60".into()));
    }
    #[test]
    fn ce_pc() {
        let a = lire().unwrap();
        assert!(!a.plans.is_empty() && a.plans.iter().filter(|p| p.actif).count() == 1 && !a.ecran.is_empty(), "{a:?}");
    }
}
