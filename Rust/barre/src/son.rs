//! Le panneau du son : le volume, par où il sort, et celui de chaque programme. Rien n'est lu tant que le panneau est fermé.
#[cfg(not(feature = "scenario"))]
use std::sync::mpsc::{channel, sync_channel, Receiver, RecvTimeoutError, Sender, SyncSender};
use std::sync::{Arc, Mutex};

/// La clé des sons de Windows, qui ne sont à aucun programme.
pub const SYSTEME: &str = "";

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sortie {
    pub id: String,
    pub nom: String,
    /// Celle que Windows prend.
    pub choisie: bool,
}
/// Un programme qui a du son, tous ses onglets ou ses fenêtres ensemble.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voix {
    /// Son chemin, en minuscules.
    pub cle: String,
    pub chemin: String,
    pub volume: f32,
    pub muette: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Son {
    /// De 0 à 1, et s'il est coupé. Rien sans sortie audio.
    pub volume: Option<(f32, bool)>,
    /// Le micro, pareil.
    pub micro: Option<(f32, bool)>,
    pub sorties: Vec<Sortie>,
    pub voix: Vec<Voix>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Demande {
    Volume(f32),
    Couper,
    Micro(f32),
    CouperMicro,
    Sortie(String),
    Voix(String, f32),
    CouperVoix(String),
}
impl Son {
    /// Ce que donnera cette demande : montré tout de suite, avant que Windows l'ait fait.
    pub fn prevoir(&mut self, d: &Demande) {
        match d {
            // Monter le volume rend le son, comme la réglette de Windows.
            Demande::Volume(v) => {
                if let Some(s) = &mut self.volume {
                    *s = (*v, s.1 && *v == 0.0);
                }
            }
            Demande::Couper => {
                if let Some(s) = &mut self.volume {
                    s.1 = !s.1;
                }
            }
            Demande::Micro(v) => {
                if let Some(s) = &mut self.micro {
                    *s = (*v, s.1 && *v == 0.0);
                }
            }
            Demande::CouperMicro => {
                if let Some(s) = &mut self.micro {
                    s.1 = !s.1;
                }
            }
            Demande::Sortie(id) => self.sorties.iter_mut().for_each(|s| s.choisie = s.id == *id),
            Demande::Voix(c, v) => {
                if let Some(x) = self.voix.iter_mut().find(|x| x.cle == *c) {
                    (x.volume, x.muette) = (*v, x.muette && *v == 0.0);
                }
            }
            Demande::CouperVoix(c) => {
                if let Some(x) = self.voix.iter_mut().find(|x| x.cle == *c) {
                    x.muette = !x.muette;
                }
            }
        }
    }
}
/// Les programmes gardent leur place tant que le panneau est ouvert : une réglette ne part pas sous la souris.
#[cfg_attr(feature = "scenario", allow(dead_code))]
fn garder_l_ordre(avant: &[Voix], mut neuves: Vec<Voix>) -> Vec<Voix> {
    let rang = |c: &str| avant.iter().position(|v| v.cle == c).unwrap_or(usize::MAX);
    // Les sons de Windows en dernier, les nouveaux juste avant eux.
    neuves.sort_by_key(|v| (v.cle == SYSTEME, rang(&v.cle)));
    neuves
}

/// Ouvert avec le panneau, fermé avec lui.
pub struct Table {
    pub la: Arc<Mutex<Son>>,
    #[cfg(not(feature = "scenario"))]
    vers: Sender<Demande>,
}
impl Table {
    pub fn lire(&self) -> Son {
        self.la.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// Pendant un essai, tout est inventé : le son de la personne n'est ni lu ni changé.
#[cfg(feature = "scenario")]
impl Table {
    pub fn ouvrir(_: isize, _: u32) -> Table {
        Table { la: Arc::new(Mutex::new(crate::scenario::faux_son())) }
    }
    pub fn demander(&self, d: Demande) {
        crate::scenario::noter_ouverture(&format!("son {d:?}"));
        self.la.lock().unwrap_or_else(|e| e.into_inner()).prevoir(&d);
    }
}

#[cfg(not(feature = "scenario"))]
impl Table {
    pub fn ouvrir(prevenir: isize, message: u32) -> Table {
        let la: Arc<Mutex<Son>> = Default::default();
        let (vers, recues) = channel();
        let (pret, attendre) = sync_channel(1);
        let l = la.clone();
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || vrai::travailler(&l, &recues, &pret, prevenir, message));
        // Le panneau s'ouvre déjà rempli. Un pilote qui traîne ne le retient pas : la suite arrive alors toute seule.
        let _ = attendre.recv_timeout(std::time::Duration::from_millis(120));
        Table { la, vers }
    }
    pub fn demander(&self, d: Demande) {
        self.la.lock().unwrap_or_else(|e| e.into_inner()).prevoir(&d);
        let _ = self.vers.send(d);
    }
}

#[cfg(not(feature = "scenario"))]
mod vrai {
    use super::*;
    use std::ffi::c_void;
    use std::time::Duration;
    use windows::core::*;
    use windows::Win32::Foundation::*;
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::*;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

    /// Le reste de Windows (une touche du clavier, le mélangeur, un programme qui s'ouvre) est relu à ce rythme, panneau ouvert.
    const RYTHME: Duration = Duration::from_millis(700);

    pub fn travailler(la: &Mutex<Son>, recues: &Receiver<Demande>, pret: &SyncSender<()>, prevenir: isize, message: u32) {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let Ok(usine) = (unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) }) else { return };
        let mut premier = true;
        loop {
            let avant = la.lock().unwrap_or_else(|e| e.into_inner()).voix.clone();
            let (neuf, voies) = lire(&usine, &avant);
            // Une demande arrivée pendant la lecture : ce qu'elle a déjà montré est plus juste que ce qui vient d'être lu.
            let mut d = recues.try_recv();
            if matches!(d, Err(std::sync::mpsc::TryRecvError::Empty)) {
                let mut g = la.lock().unwrap_or_else(|e| e.into_inner());
                let change = *g != neuf;
                *g = neuf;
                drop(g);
                if std::mem::take(&mut premier) {
                    let _ = pret.send(());
                } else if change && unsafe { PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)) }.is_err() {
                    return;
                }
                d = match recues.recv_timeout(RYTHME) {
                    Ok(d) => Ok(d),
                    Err(RecvTimeoutError::Timeout) => continue,
                    Err(RecvTimeoutError::Disconnected) => return,
                };
            }
            let Ok(d) = d else { return };
            // Une réglette qu'on glisse en envoie beaucoup : seule la dernière de chaque sorte compte.
            let mut suite = vec![d];
            while let Ok(d) = recues.try_recv() {
                let pareille = match (suite.last(), &d) {
                    (Some(Demande::Volume(_)), Demande::Volume(_)) | (Some(Demande::Micro(_)), Demande::Micro(_)) => true,
                    (Some(Demande::Voix(a, _)), Demande::Voix(b, _)) => a == b,
                    _ => false,
                };
                if pareille {
                    suite.pop();
                }
                suite.push(d);
            }
            for d in &suite {
                if let Err(e) = faire(&usine, &voies, d) {
                    crate::noter(&format!("son : {e}"));
                }
            }
        }
    }
    /// Le volume de la sortie choisie, ou du micro choisi. Régler un micro ne l'écoute pas.
    fn general(usine: &IMMDeviceEnumerator, sens: EDataFlow) -> Result<IAudioEndpointVolume> {
        unsafe { usine.GetDefaultAudioEndpoint(sens, eConsole)?.Activate(CLSCTX_ALL, None) }
    }
    fn niveau(usine: &IMMDeviceEnumerator, sens: EDataFlow) -> Option<(f32, bool)> {
        let g = general(usine, sens).ok()?;
        unsafe { g.GetMasterVolumeLevelScalar().ok().map(|v| ((v * 100.0).round() / 100.0, g.GetMute().is_ok_and(|m| m.as_bool()))) }
    }
    type Voies = Vec<(String, ISimpleAudioVolume)>;

    pub fn lire(usine: &IMMDeviceEnumerator, avant: &[Voix]) -> (Son, Voies) {
        let (mut son, mut voies) = (Son::default(), vec![]);
        unsafe {
            (son.volume, son.micro) = (niveau(usine, eRender), niveau(usine, eCapture));
            let choisie = usine.GetDefaultAudioEndpoint(eRender, eConsole).and_then(|d| id(&d)).unwrap_or_default();
            let Ok(toutes) = usine.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE) else { return (son, voies) };
            let mut voix: Vec<Voix> = vec![];
            for n in 0..toutes.GetCount().unwrap_or(0) {
                let Ok(d) = toutes.Item(n) else { continue };
                let Ok(i) = id(&d) else { continue };
                son.sorties.push(Sortie { nom: nom(&d).unwrap_or_default(), choisie: i == choisie, id: i });
                let _ = ecouter(&d, &mut voix, &mut voies);
            }
            son.voix = garder_l_ordre(avant, voix);
        }
        (son, voies)
    }
    unsafe fn id(d: &IMMDevice) -> Result<String> {
        let p = d.GetId()?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        Ok(s)
    }
    /// Le nom d'une sortie, tel que Windows l'écrit partout.
    const NOM: PROPERTYKEY = PROPERTYKEY { fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0), pid: 14 };
    unsafe fn nom(d: &IMMDevice) -> Result<String> {
        Ok(d.OpenPropertyStore(STGM_READ)?.GetValue(&NOM)?.to_string())
    }
    /// Les programmes qui jouent par cette sortie.
    unsafe fn ecouter(d: &IMMDevice, voix: &mut Vec<Voix>, voies: &mut Voies) -> Result<()> {
        let l = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
        for n in 0..l.GetCount()? {
            let Ok(s) = l.GetSession(n).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
            if s.GetState().is_ok_and(|e| e == AudioSessionStateExpired) {
                continue;
            }
            let chemin = if s.IsSystemSoundsSession() == S_OK {
                String::new()
            } else {
                match s.GetProcessId().ok().and_then(crate::fenetres::chemin) {
                    Some(c) => c,
                    None => continue,
                }
            };
            let Ok(v) = s.cast::<ISimpleAudioVolume>() else { continue };
            let (cle, volume, muette) = (chemin.to_lowercase(), (v.GetMasterVolume().unwrap_or(1.0) * 100.0).round() / 100.0, v.GetMute().is_ok_and(|m| m.as_bool()));
            match voix.iter_mut().find(|x| x.cle == cle) {
                // Plusieurs à la fois : la plus forte se montre, et tout n'est muet que si tous le sont.
                Some(x) => (x.volume, x.muette) = (x.volume.max(volume), x.muette && muette),
                None => voix.push(Voix { cle: cle.clone(), chemin, volume, muette }),
            }
            voies.push((cle, v));
        }
        Ok(())
    }
    fn faire(usine: &IMMDeviceEnumerator, voies: &Voies, d: &Demande) -> Result<()> {
        let rien = std::ptr::null();
        unsafe {
            match d {
                Demande::Volume(v) | Demande::Micro(v) => {
                    let g = general(usine, if matches!(d, Demande::Micro(_)) { eCapture } else { eRender })?;
                    g.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), rien)?;
                    if *v > 0.0 && g.GetMute()?.as_bool() {
                        g.SetMute(false, rien)?;
                    }
                }
                Demande::Couper | Demande::CouperMicro => {
                    let g = general(usine, if matches!(d, Demande::CouperMicro) { eCapture } else { eRender })?;
                    g.SetMute(!g.GetMute()?.as_bool(), rien)?;
                }
                Demande::Sortie(i) => choisir(usine, i)?,
                Demande::Voix(c, v) => {
                    for (_, x) in voies.iter().filter(|x| x.0 == *c) {
                        x.SetMasterVolume(v.clamp(0.0, 1.0), rien)?;
                        if *v > 0.0 {
                            x.SetMute(false, rien)?;
                        }
                    }
                }
                Demande::CouperVoix(c) => {
                    let siennes = || voies.iter().filter(|x| x.0 == *c);
                    let toutes = siennes().all(|x| x.1.GetMute().is_ok_and(|m| m.as_bool()));
                    for (_, x) in siennes() {
                        x.SetMute(!toutes, rien)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// Windows ne documente pas comment changer de sortie : tous les mélangeurs passent par cet objet-là. S'il disparaît un jour,
    /// le panneau ouvre la page Son des Paramètres à la place.
    const REGLEUR: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    const IREGLEUR: GUID = GUID::from_u128(0xf8679f50_850a_41cf_9c72_430f290290c8);
    /// Sa treizième fonction, après les trois de tout objet de Windows et dix autres.
    const METTRE_PAR_DEFAUT: usize = 13;
    pub struct Regleur(IUnknown);
    impl Regleur {
        pub fn trouver() -> Result<Regleur> {
            unsafe {
                let u: IUnknown = CoCreateInstance(&REGLEUR, None, CLSCTX_ALL)?;
                let mut p: *mut c_void = std::ptr::null_mut();
                u.query(&IREGLEUR, &mut p).ok()?;
                Ok(Regleur(IUnknown::from_raw(p)))
            }
        }
        fn prendre(&self, id: &HSTRING, role: ERole) -> Result<()> {
            unsafe {
                let p = self.0.as_raw();
                let table = *(p as *const *const *const c_void);
                let f: unsafe extern "system" fn(*mut c_void, PCWSTR, ERole) -> HRESULT = std::mem::transmute(*table.add(METTRE_PAR_DEFAUT));
                f(p, PCWSTR(id.as_ptr()), role).ok()
            }
        }
    }
    fn choisir(usine: &IMMDeviceEnumerator, i: &str) -> Result<()> {
        let de = |role| unsafe { usine.GetDefaultAudioEndpoint(eRender, role).and_then(|d| id(&d)) }.unwrap_or_default();
        // Un casque choisi exprès pour les appels le reste ; sinon, les appels suivent.
        let appels = de(eCommunications) == de(eConsole);
        let r = Regleur::trouver().and_then(|r| {
            let i = HSTRING::from(i);
            r.prendre(&i, eConsole)?;
            r.prendre(&i, eMultimedia)?;
            if appels { r.prendre(&i, eCommunications) } else { Ok(()) }
        });
        if r.is_err() {
            // Sans l'Explorateur, les demander directement figerait la barre près d'une minute.
            if crate::interface::tenue() {
                crate::interface::faire_revenir_pour("ms-settings:sound");
            } else {
                crate::fenetres::lancer("ms-settings:sound");
            }
        }
        r
    }

    #[cfg(test)]
    mod essais {
        use super::*;
        /// Lecture seule du vrai son : rien n'est changé.
        #[test]
        fn vrai_son() {
            let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
            let Ok(u) = (unsafe { CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL) }) else { return };
            let (s, voies) = lire(&u, &[]);
            println!("volume {} ; {} sorties, noms lus : {} ; {} programmes, {} voies", s.volume.is_some(), s.sorties.len(), s.sorties.iter().all(|s| !s.nom.is_empty()), s.voix.len(), voies.len());
            if s.volume.is_some() {
                assert_eq!(s.sorties.iter().filter(|s| s.choisie).count(), 1);
                assert!(s.sorties.iter().all(|s| !s.nom.is_empty()));
                assert!(s.voix.iter().all(|v| (0.0..=1.0).contains(&v.volume)));
                assert!(Regleur::trouver().is_ok(), "l'objet qui change de sortie");
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn v(c: &str) -> Voix {
        Voix { cle: c.into(), volume: 0.5, ..Default::default() }
    }
    #[test]
    fn ordre_des_programmes() {
        let l = garder_l_ordre(&[v("jeu"), v("discord")], vec![v(SYSTEME), v("neuf"), v("discord"), v("jeu")]);
        assert_eq!(l.iter().map(|v| v.cle.as_str()).collect::<Vec<_>>(), ["jeu", "discord", "neuf", ""]);
    }
    #[test]
    fn montre_tout_de_suite() {
        let mut s = Son { volume: Some((0.4, true)), micro: Some((0.5, false)), voix: vec![v("a"), v("b")], sorties: vec![Sortie { id: "1".into(), choisie: true, ..Default::default() }, Sortie { id: "2".into(), ..Default::default() }] };
        s.prevoir(&Demande::Volume(0.7));
        assert_eq!(s.volume, Some((0.7, false)), "monter le volume rend le son");
        s.prevoir(&Demande::Couper);
        s.prevoir(&Demande::Sortie("2".into()));
        s.prevoir(&Demande::Voix("b".into(), 0.1));
        s.prevoir(&Demande::CouperVoix("a".into()));
        assert_eq!((s.volume, s.sorties[0].choisie, s.sorties[1].choisie), (Some((0.7, true)), false, true));
        assert_eq!((s.voix[0].muette, s.voix[1].volume), (true, 0.1));
        Son::default().prevoir(&Demande::Volume(1.0));
    }
}
