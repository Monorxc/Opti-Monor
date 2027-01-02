//! Mesure le micro par défaut : réglages, niveaux, bruit de fond. Aucun son n'est gardé ni écrit, seulement des nombres.
use windows::core::*;
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;

fn db(v: f64) -> f64 {
    20.0 * v.max(1e-7).log10()
}
/// Filtre passe-haut ou passe-bas du second ordre.
struct Filtre([f64; 5], [f64; 4]);
impl Filtre {
    fn new(haut: bool, f: f64, fe: f64) -> Filtre {
        let w = 2.0 * std::f64::consts::PI * f / fe;
        let (c, a) = (w.cos(), w.sin() / std::f64::consts::SQRT_2);
        let b = if haut { [(1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0] } else { [(1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0] };
        Filtre([b[0] / (1.0 + a), b[1] / (1.0 + a), b[2] / (1.0 + a), -2.0 * c / (1.0 + a), (1.0 - a) / (1.0 + a)], [0.0; 4])
    }
    fn passer(&mut self, x: f64) -> f64 {
        let (k, z) = (&self.0, &mut self.1);
        let y = k[0] * x + k[1] * z[0] + k[2] * z[1] - k[3] * z[2] - k[4] * z[3];
        *z = [x, z[0], y, z[2]];
        y
    }
}

fn main() -> Result<()> {
    let duree: f64 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(45.0);
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        for (n, r) in [("console", eConsole), ("communications", eCommunications)] {
            println!("micro par défaut ({n}) : {}", e.GetDefaultAudioEndpoint(eCapture, r)?.GetId()?.to_string().unwrap());
        }
        let d = e.GetDefaultAudioEndpoint(eCapture, eConsole)?;
        let v: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        if let Some(g) = std::env::args().nth(2).and_then(|a| a.parse().ok()) {
            println!("gain : {:.1} -> {g:.1} dB", v.GetMasterVolumeLevel()?);
            v.SetMasterVolumeLevel(g, std::ptr::null())?;
        }
        let (mut a, mut b, mut c) = (0f32, 0f32, 0f32);
        v.GetVolumeRange(&mut a, &mut b, &mut c)?;
        println!("volume Windows {:.0} % = {:.1} dB (de {a:.1} à {b:.1} dB, pas {c:.2}) coupé={} matériel={:#x}", v.GetMasterVolumeLevelScalar()? * 100.0, v.GetMasterVolumeLevel()?, v.GetMute()?.as_bool(), v.QueryHardwareSupport()?);
        let k: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        let f = k.GetMixFormat()?;
        let (fe, canaux, bits) = ((*f).nSamplesPerSec as f64, (*f).nChannels as usize, (*f).wBitsPerSample);
        println!("moteur : {fe} Hz, {canaux} voie(s), {bits} bits");
        k.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 2_000_000, 0, f, None)?;
        let g: IAudioCaptureClient = k.GetService()?;
        k.Start()?;
        let (mut grave, mut voix, mut souffle) = (Filtre::new(false, 90.0, fe), Filtre::new(true, 90.0, fe), Filtre::new(true, 6000.0, fe));
        let bloc = (fe * 0.05) as usize;
        let (mut n, mut s, mut pic, mut satures) = (0usize, [0f64; 4], 0f64, 0u32);
        let mut blocs: Vec<[f64; 4]> = vec![];
        let t = std::time::Instant::now();
        while t.elapsed().as_secs_f64() < duree {
            std::thread::sleep(std::time::Duration::from_millis(20));
            while g.GetNextPacketSize()? > 0 {
                let (mut p, mut m, mut o) = (std::ptr::null_mut(), 0u32, 0u32);
                g.GetBuffer(&mut p, &mut m, &mut o, None, None)?;
                let muet = o & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0;
                for i in 0..m as usize {
                    let x = if muet { 0.0 } else { *(p as *const f32).add(i * canaux) as f64 };
                    pic = pic.max(x.abs());
                    satures += (x.abs() >= 0.99) as u32;
                    let (l, h, z) = (grave.passer(x), voix.passer(x), souffle.passer(x));
                    for (a, b) in s.iter_mut().zip([x, l, h, z]) {
                        *a += b * b;
                    }
                    n += 1;
                    if n == bloc {
                        blocs.push(s.map(|v| db((v / n as f64).sqrt())));
                        (n, s) = (0, [0.0; 4]);
                    }
                }
                g.ReleaseBuffer(m)?;
            }
        }
        k.Stop()?;
        // La voix seconde par seconde (au-dessus de 90 Hz), pour savoir quand on a parlé.
        let secondes: Vec<String> = blocs.chunks(20).map(|c| format!("{:.0}", c.iter().map(|b| b[2]).fold(-140.0, f64::max))).collect();
        println!("chaque seconde : {}", secondes.join(" "));
        let mut parle: Vec<f64> = blocs.iter().filter(|b| b[2] > -45.0 && b[2] > b[1] - 3.0).map(|b| b[2]).collect();
        parle.sort_by(f64::total_cmp);
        if !parle.is_empty() {
            println!("blocs où l'on parle : {} ({:.0} s) | niveau moyen {:.1} | fort {:.1} dBFS", parle.len(), parle.len() as f64 * 0.05, parle[parle.len() / 2], parle[parle.len() * 9 / 10]);
        }
        blocs.drain(..blocs.len().min(10));
        println!("{} blocs de 50 ms | crête {:.1} dBFS | échantillons saturés {satures}", blocs.len(), db(pic));
        for (i, nom) in ["tout", "sous 90 Hz", "au-dessus de 90 Hz", "au-dessus de 6 kHz"].iter().enumerate() {
            let mut x: Vec<f64> = blocs.iter().map(|b| b[i]).collect();
            x.sort_by(f64::total_cmp);
            let q = |p: f64| x[((x.len() - 1) as f64 * p) as usize];
            println!("{nom:<20} 5% {:.1} | 25% {:.1} | 50% {:.1} | 75% {:.1} | 90% {:.1} | 98% {:.1} dBFS", q(0.05), q(0.25), q(0.5), q(0.75), q(0.9), q(0.98));
        }
    }
    Ok(())
}
