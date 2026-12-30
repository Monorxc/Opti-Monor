//! La musique en cours, telle que Windows la connaît (Spotify, navigateur…), et le volume.
//! On suit le programme qui joue vraiment, pas le dernier utilisé.
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::DataReader;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Imaging::*;
#[cfg(not(feature = "scenario"))]
use windows::Win32::Media::Audio::{Endpoints::IAudioEndpointVolume, *};
use windows::Win32::System::Com::*;
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piste {
    pub titre: String,
    pub artiste: String,
    pub joue: bool,
    /// Côté en pixels, puis les couleurs (BGRA prémultiplié).
    pub pochette: Option<(u32, Arc<Vec<u8>>)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ordre {
    Precedent,
    LecturePause,
    Suivant,
}

enum Nouvelle {
    Ordre(Ordre),
    /// D'autres programmes jouent, ou se sont fermés.
    Programmes,
    /// Le morceau, ou lecture et pause.
    Morceau,
}

pub struct Musique {
    pub piste: Arc<Mutex<Option<Piste>>>,
    pause: Arc<AtomicBool>,
    vers: Sender<Nouvelle>,
}

/// Les programmes suivis, avec ce qu'il faut pour arrêter de les suivre.
struct Suivie(Session, [i64; 2]);
impl Drop for Suivie {
    fn drop(&mut self) {
        let _ = (self.0.RemovePlaybackInfoChanged(self.1[0]), self.0.RemoveMediaPropertiesChanged(self.1[1]));
    }
}
fn suivre_toutes(g: &GlobalSystemMediaTransportControlsSessionManager, v: &Sender<Nouvelle>) -> Vec<Suivie> {
    let une = |s: Session| {
        let (a, b) = (v.clone(), v.clone());
        let etat = s.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Nouvelle::Morceau); Ok(()) })).ok()?;
        let morceau = s.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Nouvelle::Morceau); Ok(()) })).ok()?;
        Some(Suivie(s, [etat, morceau]))
    };
    g.GetSessions().map(|l| l.into_iter().filter_map(une).collect()).unwrap_or_default()
}

impl Musique {
    pub fn suivre(prevenir: isize, message: u32) -> Musique {
        let (piste, pause) = (Arc::new(Mutex::new(None)), Arc::new(AtomicBool::new(false)));
        let (vers, recues) = channel();
        let (p, arret, v) = (piste.clone(), pause.clone(), vers.clone());
        let _ = std::thread::Builder::new().stack_size(512 << 10).spawn(move || {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let gestion = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().and_then(|o| o.join());
            let Ok(gestion) = gestion else { return };
            let (a, b) = (v.clone(), v.clone());
            let _ = gestion.SessionsChanged(&TypedEventHandler::new(move |_, _| { let _ = a.send(Nouvelle::Programmes); Ok(()) }));
            let _ = gestion.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| { let _ = b.send(Nouvelle::Morceau); Ok(()) }));
            let mut suivies = suivre_toutes(&gestion, &v);
            loop {
                if !arret.load(Ordering::Relaxed) {
                    let avant = p.lock().unwrap_or_else(|e| e.into_inner()).clone();
                    let la = session(&gestion).and_then(|s| lire(&s, avant.as_ref()).ok());
                    if la != avant {
                        *p.lock().unwrap_or_else(|e| e.into_inner()) = la;
                        if unsafe { PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)) }.is_err() {
                            return;
                        }
                    }
                }
                // Rien ne bouge : ce fil dort. Un changement de morceau envoie plusieurs nouvelles de suite, lues en une fois.
                let Ok(premiere) = recues.recv() else { return };
                std::thread::sleep(std::time::Duration::from_millis(60));
                let mut programmes = false;
                for n in std::iter::once(premiere).chain(recues.try_iter().collect::<Vec<_>>()) {
                    match n {
                        Nouvelle::Ordre(o) => {
                            if let Some(s) = session(&gestion) {
                                let _ = match o {
                                    Ordre::Precedent => s.TrySkipPreviousAsync(),
                                    Ordre::LecturePause => s.TryTogglePlayPauseAsync(),
                                    Ordre::Suivant => s.TrySkipNextAsync(),
                                }
                                .and_then(|o| o.join());
                            }
                        }
                        Nouvelle::Programmes => programmes = true,
                        Nouvelle::Morceau => {}
                    }
                }
                if programmes {
                    suivies = suivre_toutes(&gestion, &v);
                }
                let _ = &suivies;
            }
        });
        Musique { piste, pause, vers }
    }
    pub fn ordre(&self, o: Ordre) {
        let _ = self.vers.send(Nouvelle::Ordre(o));
    }
    /// En pause, plus rien n'est lu ; au retour, on relit tout de suite.
    pub fn pauser(&self, oui: bool) {
        if self.pause.swap(oui, Ordering::Relaxed) && !oui {
            let _ = self.vers.send(Nouvelle::Morceau);
        }
    }
    #[cfg(feature = "scenario")]
    pub fn en_pause(&self) -> bool {
        self.pause.load(Ordering::Relaxed)
    }
}

