//! De faux appareils, au niveau de l'interface de Windows elle-même : le mélangeur passe par ses vrais appels sans toucher au son du PC.
//! Reprend la capture d'une personne qui a SteelSeries Sonar : dix sorties, dont huit où rien ne joue.
#![allow(dead_code, non_snake_case)]
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::StructuredStorage::PROPVARIANT;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::PropertiesSystem::*;

/// Ce qu'un programme fait de son flux.
#[derive(Clone, Copy, PartialEq)]
pub enum Jeu {
    /// Flux arrêté.
    Rien,
    /// Flux ouvert, mais muet : un fond d'écran animé sans son, un appel où personne ne parle.
    Silence,
    Musique,
    /// Une phrase, une pause, une phrase.
    Parole,
}

pub struct Programme {
    pub nom: &'static str,
    pub pid: u32,
    pub jeu: Mutex<Jeu>,
    pub volume: Mutex<f32>,
    pub muet: Mutex<bool>,
}
pub struct Sortie {
    pub nom: &'static str,
    pub entree: bool,
    pub forme: u32,
    pub volume: Mutex<f32>,
    pub muet: Mutex<bool>,
    pub programmes: Mutex<Vec<&'static Programme>>,
    pub avertir: Mutex<Vec<AgileReference<IAudioEndpointVolumeCallback>>>,
}

/// Durée de chaque appel à l'appareil lent, en microsecondes ; et lequel c'est.
pub static LENTEUR: AtomicU64 = AtomicU64::new(0);
pub static LENT: AtomicU32 = AtomicU32::new(u32::MAX);
/// Combien d'appels en tout, et combien de réglages de volume.
pub static APPELS: AtomicU64 = AtomicU64::new(0);
pub static REGLAGES: AtomicU64 = AtomicU64::new(0);

/// Un appel prend le temps mesuré sur un vrai PC (`sonde.exe`), ou beaucoup plus sur l'appareil lent.
fn couter(s: usize, us: u64) {
    APPELS.fetch_add(1, Relaxed);
    if LENT.load(Relaxed) == s as u32 && LENTEUR.load(Relaxed) > us {
        std::thread::sleep(Duration::from_micros(LENTEUR.load(Relaxed)));
    } else {
        let t = Instant::now();
        while t.elapsed() < Duration::from_micros(us) {
            std::hint::spin_loop();
        }
    }
}

const SONAR: &str = "(SteelSeries Sonar Virtual Audio Device)";
pub fn sorties() -> &'static [Sortie] {
    static S: OnceLock<Vec<Sortie>> = OnceLock::new();
    S.get_or_init(|| {
        let sys = |v| ("*", v, Jeu::Rien);
        let s = |nom: String, entree, forme, volume, p: Vec<(&'static str, f32, Jeu)>| Sortie {
            nom: nom.leak(),
            entree,
            forme,
            volume: Mutex::new(volume),
            muet: Mutex::new(false),
            avertir: Mutex::new(vec![]),
            programmes: Mutex::new(p.into_iter().map(|(n, v, j)| programme(n, v, j)).collect()),
        };
        use Jeu::*;
        vec![
            s(format!("SteelSeries Sonar - Gaming {SONAR}"), false, 3, 1.0, vec![("Claude", 1.0, Rien), ("Discord", 1.0, Parole), ("Spotify", 0.42, Musique), ("SteelSeriesSonar", 1.0, Silence), ("wallpaper64", 1.0, Silence), sys(1.0)]),
            s("27GP950 (NVIDIA High Definition Audio)".into(), false, 9, 1.0, vec![sys(1.0)]),
            s("Haut-parleurs (2- DualSense Edge Wireless Controller)".into(), false, 1, 0.0, vec![sys(1.0)]),
            s("Haut-parleurs (PD100X Podcast Microphone)".into(), false, 1, 1.0, vec![sys(1.0)]),
            // Sonar rejoue ici, par audiodg, ce que les programmes envoient à ses sorties virtuelles.
            s("Haut-parleurs (PRO X 2 LIGHTSPEED)".into(), false, 1, 1.0, vec![("audiodg", 1.0, Musique), ("Claude", 1.0, Rien), ("Discord", 1.0, Rien), ("Spotify", 0.42, Rien), ("Steam", 1.0, Rien), ("SteelSeriesSonar", 1.0, Silence), ("wallpaper64", 1.0, Rien), sys(0.96)]),
            s("LG TV (NVIDIA High Definition Audio)".into(), false, 9, 1.0, vec![sys(1.0)]),
            s(format!("SteelSeries Sonar - Aux {SONAR}"), false, 1, 1.0, vec![sys(1.0)]),
            s(format!("SteelSeries Sonar - Chat {SONAR}"), false, 1, 1.0, vec![sys(1.0)]),
            s(format!("SteelSeries Sonar - Media {SONAR}"), false, 1, 1.0, vec![sys(1.0)]),
            s(format!("SteelSeries Sonar - Microphone {SONAR}"), false, 1, 1.0, vec![sys(1.0)]),
            s("Microphone (PD100X Podcast Microphone)".into(), true, 4, 0.8, vec![]),
        ]
    })
}

