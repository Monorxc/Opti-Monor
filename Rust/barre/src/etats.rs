//! Le son, le réseau et la batterie du PC, pour le bouton des réglages rapides. Rien n'est relu en boucle : Windows prévient.
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Networking::WinSock::AF_UNSPEC;
use windows::Win32::System::Com::*;
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Reseau {
    #[default]
    Aucun,
    Cable,
    SansFil,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Etats {
    /// Volume de 0 à 1, et si le son est coupé.
    pub son: Option<(f32, bool)>,
    pub reseau: Reseau,
    /// Batterie d'un portable : pour cent, et si elle charge.
    pub pile: Option<(u8, bool)>,
    /// Clés et disques USB : la lettre et le nom.
    pub cles: Vec<(char, String)>,
    /// Les programmes qui se servent du micro.
    pub micro: Vec<String>,
}
impl Etats {
    pub fn dessin_son(&self) -> char {
        match self.son {
            Some((_, true)) | None => '\u{E74F}',
            Some((v, _)) if v < 0.005 => '\u{E992}',
            Some((v, _)) if v < 0.34 => '\u{E993}',
            Some((v, _)) if v < 0.67 => '\u{E994}',
            _ => '\u{E995}',
        }
    }
    pub fn dessin_reseau(&self) -> char {
        match self.reseau {
            Reseau::Aucun => '\u{F384}',
            Reseau::Cable => '\u{E839}',
            Reseau::SansFil => '\u{E701}',
        }
    }
}

enum Nouvelle {
    Son,
    Sortie,
    Reseau,
    Pile,
    Cles,
    Micro,
}

#[implement(IAudioEndpointVolumeCallback)]
struct Ecoute(Sender<Nouvelle>);
impl IAudioEndpointVolumeCallback_Impl for Ecoute_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        let _ = self.0.send(Nouvelle::Son);
        Ok(())
    }
}
#[implement(IMMNotificationClient)]
struct Sorties(Sender<Nouvelle>);
impl IMMNotificationClient_Impl for Sorties_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, flux: EDataFlow, role: ERole, _: &PCWSTR) -> Result<()> {
        if flux == eRender && role == eConsole {
            let _ = self.0.send(Nouvelle::Sortie);
        }
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
unsafe extern "system" fn reseau_change(suite: *const core::ffi::c_void, _: *const MIB_IPINTERFACE_ROW, _: MIB_NOTIFICATION_TYPE) {
    let _ = (*(suite as *const Sender<Nouvelle>)).send(Nouvelle::Reseau);
}

pub struct Suivi {
    pub etats: Arc<Mutex<Etats>>,
    vers: Sender<Nouvelle>,
}
impl Suivi {
    pub fn suivre(prevenir: isize, message: u32) -> Suivi {
        let etats: Arc<Mutex<Etats>> = Default::default();
        let (vers, recues) = channel();
        let (e, v) = (etats.clone(), vers.clone());
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            let ecoute: IAudioEndpointVolumeCallback = Ecoute(v.clone()).into();
            let sorties: IMMNotificationClient = Sorties(v.clone()).into();
            let usine: Option<IMMDeviceEnumerator> = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok();
            if let Some(u) = &usine {
                let _ = u.RegisterEndpointNotificationCallback(&sorties);
            }
            let mut suivi_reseau = HANDLE::default();
            // Gardé jusqu'à la fin du programme : Windows peut encore s'en servir pendant la fermeture.
            let suite: &'static Sender<Nouvelle> = Box::leak(Box::new(v));
            let _ = NotifyIpInterfaceChange(AF_UNSPEC, Some(reseau_change), Some(suite as *const _ as _), false, &mut suivi_reseau);
            crate::materiel::suivre_micro(|| _ = suite.send(Nouvelle::Micro));
            let mut son: Option<IAudioEndpointVolume> = None;
            let mut quoi = Some(Nouvelle::Sortie);
            loop {
                let mut la = e.lock().unwrap_or_else(|e| e.into_inner()).clone();
                match quoi {
                    Some(Nouvelle::Sortie) => {
                        if let Some(s) = son.take() {
                            let _ = s.UnregisterControlChangeNotify(&ecoute);
                        }
                        son = usine.as_ref().and_then(|u| u.GetDefaultAudioEndpoint(eRender, eConsole).ok()?.Activate(CLSCTX_ALL, None).ok());
                        if let Some(s) = &son {
                            let _ = s.RegisterControlChangeNotify(&ecoute);
                        }
                        (la.son, la.reseau, la.pile) = (lire_son(&son), lire_reseau(), lire_pile());
                        (la.cles, la.micro) = (crate::materiel::cles(), crate::materiel::micro());
                    }
                    Some(Nouvelle::Son) => la.son = lire_son(&son),
                    Some(Nouvelle::Reseau) => la.reseau = lire_reseau(),
                    Some(Nouvelle::Pile) => la.pile = lire_pile(),
                    Some(Nouvelle::Cles) => la.cles = crate::materiel::cles(),
                    Some(Nouvelle::Micro) => la.micro = crate::materiel::micro(),
                    None => {}
                }
                let change = {
                    let mut g = e.lock().unwrap_or_else(|e| e.into_inner());
                    let c = *g != la;
                    *g = la;
                    c
                };
                if change && PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)).is_err() {
                    return;
                }
                quoi = recues.recv().ok();
                if quoi.is_none() {
                    return;
                }
            }
        });
        Suivi { etats, vers }
    }
    /// Windows vient de dire que l'alimentation a changé.
    pub fn pile(&self) {
        let _ = self.vers.send(Nouvelle::Pile);
    }
    /// Un disque vient d'arriver ou de partir.
    pub fn cles(&self) {
        let _ = self.vers.send(Nouvelle::Cles);
    }
    pub fn la(&self) -> Etats {
        self.etats.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

fn lire_son(s: &Option<IAudioEndpointVolume>) -> Option<(f32, bool)> {
    let s = s.as_ref()?;
    unsafe { Some(((s.GetMasterVolumeLevelScalar().ok()? * 100.0).round() / 100.0, s.GetMute().ok()?.as_bool())) }
}
/// Par où passerait une demande vers Internet. Rien n'est envoyé.
fn lire_reseau() -> Reseau {
    unsafe {
        let mut n = 0u32;
        if GetBestInterface(u32::from_ne_bytes([1, 1, 1, 1]), &mut n) != 0 {
            return Reseau::Aucun;
        }
        let mut l = MIB_IF_ROW2 { InterfaceIndex: n, ..Default::default() };
        if GetIfEntry2(&mut l).is_err() {
            return Reseau::Aucun;
        }
        if l.Type == IF_TYPE_IEEE80211 { Reseau::SansFil } else { Reseau::Cable }
    }
}
fn lire_pile() -> Option<(u8, bool)> {
    let mut p = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut p) }.ok()?;
    // 128 : pas de batterie ; 255 : Windows ne sait pas.
    (p.BatteryFlag & 128 == 0 && p.BatteryFlag != 255 && p.BatteryLifePercent <= 100).then_some((p.BatteryLifePercent, p.ACLineStatus == 1))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dessins() {
        let e = |son| Etats { son, ..Default::default() }.dessin_son();
        assert_eq!([e(None), e(Some((0.5, true))), e(Some((0.0, false))), e(Some((0.2, false))), e(Some((1.0, false)))], ['\u{E74F}', '\u{E74F}', '\u{E992}', '\u{E993}', '\u{E995}']);
    }
    /// Lecture seule du vrai PC.
    #[test]
    fn vrais_etats() {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        println!("{:?} {:?}", lire_reseau(), lire_pile());
    }
}
