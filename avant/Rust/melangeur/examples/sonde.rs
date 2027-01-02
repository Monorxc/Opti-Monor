//! Combien coûte chaque appel au son, et le niveau est-il lu avant ou après le volume ? Ne règle que le son inaudible joué par cette sonde.
#![allow(dead_code)]
#[path = "../src/langue.rs"]
mod langue;
#[path = "../src/audio.rs"]
mod audio;
#[path = "../src/modele.rs"]
mod modele;
#[path = "faux/reel.rs"]
mod reel;
#[path = "../src/toile.rs"]
mod toile;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::S_OK;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

fn chrono(quoi: &str, mut f: impl FnMut()) {
    let mut v: Vec<f64> = (0..200).map(|_| { let t = Instant::now(); f(); t.elapsed().as_secs_f64() * 1e6 }).collect();
    v.sort_by(|a, b| a.total_cmp(b));
    println!("  {quoi:<34} médiane {:>7.1} µs   pire {:>8.1} µs", v[100], v[199]);
}
fn main() -> Result<()> { unsafe {
    CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    let w = reel::wav(reel::INAUDIBLE);
    PlaySoundW(PCWSTR(w.as_ptr() as _), None, SND_MEMORY | SND_LOOP | SND_ASYNC).ok()?;
    std::thread::sleep(std::time::Duration::from_millis(500));
    let l: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let c = l.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    println!("{} sorties", c.GetCount()?);
    for i in 0..c.GetCount()? {
        let d = c.Item(i)?;
        let m: IAudioMeterInformation = d.Activate(CLSCTX_ALL, None)?;
        let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        println!("sortie {i} : niveau {:.5}", m.GetPeakValue()?);
        chrono("Activate(IAudioSessionManager2)", || { let _ = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None); });
        chrono("niveau de l'appareil", || { let _ = m.GetPeakValue(); });
        chrono("volume de l'appareil (lire)", || { let _ = v.GetMasterVolumeLevelScalar(); });
        let g: IAudioSessionManager2 = d.Activate(CLSCTX_ALL, None)?;
        chrono("lister les programmes", || { let e = g.GetSessionEnumerator().unwrap(); for k in 0..e.GetCount().unwrap() { let _ = e.GetSession(k); } });
        let e = g.GetSessionEnumerator()?;
        for k in 0..e.GetCount()? {
            let s: IAudioSessionControl2 = e.GetSession(k)?.cast()?;
            let (sm, sv): (IAudioMeterInformation, ISimpleAudioVolume) = (s.cast()?, s.cast()?);
            let pid = s.GetProcessId().unwrap_or(0);
            let mut pic = 0f32; for _ in 0..30 { pic = pic.max(sm.GetPeakValue()?); std::thread::sleep(std::time::Duration::from_millis(10)); }
            println!("  pid {pid:<6} état {} (1 = ouvert) pic {pic:.5} volume {:.2} muet {} système {}", s.GetState()?.0, sv.GetMasterVolume()?, sv.GetMute()?.as_bool(), s.IsSystemSoundsSession() == S_OK);
            if pid == std::process::id() {
                chrono("niveau d'un programme", || { let _ = sm.GetPeakValue(); });
                chrono("état d'un programme", || { let _ = s.GetState(); });
                chrono("volume d'un programme (lire)", || { let _ = sv.GetMasterVolume(); });
                let mut x = 0.5f32; chrono("volume d'un programme (régler)", || { x = 1.1 - x; let _ = sv.SetMasterVolume(x, std::ptr::null()); });
                for (v, mu) in [(1.0, false), (0.5, false), (0.1, false), (0.0, false), (1.0, true), (1.0, false)] {
                    sv.SetMasterVolume(v, std::ptr::null())?; sv.SetMute(mu, std::ptr::null())?;
                    std::thread::sleep(std::time::Duration::from_millis(200));
                    let mut pic = 0f32; for _ in 0..30 { pic = pic.max(sm.GetPeakValue()?); std::thread::sleep(std::time::Duration::from_millis(10)); }
                    println!("    réglé à {v:.1}, coupé {mu} : pic lu {pic:.5}, état {}", s.GetState()?.0);
                }
            }
        }
    }
    let _ = PlaySoundW(None, None, SND_FLAGS(0));
    Ok(())
} }