const NOMS: [&str; 8] = ["*", "Claude", "Discord", "Spotify", "SteelSeriesSonar", "wallpaper64", "audiodg", "Steam"];
/// Des numéros qu'aucun vrai programme ne porte (Windows les donne de quatre en quatre).
const PREMIER: u32 = 0x7000_0001;

pub fn programme(nom: &'static str, volume: f32, jeu: Jeu) -> &'static Programme {
    let pid = if nom == "*" { 0 } else { PREMIER + 4 * NOMS.iter().position(|n| *n == nom).unwrap() as u32 };
    Box::leak(Box::new(Programme { nom, pid, jeu: Mutex::new(jeu), volume: Mutex::new(volume), muet: Mutex::new(false) }))
}
pub fn trouver(s: usize, nom: &str) -> &'static Programme {
    sorties()[s].programmes.lock().unwrap().iter().find(|p| p.nom == nom).unwrap()
}

/// Le fichier d'un faux programme : le vrai s'il est installé ici, pour son nom et son image. `FAUX_CLAUDE=…` l'impose.
pub fn chemin(pid: u32) -> Option<String> {
    let nom = NOMS.get((pid.checked_sub(PREMIER)? / 4) as usize)?;
    let v = |n: &str| std::env::var(n).unwrap_or_default();
    let vrai = match *nom {
        "Discord" => std::fs::read_dir(format!(r"{}\Discord", v("LOCALAPPDATA"))).ok().and_then(|d| d.flatten().map(|d| d.path().join("Discord.exe")).find(|p| p.is_file())).map(|p| p.display().to_string()),
        "Spotify" => Some(format!(r"{}\Spotify\Spotify.exe", v("APPDATA"))),
        "Steam" => Some(format!(r"{}\Steam\steam.exe", v("ProgramFiles(x86)"))),
        "wallpaper64" => Some(format!(r"{}\Steam\steamapps\common\wallpaper_engine\wallpaper64.exe", v("ProgramFiles(x86)"))),
        _ => None,
    };
    let impose = std::env::var(format!("FAUX_{}", nom.to_uppercase())).ok();
    Some(impose.or(vrai).filter(|p| std::path::Path::new(p).is_file()).unwrap_or_else(|| format!(r"C:\Faux\{nom}.exe")))
}

fn depuis() -> f32 {
    static T: OnceLock<Instant> = OnceLock::new();
    T.get_or_init(Instant::now).elapsed().as_secs_f32()
}
/// Fige les niveaux, pour des photos toujours pareilles.
pub static FIGE: AtomicU32 = AtomicU32::new(0);
fn pic(j: Jeu) -> f32 {
    let t = if FIGE.load(Relaxed) != 0 { 0.4 } else { depuis() };
    match j {
        Jeu::Rien | Jeu::Silence => 0.0,
        Jeu::Musique => 0.55 + 0.35 * (t * 9.0).sin() * (t * 2.3).cos(),
        Jeu::Parole => if t % 3.0 < 1.4 { 0.35 + 0.2 * (t * 14.0).sin() } else { 0.0 },
    }
}

