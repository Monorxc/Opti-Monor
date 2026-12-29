//! Joue un fichier de ce PC, ou le son inventé de la démonstration. Un fil par titre, qui s'arrête avec lui.
//! Les fichiers sont lus par Media Foundation, déjà dans Windows : MP3, M4A, FLAC, WAV, WMA. Il n'est chargé qu'au premier fichier.
use crate::catalogue::{Genre, Mot};
use crate::son::{Reglage, Sortie, Suite, Voix};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Quoi {
    Fichier(PathBuf),
    /// Deux notes douces, pendant ce temps-là.
    Note(f32, u32),
}
#[derive(Clone, Debug, PartialEq)]
pub enum Dit {
    /// Il joue, à partir de là (en millisecondes).
    Joue(u32),
    /// Il s'est arrêté là : plus aucun appareil de son. « Joue » dira quand il repart.
    Attend(u32),
    /// Mis en pause, ou relancé, depuis l'application Spotify.
    Pause(u32),
    Reprend(u32),
    Fini,
    /// Ce titre ne peut pas être lu.
    Souci(String),
    /// Ce n'est pas le titre qui est en cause, mais la connexion : inutile d'essayer les suivants.
    #[cfg_attr(not(feature = "spotify"), allow(dead_code))]
    Coupe(String),
    /// Spotify ne donne pas la clé du son à un lecteur non officiel : les autres titres seraient refusés aussi.
    #[cfg_attr(not(feature = "spotify"), allow(dead_code))]
    Refus,
}
/// Ce que la fenêtre demande à un moteur de Spotify.
#[derive(Debug, PartialEq)]
pub enum Demande {
    /// Avec le jeton déjà rangé, s'il y en a un. Sinon, vrai : la personne a cliqué, son navigateur peut s'ouvrir.
    Connecter(bool),
    Annuler,
    Deconnecter,
    Liste(Mot, Genre),
    Chercher(String),
    Titres(Vec<String>),
    Jouer { numero: u64, uri: Mot, debut: u32, en_pause: bool, fondu: Duration },
    Preparer(Mot),
    Pause(bool),
    Aller(u32),
    /// Se taire : tout de suite, ou en fondu.
    Arreter(Duration),
    Qualite(u32),
}

trait Flux {
    fn freq(&self) -> u32;
    /// Le morceau suivant, en stéréo. Faux : c'est fini.
    fn suite(&mut self, v: &mut Vec<f32>) -> Result<bool>;
    fn aller(&mut self, ms: u32) -> Result<()>;
}
struct Note {
    hz: f32,
    rang: u64,
    fin: u64,
}
const FREQ: u32 = 48_000;
impl Flux for Note {
    fn freq(&self) -> u32 {
        FREQ
    }
    fn suite(&mut self, v: &mut Vec<f32>) -> Result<bool> {
        let n = (self.fin - self.rang.min(self.fin)).min(4800);
        for i in self.rang..self.rang + n {
            let s = i as f64 / FREQ as f64 * std::f64::consts::TAU * self.hz as f64;
            v.extend([(s.sin() * 0.08) as f32, ((s * 1.5).sin() * 0.08) as f32]);
        }
        self.rang += n;
        Ok(n > 0)
    }
    fn aller(&mut self, ms: u32) -> Result<()> {
        self.rang = ms as u64 * FREQ as u64 / 1000;
        Ok(())
    }
}

