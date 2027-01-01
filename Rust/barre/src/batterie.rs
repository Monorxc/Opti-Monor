//! Batterie faible, puis critique : sans l'Explorateur, plus personne ne prévenait avant que le portable s'éteigne. Une seule fois par seuil,
//! et de nouveau après une charge. Les seuils sont ceux du mode d'alimentation choisi dans Windows ; c'est toujours lui qui met en veille.
use crate::langue::{t, tf};
use std::cell::Cell;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::Media::Audio::{PlaySoundW, SND_ALIAS, SND_ASYNC, SND_NODEFAULT};
use windows::Win32::System::Power::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const GROUPE: GUID = GUID::from_u128(0xe73a048d_bf27_4f12_9731_8b2076e8891f);
const CRITIQUE: GUID = GUID::from_u128(0x9a66d8d7_4ff7_4ef9_b5a2_5a326ca2a469);
const FAIBLE: GUID = GUID::from_u128(0x8183ba9a_e910_48da_8769_14ae6dc1170a);
/// Ce que Windows envoie à chaque pour cent.
pub const RESTE: GUID = GUID::from_u128(0xa7ad8041_b45a_4cae_87a3_eecbb468a9e1);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Suivi {
    /// 0 : rien de dit, 1 : faible, 2 : critique.
    dit: u8,
    /// Un jeu est devant : ce sera dit quand il le laissera voir.
    garde: u8,
}
impl Suivi {
    /// Ce qui est à dire maintenant. `seuils` : faible, puis critique.
    fn voir(&mut self, reste: u8, branche: bool, cache: bool, seuils: (u8, u8)) -> u8 {
        if branche || reste > seuils.0 + 5 {
            *self = Suivi::default();
            return 0;
        }
        let ici = if reste <= seuils.1 { 2 } else { (reste <= seuils.0) as u8 };
        if ici > self.dit {
            (self.dit, self.garde) = (ici, ici);
        }
        if cache { 0 } else { std::mem::take(&mut self.garde) }
    }
}
thread_local! {
    static SUIVI: Cell<Suivi> = Cell::default();
    static INSCRIT: Cell<isize> = const { Cell::new(0) };
    static ATTENTE: Cell<usize> = const { Cell::new(0) };
}

pub fn tenir(chef: HWND, oui: bool) {
    let inscrit = INSCRIT.replace(0);
    if inscrit != 0 {
        let _ = unsafe { UnregisterPowerSettingNotification(HPOWERNOTIFY(inscrit)) };
    }
    arreter();
    SUIVI.take();
    if oui && etat().is_some() {
        if let Ok(h) = unsafe { RegisterPowerSettingNotification(HANDLE(chef.0), &RESTE, DEVICE_NOTIFY_WINDOW_HANDLE) } {
            INSCRIT.set(h.0);
        }
        voir();
    }
}
/// Le pour cent qui reste, et si le courant est là. Rien : pas de batterie.
fn etat() -> Option<(u8, bool)> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s) }.ok()?;
    (s.BatteryFlag & 128 == 0 && s.BatteryLifePercent <= 100).then_some((s.BatteryLifePercent, s.ACLineStatus != 0))
}
fn seuils() -> (u8, u8) {
    let lire = |quoi: &GUID, sinon: u8| unsafe {
        let mut mode = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut mode).is_err() {
            return sinon;
        }
        let mut n = 0u32;
        let lu = PowerReadDCValueIndex(None, Some(mode), Some(&GROUPE), Some(quoi), &mut n) == 0;
        let _ = LocalFree(Some(HLOCAL(mode as _)));
        if lu && (1..=60).contains(&n) { n as u8 } else { sinon }
    };
    let (faible, critique) = (lire(&FAIBLE, 10), lire(&CRITIQUE, 5));
    (faible.max(critique + 1), critique)
}
/// À chaque nouvelle de Windows sur le courant.
pub fn voir() {
    if INSCRIT.get() == 0 {
        return;
    }
    let Some((reste, branche)) = etat() else { return };
    let jeu = un_jeu_devant();
    let mut s = SUIVI.get();
    let dire = s.voir(reste, branche, jeu, seuils());
    SUIVI.set(s);
    if dire != 0 {
        annoncer(&annonce(reste, dire == 2));
    }
    // Pendant un jeu, seulement s'il reste quelque chose à dire.
    if s.garde != 0 && ATTENTE.get() == 0 {
        ATTENTE.set(unsafe { SetTimer(None, 0, 20_000, Some(revoir)) });
    } else if s.garde == 0 {
        arreter();
    }
}
/// De quoi faire une carte.
pub struct Annonce {
    pub titre: String,
    pub texte: String,
    /// Dans la police d'icônes de Windows.
    #[allow(dead_code)] // pour les cartes de notification
    pub icone: char,
    pub grave: bool,
}
pub fn annonce(reste: u8, grave: bool) -> Annonce {
    let titre = tf(if grave { "Batterie presque vide : %1 %" } else { "Batterie faible : %1 %" }, &[&reste.to_string()]);
    Annonce { titre, texte: t(if grave { "Branche le chargeur maintenant" } else { "Pense à brancher le chargeur" }).into(), icone: if grave { '\u{E850}' } else { '\u{E851}' }, grave }
}
/// Le seul endroit à relier aux cartes de notification. En attendant, un mot au bas de l'écran.
fn annoncer(a: &Annonce) {
    crate::capture::dire_a_part(&format!("{}. {}", a.titre, a.texte));
    let son = if a.grave { w!("CriticalBatteryAlarm") } else { w!("LowBatteryAlarm") };
    let _ = unsafe { PlaySoundW(son, None, SND_ALIAS | SND_ASYNC | SND_NODEFAULT) };
}
fn arreter() {
    let n = ATTENTE.replace(0);
    if n != 0 {
        let _ = unsafe { KillTimer(None, n) };
    }
}
extern "system" fn revoir(_: HWND, _: u32, _: usize, _: u32) {
    voir();
}
pub fn un_jeu_devant() -> bool {
    unsafe {
        let f = GetForegroundWindow();
        let mut m = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        GetMonitorInfoW(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST), &mut m).as_bool() && crate::fenetres::plein_ecran(f, m.rcMonitor)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    const S: (u8, u8) = (10, 5);
    #[test]
    fn une_fois_par_seuil() {
        let mut s = Suivi::default();
        let v: Vec<u8> = [30, 11, 10, 9, 6, 5, 4, 3].iter().map(|n| s.voir(*n, false, false, S)).collect();
        assert_eq!(v, [0, 0, 1, 0, 0, 2, 0, 0]);
        assert_eq!(s.voir(3, true, false, S), 0);
        assert_eq!(s.voir(4, false, false, S), 2, "débranché de nouveau");
    }
    #[test]
    fn un_jeu_le_retarde() {
        let mut s = Suivi::default();
        assert_eq!((s.voir(9, false, true, S), s.voir(8, false, true, S)), (0, 0));
        assert_eq!((s.voir(8, false, false, S), s.voir(7, false, false, S)), (1, 0));
        // Critique pendant le jeu : un seul mot ensuite, le plus grave.
        assert_eq!((s.voir(5, false, true, S), s.voir(4, false, false, S), s.voir(4, false, false, S)), (0, 2, 0));
    }
    #[test]
    fn seuils_de_windows() {
        let (f, c) = seuils();
        assert!(c > 0 && f > c && f <= 61, "{f} {c}");
    }
}