type Session = GlobalSystemMediaTransportControlsSession;

fn joue(s: &Session) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|e| e == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing)
}
fn session(g: &GlobalSystemMediaTransportControlsSessionManager) -> Option<Session> {
    let actuelle = g.GetCurrentSession().ok();
    if actuelle.as_ref().is_some_and(joue) {
        return actuelle;
    }
    g.GetSessions().ok().and_then(|l| l.into_iter().find(joue)).or(actuelle)
}
fn lire(s: &Session, avant: Option<&Piste>) -> Result<Piste> {
    let m = s.TryGetMediaPropertiesAsync()?.join()?;
    let mut p = Piste { titre: m.Title()?.to_string(), artiste: m.Artist()?.to_string(), joue: joue(s), pochette: None };
    if p.titre.is_empty() {
        return Err(E_FAIL.into());
    }
    // Même morceau : la pochette déjà lue sert encore.
    p.pochette = match avant {
        Some(a) if a.titre == p.titre && a.artiste == p.artiste && a.pochette.is_some() => a.pochette.clone(),
        _ => pochette(&m).ok(),
    };
    Ok(p)
}
fn pochette(m: &GlobalSystemMediaTransportControlsSessionMediaProperties) -> Result<(u32, Arc<Vec<u8>>)> {
    let flux = m.Thumbnail()?.OpenReadAsync()?.join()?;
    let n = flux.Size()?.min(8 << 20) as u32;
    let lecteur = DataReader::CreateDataReader(&flux)?;
    let n = lecteur.LoadAsync(n)?.join()?;
    let mut octets = vec![0u8; n as usize];
    lecteur.ReadBytes(&mut octets)?;
    reduire(&octets, 144)
}
/// Image quelconque vers un carré de `cote` pixels.
pub fn reduire(octets: &[u8], cote: u32) -> Result<(u32, Arc<Vec<u8>>)> {
    unsafe {
        let f: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let flux = f.CreateStream()?;
        flux.InitializeFromMemory(octets)?;
        let image = f.CreateDecoderFromStream(&flux, std::ptr::null(), WICDecodeMetadataCacheOnDemand)?.GetFrame(0)?;
        let (mut l, mut h) = (0, 0);
        image.GetSize(&mut l, &mut h)?;
        let c = l.min(h).max(1);
        // Le carré du milieu : les vidéos ont une image large.
        let coupe = f.CreateBitmapClipper()?;
        coupe.Initialize(&image, &WICRect { X: ((l - c) / 2) as i32, Y: ((h - c) / 2) as i32, Width: c as i32, Height: c as i32 })?;
        let petit = f.CreateBitmapScaler()?;
        petit.Initialize(&coupe, cote, cote, WICBitmapInterpolationModeFant)?;
        let bon = f.CreateFormatConverter()?;
        bon.Initialize(&petit, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom)?;
        let mut px = vec![0u8; (cote * cote * 4) as usize];
        bon.CopyPixels(std::ptr::null(), cote * 4, &mut px)?;
        Ok((cote, Arc::new(px)))
    }
}

#[cfg(not(feature = "scenario"))]
fn volume() -> Result<IAudioEndpointVolume> {
    unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        e.GetDefaultAudioEndpoint(eRender, eConsole)?.Activate(CLSCTX_ALL, None)
    }
}
/// Un cran de molette : 2 %, comme la barre de Windows. Rend le nouveau volume, de 0 à 1.
#[cfg(not(feature = "scenario"))]
pub fn regler_volume(crans: i32) -> Result<f32> {
    unsafe {
        let v = volume()?;
        let n = (v.GetMasterVolumeLevelScalar()? + crans as f32 * 0.02).clamp(0.0, 1.0);
        v.SetMasterVolumeLevelScalar(n, std::ptr::null())?;
        Ok(n)
    }
}
/// Coupe le son, ou le remet.
#[cfg(not(feature = "scenario"))]
pub fn couper() -> Result<()> {
    unsafe {
        let v = volume()?;
        v.SetMute(!v.GetMute()?.as_bool(), std::ptr::null())
    }
}
#[cfg(feature = "scenario")]
pub fn regler_volume(crans: i32) -> Result<f32> {
    crate::scenario::noter_ouverture(&format!("volume {crans}"));
    Ok((0.5 + crans as f32 * 0.02).clamp(0.0, 1.0))
}
#[cfg(feature = "scenario")]
pub fn couper() -> Result<()> {
    crate::scenario::noter_ouverture("muet");
    Ok(())
}