fn texte(t: &str) -> PWSTR {
    unsafe { windows::Win32::UI::Shell::SHStrDupW(&HSTRING::from(t)).unwrap() }
}
fn non<T>() -> Result<T> {
    Err(E_NOTIMPL.into())
}

pub fn liste() -> IMMDeviceEnumerator {
    Liste.into()
}
#[implement(IMMDeviceEnumerator)]
struct Liste;
#[implement(IMMDeviceCollection)]
struct Collection(Vec<usize>);
#[implement(IMMDevice, IPropertyStore)]
struct Appareil(usize);
#[implement(IAudioEndpointVolume, IAudioMeterInformation, IAudioSessionManager2)]
struct Materiel(usize);
#[implement(IAudioSessionEnumerator)]
struct Sessions(usize, Vec<&'static Programme>);
#[implement(IAudioSessionControl2, ISimpleAudioVolume, IAudioMeterInformation)]
struct Flux(usize, &'static Programme);

impl IMMDeviceEnumerator_Impl for Liste_Impl {
    fn EnumAudioEndpoints(&self, f: EDataFlow, _: DEVICE_STATE) -> Result<IMMDeviceCollection> {
        Ok(Collection((0..sorties().len()).filter(|i| sorties()[*i].entree == (f == eCapture)).collect()).into())
    }
    fn GetDefaultAudioEndpoint(&self, f: EDataFlow, _: ERole) -> Result<IMMDevice> {
        Ok(Appareil(sorties().iter().position(|s| s.entree == (f == eCapture)).unwrap()).into())
    }
    fn GetDevice(&self, _: &PCWSTR) -> Result<IMMDevice> {
        non()
    }
    fn RegisterEndpointNotificationCallback(&self, _: Ref<IMMNotificationClient>) -> Result<()> {
        Ok(())
    }
    fn UnregisterEndpointNotificationCallback(&self, _: Ref<IMMNotificationClient>) -> Result<()> {
        Ok(())
    }
}
impl IMMDeviceCollection_Impl for Collection_Impl {
    fn GetCount(&self) -> Result<u32> {
        Ok(self.0.len() as u32)
    }
    fn Item(&self, n: u32) -> Result<IMMDevice> {
        Ok(Appareil(self.0[n as usize]).into())
    }
}
impl IMMDevice_Impl for Appareil_Impl {
    fn Activate(&self, iid: *const GUID, _: CLSCTX, _: *const PROPVARIANT, pp: *mut *mut std::ffi::c_void) -> Result<()> {
        couter(self.0, 93);
        let u: IUnknown = Materiel(self.0).into();
        unsafe { u.query(iid, pp).ok() }
    }
    fn OpenPropertyStore(&self, _: STGM) -> Result<IPropertyStore> {
        Ok(Appareil(self.0).into())
    }
    fn GetId(&self) -> Result<PWSTR> {
        Ok(texte(&format!("faux-{:02}", self.0)))
    }
    fn GetState(&self) -> Result<DEVICE_STATE> {
        Ok(DEVICE_STATE_ACTIVE)
    }
}
impl IPropertyStore_Impl for Appareil_Impl {
    fn GetCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetAt(&self, _: u32, _: *mut PROPERTYKEY) -> Result<()> {
        non()
    }
    fn GetValue(&self, k: *const PROPERTYKEY) -> Result<PROPVARIANT> {
        let s = &sorties()[self.0];
        Ok(if unsafe { *k } == PKEY_Device_FriendlyName { PROPVARIANT::from(s.nom) } else { PROPVARIANT::from(s.forme) })
    }
    fn SetValue(&self, _: *const PROPERTYKEY, _: *const PROPVARIANT) -> Result<()> {
        non()
    }
    fn Commit(&self) -> Result<()> {
        non()
    }
}
impl Materiel_Impl {
    /// Windows prévient depuis un autre fil ; ici depuis celui qui règle, ce qui revient au même : le rappel ne fait que poster.
    fn prevenir(&self) {
        for c in sorties()[self.0].avertir.lock().unwrap().iter() {
            let _ = c.resolve().and_then(|c| unsafe { c.OnNotify(std::ptr::null_mut()) });
        }
    }
}
impl IAudioEndpointVolume_Impl for Materiel_Impl {
    fn RegisterControlChangeNotify(&self, c: Ref<IAudioEndpointVolumeCallback>) -> Result<()> {
        sorties()[self.0].avertir.lock().unwrap().push(AgileReference::new(c.ok()?)?);
        Ok(())
    }
    fn UnregisterControlChangeNotify(&self, _: Ref<IAudioEndpointVolumeCallback>) -> Result<()> {
        sorties()[self.0].avertir.lock().unwrap().clear();
        Ok(())
    }
    fn SetMasterVolumeLevelScalar(&self, v: f32, _: *const GUID) -> Result<()> {
        couter(self.0, 80);
        REGLAGES.fetch_add(1, Relaxed);
        *sorties()[self.0].volume.lock().unwrap() = v;
        self.prevenir();
        Ok(())
    }
    fn GetMasterVolumeLevelScalar(&self) -> Result<f32> {
        couter(self.0, 21);
        Ok(*sorties()[self.0].volume.lock().unwrap())
    }
    fn SetMute(&self, m: BOOL, _: *const GUID) -> Result<()> {
        couter(self.0, 80);
        *sorties()[self.0].muet.lock().unwrap() = m.as_bool();
        self.prevenir();
        Ok(())
    }
    fn GetMute(&self) -> Result<BOOL> {
        couter(self.0, 21);
        Ok((*sorties()[self.0].muet.lock().unwrap()).into())
    }
    fn GetChannelCount(&self) -> Result<u32> {
        non()
    }
    fn SetMasterVolumeLevel(&self, _: f32, _: *const GUID) -> Result<()> {
        non()
    }
    fn GetMasterVolumeLevel(&self) -> Result<f32> {
        non()
    }
    fn SetChannelVolumeLevel(&self, _: u32, _: f32, _: *const GUID) -> Result<()> {
        non()
    }
    fn SetChannelVolumeLevelScalar(&self, _: u32, _: f32, _: *const GUID) -> Result<()> {
        non()
    }
    fn GetChannelVolumeLevel(&self, _: u32) -> Result<f32> {
        non()
    }
    fn GetChannelVolumeLevelScalar(&self, _: u32) -> Result<f32> {
        non()
    }
    fn GetVolumeStepInfo(&self, _: *mut u32, _: *mut u32) -> Result<()> {
        non()
    }
    fn VolumeStepUp(&self, _: *const GUID) -> Result<()> {
        non()
    }
    fn VolumeStepDown(&self, _: *const GUID) -> Result<()> {
        non()
    }
    fn QueryHardwareSupport(&self) -> Result<u32> {
        non()
    }
    fn GetVolumeRange(&self, _: *mut f32, _: *mut f32, _: *mut f32) -> Result<()> {
        non()
    }
}
impl IAudioMeterInformation_Impl for Materiel_Impl {
    fn GetPeakValue(&self) -> Result<f32> {
        couter(self.0, 46);
        Ok(sorties()[self.0].programmes.lock().unwrap().iter().map(|p| if *p.muet.lock().unwrap() { 0.0 } else { pic(*p.jeu.lock().unwrap()) * *p.volume.lock().unwrap() }).fold(0.0, f32::max))
    }
    fn GetMeteringChannelCount(&self) -> Result<u32> {
        non()
    }
    fn GetChannelsPeakValues(&self, _: u32, _: *mut f32) -> Result<()> {
        non()
    }
    fn QueryHardwareSupport(&self) -> Result<u32> {
        non()
    }
}
impl IAudioSessionManager_Impl for Materiel_Impl {
    fn GetAudioSessionControl(&self, _: *const GUID, _: u32) -> Result<IAudioSessionControl> {
        non()
    }
    fn GetSimpleAudioVolume(&self, _: *const GUID, _: u32) -> Result<ISimpleAudioVolume> {
        non()
    }
}
impl IAudioSessionManager2_Impl for Materiel_Impl {
    fn GetSessionEnumerator(&self) -> Result<IAudioSessionEnumerator> {
        let p = sorties()[self.0].programmes.lock().unwrap().clone();
        // 0,41 ms mesurée pour six programmes.
        couter(self.0, 68 * p.len() as u64);
        Ok(Sessions(self.0, p).into())
    }
    fn RegisterSessionNotification(&self, _: Ref<IAudioSessionNotification>) -> Result<()> {
        non()
    }
    fn UnregisterSessionNotification(&self, _: Ref<IAudioSessionNotification>) -> Result<()> {
        non()
    }
    fn RegisterDuckNotification(&self, _: &PCWSTR, _: Ref<IAudioVolumeDuckNotification>) -> Result<()> {
        non()
    }
    fn UnregisterDuckNotification(&self, _: Ref<IAudioVolumeDuckNotification>) -> Result<()> {
        non()
    }
}
impl IAudioSessionEnumerator_Impl for Sessions_Impl {
    fn GetCount(&self) -> Result<i32> {
        Ok(self.1.len() as i32)
    }
    fn GetSession(&self, n: i32) -> Result<IAudioSessionControl> {
        let c: IAudioSessionControl2 = Flux(self.0, self.1[n as usize]).into();
        c.cast()
    }
}
impl IAudioSessionControl_Impl for Flux_Impl {
    fn GetState(&self) -> Result<AudioSessionState> {
        couter(self.0, 21);
        Ok(if *self.1.jeu.lock().unwrap() == Jeu::Rien { AudioSessionStateInactive } else { AudioSessionStateActive })
    }
    fn GetDisplayName(&self) -> Result<PWSTR> {
        non()
    }
    fn SetDisplayName(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        non()
    }
    fn GetIconPath(&self) -> Result<PWSTR> {
        non()
    }
    fn SetIconPath(&self, _: &PCWSTR, _: *const GUID) -> Result<()> {
        non()
    }
    fn GetGroupingParam(&self) -> Result<GUID> {
        non()
    }
    fn SetGroupingParam(&self, _: *const GUID, _: *const GUID) -> Result<()> {
        non()
    }
    fn RegisterAudioSessionNotification(&self, _: Ref<IAudioSessionEvents>) -> Result<()> {
        non()
    }
    fn UnregisterAudioSessionNotification(&self, _: Ref<IAudioSessionEvents>) -> Result<()> {
        non()
    }
}
impl IAudioSessionControl2_Impl for Flux_Impl {
    fn GetSessionIdentifier(&self) -> Result<PWSTR> {
        non()
    }
    fn GetSessionInstanceIdentifier(&self) -> Result<PWSTR> {
        Ok(texte(&format!("faux-{}-{}", self.0, self.1.nom)))
    }
    fn GetProcessId(&self) -> Result<u32> {
        Ok(self.1.pid)
    }
    fn IsSystemSoundsSession(&self) -> HRESULT {
        if self.1.pid == 0 { S_OK } else { S_FALSE }
    }
    fn SetDuckingPreference(&self, _: BOOL) -> Result<()> {
        non()
    }
}
impl ISimpleAudioVolume_Impl for Flux_Impl {
    fn SetMasterVolume(&self, v: f32, _: *const GUID) -> Result<()> {
        couter(self.0, 80);
        REGLAGES.fetch_add(1, Relaxed);
        *self.1.volume.lock().unwrap() = v;
        Ok(())
    }
    fn GetMasterVolume(&self) -> Result<f32> {
        couter(self.0, 21);
        Ok(*self.1.volume.lock().unwrap())
    }
    fn SetMute(&self, m: BOOL, _: *const GUID) -> Result<()> {
        couter(self.0, 80);
        *self.1.muet.lock().unwrap() = m.as_bool();
        Ok(())
    }
    fn GetMute(&self) -> Result<BOOL> {
        couter(self.0, 21);
        Ok((*self.1.muet.lock().unwrap()).into())
    }
}
impl IAudioMeterInformation_Impl for Flux_Impl {
    fn GetPeakValue(&self) -> Result<f32> {
        couter(self.0, 47);
        Ok(pic(*self.1.jeu.lock().unwrap()))
    }
    fn GetMeteringChannelCount(&self) -> Result<u32> {
        non()
    }
    fn GetChannelsPeakValues(&self, _: u32, _: *mut f32) -> Result<()> {
        non()
    }
    fn QueryHardwareSupport(&self) -> Result<u32> {
        non()
    }
}
