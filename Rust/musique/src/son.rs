//! Le son, par WASAPI : la sortie de Windows, sans rien ajouter. Une grande réserve d'une demi-seconde : le programme se réveille quatre fois par seconde, pas cent.
//! Deux voix peuvent jouer ensemble, le temps d'un fondu : Windows les mélange.
use crate::egaliseur::Egaliseur;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Media::KernelStreaming::WAVE_FORMAT_EXTENSIBLE;
use windows::Win32::Media::Multimedia::KSDATAFORMAT_SUBTYPE_IEEE_FLOAT;
use windows::Win32::System::Com::*;

const RESERVE_MS: u32 = 500;

/// Ce que toutes les voix ont en commun.
#[derive(Default)]
pub struct Reglage {
    volume: AtomicU32,
    /// Les essais : tout se passe comme en vrai, en silence.
    pub muet: AtomicBool,
    /// Les essais : comme si aucun appareil de son n'était branché.
    #[cfg(test)]
    pub debranche: AtomicBool,
    bandes: Mutex<Option<[f32; 10]>>,
    version: AtomicU32,
}
impl Reglage {
    /// `v` : de 0 à 1, comme la réglette. L'oreille entend mieux les petits sons : la courbe en tient compte.
    pub fn volume(&self, v: f32) {
        self.volume.store((v.clamp(0.0, 1.0).powi(2)).to_bits(), Relaxed);
    }
    pub fn egaliseur(&self, b: Option<[f32; 10]>) {
        *self.bandes.lock().unwrap_or_else(|e| e.into_inner()) = b;
        self.version.fetch_add(1, Relaxed);
    }
}

#[derive(Clone, Copy)]
struct Rampe {
    de: f32,
    vers: f32,
    debut: Instant,
    duree: Duration,
}
impl Rampe {
    fn maintenant(&self) -> f32 {
        let x = if self.duree.is_zero() { 1.0 } else { (self.debut.elapsed().as_secs_f32() / self.duree.as_secs_f32()).min(1.0) };
        self.de + (self.vers - self.de) * x
    }
    fn finie(&self) -> bool {
        self.debut.elapsed() >= self.duree
    }
}
pub struct Ordres {
    pub pause: bool,
    pub arret: bool,
    /// Le son déjà en réserve ne vaut plus rien : on a changé d'endroit.
    pub vider: bool,
    pub aller: Option<u32>,
    /// Tout ce qui arrive encore vient d'un endroit qu'on a quitté.
    pub sourd: bool,
    rampe: Rampe,
    /// S'arrêter une fois la rampe finie.
    partir: bool,
    /// Un ordre est arrivé depuis la dernière attente : donné juste avant de s'endormir, il compte aussi.
    sonne: bool,
}
impl Ordres {
    fn en_pause(&self) -> bool {
        self.pause && !self.arret && self.aller.is_none()
    }
}
/// Les ordres donnés à une voix, depuis la fenêtre.
pub struct Voix {
    ordres: Mutex<Ordres>,
    cloche: Condvar,
}
impl Voix {
    pub fn nouvelle(monter: Duration) -> Arc<Voix> {
        let rampe = Rampe { de: if monter.is_zero() { 1.0 } else { 0.0 }, vers: 1.0, debut: Instant::now(), duree: monter };
        Arc::new(Voix { ordres: Mutex::new(Ordres { pause: false, arret: false, vider: false, aller: None, sourd: false, rampe, partir: false, sonne: false }), cloche: Condvar::new() })
    }
    pub fn ordres(&self) -> MutexGuard<'_, Ordres> {
        self.ordres.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn dire(&self, f: impl FnOnce(&mut Ordres)) {
        {
            let mut o = self.ordres();
            f(&mut o);
            o.sonne = true;
        }
        self.cloche.notify_all();
    }
    /// Baisse jusqu'au silence, puis s'arrête.
    pub fn partir(&self, d: Duration) {
        self.dire(|o| {
            o.rampe = Rampe { de: o.rampe.maintenant(), vers: 0.0, debut: Instant::now(), duree: d };
            o.partir = true;
        });
    }
    /// Pour que le volume change tout de suite.
    pub fn reveiller(&self) {
        self.dire(|_| {});
    }
    /// Jusqu'au prochain ordre, ou pendant `d`.
    pub fn attendre(&self, d: Duration) {
        if let Ok((mut o, _)) = self.cloche.wait_timeout_while(self.ordres(), d, |o| !o.sonne) {
            o.sonne = false;
        }
    }
    /// Tant que dure la pause, ou pendant `d`. Rend vrai si elle dure encore.
    pub fn attendre_la_reprise(&self, d: Option<Duration>) -> bool {
        match d {
            Some(d) => drop(self.cloche.wait_timeout_while(self.ordres(), d, |o| o.en_pause())),
            None => drop(self.cloche.wait_while(self.ordres(), |o| o.en_pause())),
        }
        self.ordres().en_pause()
    }
}