type FnDemarrer = unsafe extern "system" fn(u32, u32) -> HRESULT;
type FnType = unsafe extern "system" fn(*mut *mut core::ffi::c_void) -> HRESULT;
type FnLecteur = unsafe extern "system" fn(PCWSTR, *mut core::ffi::c_void, *mut *mut core::ffi::c_void) -> HRESULT;
/// Media Foundation manque sur les Windows « N » : le programme doit s'ouvrir quand même.
fn fonction(dll: PCWSTR, nom: PCSTR) -> Result<unsafe extern "system" fn() -> isize> {
    unsafe {
        let m = LoadLibraryExW(dll, None, LOAD_LIBRARY_SEARCH_SYSTEM32)?;
        GetProcAddress(m, nom).ok_or_else(Error::from_thread)
    }
}
struct Fichier {
    lecteur: IMFSourceReader,
    freq: u32,
    canaux: usize,
}
const PREMIER: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
impl Fichier {
    fn ouvrir(f: &std::path::Path) -> Result<Fichier> {
        unsafe {
            let demarrer: FnDemarrer = std::mem::transmute(fonction(w!("mfplat.dll"), s!("MFStartup"))?);
            let nouveau: FnType = std::mem::transmute(fonction(w!("mfplat.dll"), s!("MFCreateMediaType"))?);
            let lire: FnLecteur = std::mem::transmute(fonction(w!("mfreadwrite.dll"), s!("MFCreateSourceReaderFromURL"))?);
            demarrer(MF_VERSION, MFSTARTUP_NOSOCKET).ok()?;
            let mut p = std::ptr::null_mut();
            lire(PCWSTR(HSTRING::from(f.as_os_str()).as_ptr()), std::ptr::null_mut(), &mut p).ok()?;
            let lecteur = IMFSourceReader::from_raw(p);
            lecteur.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
            lecteur.SetStreamSelection(PREMIER, true)?;
            let mut p = std::ptr::null_mut();
            nouveau(&mut p).ok()?;
            let t = IMFMediaType::from_raw(p);
            t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
            t.SetGUID(&MF_MT_SUBTYPE, &MFAudioFormat_Float)?;
            lecteur.SetCurrentMediaType(PREMIER, None, &t)?;
            let t = lecteur.GetCurrentMediaType(PREMIER)?;
            Ok(Fichier { freq: t.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)?, canaux: t.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)?.max(1) as usize, lecteur })
        }
    }
}
/// Vers deux canaux. Le centre et l'arrière d'un son 5.1 vont des deux côtés, un peu moins fort.
fn en_stereo(o: &[f32], canaux: usize, v: &mut Vec<f32>) {
    match canaux {
        1 => v.extend(o.iter().flat_map(|x| [*x, *x])),
        2 => v.extend_from_slice(o),
        n => v.extend(o.chunks_exact(n).flat_map(|c| {
            let (mut g, mut d) = (c[0], c[1]);
            for (i, x) in c.iter().enumerate().skip(2) {
                match (n, i) {
                    (6 | 8, 3) => {} // les basses ont leur propre caisson
                    (_, 2) => (g, d) = (g + x * 0.7, d + x * 0.7),
                    _ if i % 2 == 0 => g += x * 0.7,
                    _ => d += x * 0.7,
                }
            }
            [(g * 0.55).clamp(-1.0, 1.0), (d * 0.55).clamp(-1.0, 1.0)]
        })),
    }
}
impl Flux for Fichier {
    fn freq(&self) -> u32 {
        self.freq
    }
    fn suite(&mut self, v: &mut Vec<f32>) -> Result<bool> {
        unsafe {
            let (mut etat, mut e) = (0u32, None);
            self.lecteur.ReadSample(PREMIER, 0, None, Some(&mut etat), None, Some(&mut e))?;
            if etat & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err(E_FAIL.into());
            }
            if let Some(e) = e {
                let t = e.ConvertToContiguousBuffer()?;
                let (mut p, mut n) = (std::ptr::null_mut(), 0);
                t.Lock(&mut p, None, Some(&mut n))?;
                en_stereo(std::slice::from_raw_parts(p as *const f32, n as usize / 4), self.canaux, v);
                t.Unlock()?;
            }
            Ok(etat & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 == 0)
        }
    }
    fn aller(&mut self, ms: u32) -> Result<()> {
        let p = windows::Win32::System::Com::StructuredStorage::PROPVARIANT::from(ms as i64 * 10_000);
        unsafe { self.lecteur.SetCurrentPosition(&GUID::zeroed(), &p) }
    }
}