struct Ouverte {
    client: IAudioClient,
    rendu: IAudioRenderClient,
    volume: IAudioStreamVolume,
    canaux: u32,
    trames: u32,
    demarre: bool,
    appareil: String,
    vu: Instant,
    pose: f32,
}
/// Une sortie de son en stéréo. Elle se rouvre toute seule si on branche un casque ou si l'appareil change.
pub struct Sortie {
    reglage: Arc<Reglage>,
    pub voix: Arc<Voix>,
    freq: u32,
    ouverte: Option<Ouverte>,
    egaliseur: Option<Egaliseur>,
    version: u32,
    /// Déjà passé par l'égaliseur, pas encore donné à Windows : une pause le garde, un changement d'endroit le jette.
    reste: Vec<f32>,
    /// Aucun appareil ne répond : on l'a déjà dit.
    absente: bool,
    /// L'appareil a été ouvert au moins une fois.
    deja: bool,
    /// Il vient d'être rouvert : ce qui était en réserve est perdu, et du temps a passé.
    rouverte: bool,
}
// Les objets de son de Windows servent depuis n'importe quel fil (COINIT_MULTITHREADED) ; celui-ci n'est tenu que par un seul à la fois.
unsafe impl Send for Sortie {}

fn appareils() -> Result<IMMDeviceEnumerator> {
    unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
}
fn identite(a: &IMMDevice) -> String {
    unsafe {
        a.GetId().map(|p| {
            let s = p.to_string().unwrap_or_default();
            CoTaskMemFree(Some(p.0 as _));
            s
        }).unwrap_or_default()
    }
}
fn ouvrir(freq: u32) -> Result<Ouverte> {
    unsafe {
        let a = appareils()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = a.Activate(CLSCTX_ALL, None)?;
        let f = WAVEFORMATEXTENSIBLE {
            Format: WAVEFORMATEX { wFormatTag: WAVE_FORMAT_EXTENSIBLE as u16, nChannels: 2, nSamplesPerSec: freq, nAvgBytesPerSec: freq * 8, nBlockAlign: 8, wBitsPerSample: 32, cbSize: 22 },
            Samples: WAVEFORMATEXTENSIBLE_0 { wValidBitsPerSample: 32 },
            dwChannelMask: 3,
            SubFormat: KSDATAFORMAT_SUBTYPE_IEEE_FLOAT,
        };
        client.Initialize(AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY, RESERVE_MS as i64 * 10_000, 0, &f as *const _ as *const WAVEFORMATEX, None)?;
        let volume: IAudioStreamVolume = client.GetService()?;
        Ok(Ouverte { rendu: client.GetService()?, canaux: volume.GetChannelCount()?, volume, trames: client.GetBufferSize()?, client, demarre: false, appareil: identite(&a), vu: Instant::now(), pose: -1.0 })
    }
}
impl Ouverte {
    fn regler(&mut self, v: f32) -> Result<()> {
        if (v - self.pose).abs() > 0.0005 {
            unsafe { self.volume.SetAllVolumes(&vec![v; self.canaux as usize])? };
            self.pose = v;
        }
        Ok(())
    }
    fn demarrer(&mut self) -> Result<()> {
        if !self.demarre {
            unsafe { self.client.Start()? };
            self.demarre = true;
        }
        Ok(())
    }
    /// L'appareil choisi dans Windows n'est plus le même.
    fn change(&mut self) -> bool {
        if self.vu.elapsed() < Duration::from_secs(2) {
            return false;
        }
        self.vu = Instant::now();
        let ici = unsafe { appareils().and_then(|e| e.GetDefaultAudioEndpoint(eRender, eMultimedia)) }.map(|a| identite(&a)).unwrap_or_default();
        !ici.is_empty() && ici != self.appareil
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Suite {
    Continuer,
    /// Un ordre attend : pause, autre endroit.
    Ordre,
    /// Plus aucun appareil de son. Dit une fois ; rappeler `ecrire` attend qu'il en revienne un.
    Absente,
    Arret,
}
impl Sortie {
    pub fn nouvelle(freq: u32, reglage: Arc<Reglage>, voix: Arc<Voix>) -> Sortie {
        Sortie { version: reglage.version.load(Relaxed).wrapping_sub(1), reglage, voix, freq, ouverte: None, egaliseur: None, reste: vec![], absente: false, deja: false, rouverte: false }
    }
    fn force(&self) -> f32 {
        if self.reglage.muet.load(Relaxed) { 0.0 } else { f32::from_bits(self.reglage.volume.load(Relaxed)) * self.voix.ordres().rampe.maintenant() }
    }
    /// Écrit tout, en attendant la place qu'il faut. `v` : gauche, droite, gauche... Interrompue par un ordre, elle garde ce qui reste pour la fois suivante.
    pub fn ecrire(&mut self, v: &[f32]) -> Suite {
        let n = self.reglage.version.load(Relaxed);
        if n != self.version {
            let b = *self.reglage.bandes.lock().unwrap_or_else(|e| e.into_inner());
            (self.version, self.egaliseur) = (n, b.and_then(|b| Egaliseur::nouveau(self.freq, &b)));
        }
        let mut tampon = std::mem::take(&mut self.reste);
        let avant = tampon.len();
        tampon.extend_from_slice(v);
        if let Some(e) = &mut self.egaliseur {
            e.passer(&mut tampon[avant..]);
        }
        let mut fait = 0;
        let r = loop {
            {
                let mut o = self.voix.ordres();
                if o.partir && o.rampe.finie() {
                    o.arret = true;
                }
                if o.arret {
                    break Suite::Arret;
                }
                if std::mem::take(&mut o.vider) {
                    drop(o);
                    self.jeter();
                    // Ce qui restait venait d'avant ; ce qu'on vient de recevoir se joue.
                    fait = fait.max(avant);
                } else if o.pause || o.aller.is_some() {
                    break Suite::Ordre;
                }
            }
            if fait >= tampon.len() {
                break Suite::Continuer;
            }
            match self.un_morceau(&tampon[fait..]) {
                Ok(0) => {
                    self.absente = false;
                    // Pendant un fondu, le volume avance par petits pas.
                    let ms = if self.voix.ordres().rampe.finie() { RESERVE_MS / 2 } else { 30 };
                    self.voix.attendre(Duration::from_millis(ms as u64));
                }
                Ok(n) => {
                    self.absente = false;
                    fait += n;
                }
                Err(_) => {
                    // Plus d'appareil, ou un autre à la place : on rouvre. S'il n'y en a aucun, on attend qu'il revienne.
                    self.ouverte = None;
                    if !std::mem::replace(&mut self.absente, true) {
                        break Suite::Absente;
                    }
                    self.voix.attendre(Duration::from_millis(400));
                }
            }
        };
        tampon.drain(..fait);
        self.reste = tampon;
        r
    }
    fn un_morceau(&mut self, v: &[f32]) -> Result<usize> {
        let force = self.force();
        if self.ouverte.as_mut().is_some_and(|o| o.change()) {
            self.ouverte = None;
        }
        #[cfg(test)]
        if self.reglage.debranche.load(Relaxed) {
            return Err(windows::Win32::Foundation::E_FAIL.into());
        }
        if self.ouverte.is_none() {
            self.ouverte = Some(ouvrir(self.freq)?);
            self.rouverte = std::mem::replace(&mut self.deja, true);
        }
        let o = self.ouverte.as_mut().unwrap();
        o.regler(force)?;
        unsafe {
            let libre = o.trames - o.client.GetCurrentPadding()?;
            let n = libre.min((v.len() / 2) as u32);
            // Des miettes : autant attendre d'avoir de la place.
            if n == 0 || (o.demarre && libre < o.trames / 8 && n < (v.len() / 2) as u32) {
                o.demarrer()?;
                return Ok(0);
            }
            let p = o.rendu.GetBuffer(n)? as *mut f32;
            std::ptr::copy_nonoverlapping(v.as_ptr(), p, n as usize * 2);
            o.rendu.ReleaseBuffer(n, 0)?;
            if o.trames - libre + n > o.trames / 5 {
                o.demarrer()?;
            }
            Ok(n as usize * 2)
        }
    }
    /// Arrête le son, en gardant ce qui est en réserve pour la reprise.
    pub fn pause(&mut self) {
        if let Some(o) = self.ouverte.as_mut().filter(|o| o.demarre) {
            let _ = unsafe { o.client.Stop() };
            o.demarre = false;
        }
    }
    pub fn reprendre(&mut self) {
        let force = self.force();
        if let Some(o) = &mut self.ouverte {
            if o.regler(force).and_then(|_| o.demarrer()).is_err() {
                self.ouverte = None;
            }
        }
    }
    pub fn jeter(&mut self) {
        self.pause();
        self.reste.clear();
        if let Some(o) = &self.ouverte {
            let _ = unsafe { o.client.Reset() };
        }
    }
    /// Rend l'appareil à Windows. Rien ne reste ouvert pendant une longue pause.
    pub fn fermer(&mut self) {
        self.ouverte = None;
    }
    /// Ce que la réserve contient encore, en millisecondes : le retard de ce qu'on entend sur ce qu'on écrit.
    pub fn retard(&self) -> u32 {
        self.ouverte.as_ref().and_then(|o| unsafe { o.client.GetCurrentPadding() }.ok()).unwrap_or(0) * 1000 / self.freq
    }
    /// Tout ce qui n'est pas encore entendu, en nombre d'échantillons par oreille.
    pub fn pas_entendu(&self) -> u64 {
        self.ouverte.as_ref().and_then(|o| unsafe { o.client.GetCurrentPadding() }.ok()).unwrap_or(0) as u64 + self.reste.len() as u64 / 2
    }
    /// Vrai une seule fois après une réouverture : l'heure affichée n'est plus la bonne.
    pub fn vient_de_rouvrir(&mut self) -> bool {
        std::mem::take(&mut self.rouverte)
    }
    /// Attend que la réserve soit jouée.
    pub fn finir(&mut self) -> Suite {
        if !self.reste.is_empty() {
            match self.ecrire(&[]) {
                Suite::Continuer => {}
                autre => return autre,
            }
        }
        let fin = Instant::now() + Duration::from_millis(RESERVE_MS as u64 * 2);
        loop {
            let force = self.force();
            let Some(o) = &mut self.ouverte else { return Suite::Continuer };
            let _ = o.regler(force).and_then(|_| o.demarrer());
            let reste = unsafe { o.client.GetCurrentPadding() }.unwrap_or(0);
            if reste == 0 || Instant::now() > fin {
                return Suite::Continuer;
            }
            {
                let r = self.voix.ordres();
                if r.arret {
                    return Suite::Arret;
                }
                if r.pause || r.aller.is_some() || r.vider {
                    return Suite::Ordre;
                }
            }
            self.voix.attendre(Duration::from_millis((reste as u64 * 1000 / self.freq as u64).clamp(5, 250)));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn rampes_et_ordres() {
        let r = Rampe { de: 0.0, vers: 1.0, debut: Instant::now() - Duration::from_millis(500), duree: Duration::from_secs(1) };
        assert!((r.maintenant() - 0.5).abs() < 0.05 && !r.finie());
        let v = Voix::nouvelle(Duration::ZERO);
        assert_eq!(v.ordres().rampe.maintenant(), 1.0);
        v.partir(Duration::ZERO);
        assert!(v.ordres().partir && v.ordres().rampe.maintenant() == 0.0);
        v.dire(|o| o.pause = true);
        let w = v.clone();
        let t = std::thread::spawn(move || w.attendre_la_reprise(None));
        std::thread::sleep(Duration::from_millis(30));
        v.reveiller();
        std::thread::sleep(Duration::from_millis(30));
        assert!(!t.is_finished(), "changer le volume ne finit pas la pause");
        v.dire(|o| o.pause = false);
        assert!(!t.join().unwrap());
    }
    /// Un ordre donné entre « rien à faire » et l'attente ne se perd pas.
    #[test]
    fn ordre_juste_avant_l_attente() {
        let v = Voix::nouvelle(Duration::ZERO);
        v.dire(|o| o.pause = true);
        assert!(v.ordres().pause);
        v.dire(|o| o.pause = false);
        let t = Instant::now();
        assert!(!v.attendre_la_reprise(Some(Duration::from_secs(20))));
        v.attendre(Duration::from_secs(20));
        assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());
        v.dire(|o| o.pause = true);
        assert!(v.attendre_la_reprise(Some(Duration::from_millis(30))), "elle dure encore");
        v.attendre(Duration::ZERO);
        let t = Instant::now();
        v.attendre(Duration::from_millis(60));
        assert!(t.elapsed() >= Duration::from_millis(50), "sans ordre, on attend");
    }
}