/// Lance un titre. `dire` est appelé depuis le fil du son.
pub fn jouer(quoi: Quoi, debut: u32, en_pause: bool, monter: Duration, reglage: Arc<Reglage>, dire: impl Fn(Dit) + Send + 'static) -> Arc<Voix> {
    let voix = Voix::nouvelle(monter);
    voix.ordres().pause = en_pause;
    let v = voix.clone();
    let fil = std::thread::Builder::new().name("son".into()).stack_size(1 << 20).spawn(move || {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        if let Err(e) = tourner(quoi, debut, reglage, v, &dire) {
            // Les erreurs de Media Foundation parlent de flux d'octets : personne ne les comprend.
            let lecture = e.code().0 as u32 >> 16 == 0xC00D;
            dire(Dit::Souci(if lecture { crate::langue::t("Windows ne sait pas lire ce fichier, ou il est abîmé.").into() } else { e.message().trim().to_string() }));
        }
        unsafe { CoUninitialize() };
    });
    drop(fil);
    voix
}
fn tourner(quoi: Quoi, debut: u32, reglage: Arc<Reglage>, voix: Arc<Voix>, dire: &dyn Fn(Dit)) -> Result<()> {
    let mut flux: Box<dyn Flux> = match quoi {
        Quoi::Fichier(f) => Box::new(Fichier::ouvrir(&f)?),
        Quoi::Note(hz, duree) => Box::new(Note { hz, rang: 0, fin: duree as u64 * FREQ as u64 / 1000 }),
    };
    if debut > 0 {
        flux.aller(debut)?;
    }
    let freq = flux.freq().max(1) as u64;
    let mut sortie = Sortie::nouvelle(flux.freq(), reglage, voix.clone());
    let mut tampon: Vec<f32> = vec![];
    // Où en est la lecture du fichier. Ce qu'on entend est un peu derrière.
    let mut place = debut as u64 * freq / 1000;
    let entendu = |place: u64, s: &Sortie| (place.saturating_sub(s.pas_entendu()) * 1000 / freq) as u32;
    let mut annonce = Some(debut);
    let mut encore = true;
    loop {
        let (pause, arret, aller) = {
            let mut o = voix.ordres();
            (o.pause, o.arret, o.aller.take())
        };
        if arret {
            return Ok(());
        }
        if let Some(ms) = aller {
            sortie.jeter();
            flux.aller(ms)?;
            tampon.clear();
            place = ms as u64 * freq / 1000;
            (encore, annonce) = (true, Some(ms));
        }
        if pause {
            sortie.pause();
            // Une longue pause rend l'appareil : ce qui était en réserve est perdu, une demi-seconde au plus.
            if voix.attendre_la_reprise(Some(Duration::from_secs(20))) {
                sortie.fermer();
                voix.attendre_la_reprise(None);
            }
            continue;
        }
        if tampon.is_empty() && encore {
            encore = flux.suite(&mut tampon)?;
            place += tampon.len() as u64 / 2;
        }
        if tampon.is_empty() && !encore {
            match sortie.finir() {
                Suite::Continuer => {
                    dire(Dit::Fini);
                    return Ok(());
                }
                _ => continue,
            }
        }
        if let Some(ms) = annonce.take() {
            dire(Dit::Joue(ms));
        }
        match sortie.ecrire(&tampon) {
            // Interrompue, la sortie garde ce qui reste.
            Suite::Continuer | Suite::Ordre => tampon.clear(),
            Suite::Absente => {
                tampon.clear();
                dire(Dit::Attend(entendu(place, &sortie)));
            }
            Suite::Arret => return Ok(()),
        }
        // Le temps a passé sans son : l'heure affichée et les paroles se recalent.
        if sortie.vient_de_rouvrir() {
            dire(Dit::Joue(entendu(place, &sortie)));
        }
    }
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use std::sync::mpsc::channel;
    #[test]
    fn stereo() {
        let mut v = vec![];
        en_stereo(&[0.5, -0.5], 1, &mut v);
        assert_eq!(v, [0.5, 0.5, -0.5, -0.5]);
        v.clear();
        en_stereo(&[0.2, 0.4, 0.0, 1.0, 0.0, 0.0], 6, &mut v);
        assert!((v[0] - 0.11).abs() < 1e-3 && (v[1] - 0.22).abs() < 1e-3);
    }
    /// Un petit fichier WAV, fabriqué ici : un la pendant 0,4 seconde.
    pub fn wav(f: &std::path::Path, ms: u32) {
        let n = 44_100 * ms / 1000;
        let mut o = Vec::from(*b"RIFF");
        o.extend((36 + n * 4).to_le_bytes());
        o.extend(b"WAVEfmt ");
        o.extend(16u32.to_le_bytes());
        o.extend([1, 0, 2, 0]);
        o.extend(44_100u32.to_le_bytes());
        o.extend((44_100u32 * 4).to_le_bytes());
        o.extend([4, 0, 16, 0]);
        o.extend(b"data");
        o.extend((n * 4).to_le_bytes());
        for i in 0..n {
            let s = ((i as f32 * 440.0 * std::f32::consts::TAU / 44_100.0).sin() * 8000.0) as i16;
            o.extend(s.to_le_bytes());
            o.extend(s.to_le_bytes());
        }
        std::fs::write(f, o).unwrap();
    }
    #[test]
    fn lire_un_fichier() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let f = std::env::temp_dir().join(format!("opti-musique-{}.wav", std::process::id()));
        wav(&f, 400);
        let mut x = Fichier::ouvrir(&f).unwrap();
        let mut v = vec![];
        while x.suite(&mut v).unwrap() {}
        assert_eq!((x.freq(), x.canaux, v.len()), (44_100, 2, 44_100 * 4 / 10 * 2));
        assert!(v.iter().any(|x| *x > 0.2) && v.iter().all(|x| x.abs() < 0.3));
        x.aller(300).unwrap();
        v.clear();
        while x.suite(&mut v).unwrap() {}
        assert!((v.len() as i32 - 44_100 / 10 * 2).abs() < 2000, "{}", v.len());
        drop(x);
        std::fs::remove_file(&f).unwrap();
        assert!(Fichier::ouvrir(std::path::Path::new("C:\\rien\\du tout.mp3")).is_err());
    }
    /// En silence, sur la vraie sortie de ce PC. Sans carte son (GitHub), il n'y a rien à essayer.
    #[test]
    fn jouer_en_silence() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        let r = Arc::new(Reglage::default());
        r.muet.store(true, std::sync::atomic::Ordering::Relaxed);
        if std::env::var_os("CI").is_some() {
            return;
        }
        let (vers, de) = channel();
        let t = std::time::Instant::now();
        let v = jouer(Quoi::Note(220.0, 60_000), 0, false, Duration::ZERO, r, move |d| drop(vers.send(d)));
        let attendre = || de.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(attendre(), Dit::Joue(0));
        v.dire(|o| o.aller = Some(59_500));
        assert_eq!(attendre(), Dit::Joue(59_500));
        assert_eq!(attendre(), Dit::Fini);
        assert!((300..2500).contains(&t.elapsed().as_millis()), "{:?}", t.elapsed());
    }
    /// L'appareil de son s'en va une seconde : l'heure s'arrête avec lui, puis repart de là.
    #[test]
    fn appareil_parti_puis_revenu() {
        unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); }
        if std::env::var_os("CI").is_some() {
            return;
        }
        let r = Arc::new(Reglage::default());
        r.muet.store(true, std::sync::atomic::Ordering::Relaxed);
        let (vers, de) = channel();
        let v = jouer(Quoi::Note(220.0, 60_000), 10_000, false, Duration::ZERO, r.clone(), move |d| drop(vers.send(d)));
        let attendre = || de.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(attendre(), Dit::Joue(10_000));
        std::thread::sleep(Duration::from_millis(700));
        r.debranche.store(true, std::sync::atomic::Ordering::Relaxed);
        let Dit::Attend(a) = attendre() else { panic!("l'arrêt n'est pas dit") };
        assert!((10_300..12_500).contains(&a), "{a}");
        std::thread::sleep(Duration::from_millis(1500));
        assert!(de.try_recv().is_err(), "dit une seule fois");
        r.debranche.store(false, std::sync::atomic::Ordering::Relaxed);
        let Dit::Joue(b) = attendre() else { panic!("la reprise n'est pas dite") };
        assert!(b >= a && b - a < 700, "{a} puis {b} : le temps sans son ne compte pas");
        v.dire(|o| o.arret = true);
    }
}
