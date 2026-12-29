//! Spotify, par librespot (licence MIT) : avec un compte Premium seulement. Rien n'est gardé des titres écoutés, et rien ne change dans le compte.
//! Tout se passe sur un seul fil, qui dort tant qu'on ne lui demande rien. Après dix minutes sans musique, il raccroche ; il rappelle tout seul au besoin.
use crate::appli::{Compte, Nouvelle};
use crate::catalogue::{Carte, Genre, Liste, Mot, Titre};
use crate::coffre::{self, Jeton};
use crate::connexion::{self, Arret, Attente};
use crate::langue::t;
use crate::lecteur::{Demande, Dit};
use crate::son::{Reglage, Sortie, Suite, Voix};
use crate::travail::Messager;
use librespot_core::authentication::Credentials;
use librespot_core::{Session, SessionConfig, SpotifyId, SpotifyUri};
use librespot_playback::audio_backend::{Sink, SinkError, SinkResult};
use librespot_playback::config::{Bitrate, PlayerConfig};
use librespot_playback::convert::Converter;
use librespot_playback::decoder::AudioPacket;
use librespot_playback::mixer::NoOpVolume;
use librespot_playback::player::{Player, PlayerEvent};
use librespot_protocol as proto;
use proto::extension_kind::ExtensionKind;
use protobuf::{EnumOrUnknown, Message};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver, UnboundedSender};
use tokio::sync::Notify;
use tokio::time::{sleep, timeout, Instant};

/// Spotify a refusé la clé d'un titre. librespot ne le dit que dans son journal : ailleurs, ce refus ressemble à un titre absent.
static REFUSEE: AtomicBool = AtomicBool::new(false);
struct Journal;
impl log::Log for Journal {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.target() == "librespot_core::audio_key"
    }
    fn log(&self, r: &log::Record) {
        // Sans réponse du tout, c'est la connexion : pas un refus.
        if self.enabled(r.metadata()) && r.args().to_string().starts_with("error audio key") {
            REFUSEE.store(true, Relaxed);
        }
    }
    fn flush(&self) {}
}
enum Interne {
    /// Avec le numéro de l'essai de connexion en cours au moment où elle est faite.
    Demande(Demande, u32),
    /// Le navigateur est revenu avec un jeton, ou non. D'abord le numéro de sa porte.
    Jeton(u16, Result<String, String>),
    /// Personne n'est revenu du navigateur : par le numéro de sa porte.
    TropTard(u16),
    /// D'un lecteur, par son rang.
    Lecteur(u64, PlayerEvent),
}
type Voie = Arc<Mutex<Option<Arc<Voix>>>>;

/// Vu par la fenêtre et par le fil de Spotify : « Annuler », « Se déconnecter » et la fermeture comptent tout de suite, même au milieu d'une connexion.
#[derive(Default)]
struct Partage {
    /// Le numéro de l'essai de connexion, et si le lien est fermé.
    etat: Mutex<(u32, bool)>,
    cloche: Notify,
}
impl Partage {
    fn etat(&self) -> MutexGuard<'_, (u32, bool)> {
        self.etat.lock().unwrap_or_else(|e| e.into_inner())
    }
    fn essai(&self) -> u32 {
        self.etat().0
    }
    fn annuler(&self) {
        self.etat().0 += 1;
        self.cloche.notify_waiters();
    }
    fn fermer(&self) {
        self.etat().1 = true;
        self.cloche.notify_waiters();
    }
    /// Fait `f` si l'essai `n` vaut encore ; personne ne peut l'annuler pendant ce temps. Rien ne s'écrit donc après une annulation.
    fn si<T>(&self, n: u32, f: impl FnOnce() -> T) -> Option<T> {
        let e = self.etat();
        let r = (*e == (n, false)).then(f);
        drop(e);
        r
    }
    /// Attend que l'essai `n` soit annulé.
    async fn annule(&self, n: u32) {
        loop {
            let a = self.cloche.notified();
            tokio::pin!(a);
            a.as_mut().enable();
            if self.si(n, || ()).is_none() {
                return;
            }
            a.await;
        }
    }
}

/// La porte entre la fenêtre et le fil de Spotify. La lâcher ferme tout.
pub struct Lien {
    vers: Option<UnboundedSender<Interne>>,
    voix: Voie,
    fini: std::sync::mpsc::Receiver<()>,
    partage: Arc<Partage>,
    donnees: PathBuf,
}
impl Lien {
    pub fn nouveau(m: Messager<Nouvelle>, reglage: Arc<Reglage>, donnees: &Path, qualite: u32) -> Option<Lien> {
        if log::set_logger(&Journal).is_ok() {
            log::set_max_level(log::LevelFilter::Error);
        }
        let (vers, de) = unbounded_channel();
        let (voix, partage) = (Voie::default(), Arc::new(Partage::default()));
        let (dit_fini, fini) = std::sync::mpsc::channel();
        let a = Atelier::nouveau(m, reglage, donnees, qualite, vers.downgrade(), voix.clone(), partage.clone());
        std::thread::Builder::new().name("spotify".into()).spawn(move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
            if let Ok(r) = tokio::runtime::Builder::new_current_thread().enable_all().build() {
                r.block_on(a.tourner(de));
                r.shutdown_timeout(Duration::from_millis(200));
            }
            drop(dit_fini);
        }).ok()?;
        Some(Lien { vers: Some(vers), voix, fini, partage, donnees: donnees.into() })
    }
    pub fn dire(&self, d: Demande) {
        if d == Demande::Annuler {
            self.partage.annuler();
        }
        if let Some(v) = &self.vers {
            let _ = v.send(Interne::Demande(d, self.partage.essai()));
        }
    }
    /// Pour les essais de la fenêtre : un lien sans personne au bout, et ce qui lui est demandé.
    #[cfg(test)]
    pub fn d_essai() -> (Lien, Espion) {
        let (vers, de) = unbounded_channel();
        (Lien { vers: Some(vers), voix: Voie::default(), fini: std::sync::mpsc::channel().1, partage: Arc::default(), donnees: std::env::temp_dir().join("opti-musique-aucun-dossier") }, Espion(de))
    }
    /// Le volume a changé : qu'on l'entende tout de suite.
    pub fn reveiller(&self) {
        if let Some(v) = &*self.voix.lock().unwrap_or_else(|e| e.into_inner()) {
            v.reveiller();
        }
    }
}
#[cfg(test)]
pub struct Espion(UnboundedReceiver<Interne>);
#[cfg(test)]
impl Espion {
    pub fn demandes(&mut self) -> Vec<Demande> {
        std::iter::from_fn(|| self.0.try_recv().ok()).filter_map(|i| if let Interne::Demande(d, _) = i { Some(d) } else { None }).collect()
    }
}
impl Drop for Lien {
    fn drop(&mut self) {
        self.partage.fermer();
        if let Some(v) = &*self.voix.lock().unwrap_or_else(|e| e.into_inner()) {
            v.dire(|o| o.arret = true);
        }
        // Le temps d'effacer le tampon du titre en cours. S'il traîne, on part sans lui : il sera effacé la fois suivante.
        self.vers = None;
        let _ = self.fini.recv_timeout(Duration::from_secs(1));
        // Fermé par la personne au milieu d'une connexion : rien à voir avec un compte refusé.
        coffre::connexion_finie(&self.donnees);
    }
}

// --------------------------------------------------------------------------- Le son ------
/// Ce que librespot décode va dans notre sortie. Il ne doit jamais recevoir d'erreur à l'arrêt : il fermerait le programme.
struct Puits {
    sortie: Arc<Mutex<Sortie>>,
    tampon: Vec<f32>,
}
impl Sink for Puits {
    fn start(&mut self) -> SinkResult<()> {
        let mut s = self.sortie.lock().unwrap_or_else(|e| e.into_inner());
        if std::mem::take(&mut s.voix.ordres().sourd) {
            s.jeter();
        }
        s.reprendre();
        Ok(())
    }
    fn stop(&mut self) -> SinkResult<()> {
        self.sortie.lock().unwrap_or_else(|e| e.into_inner()).pause();
        Ok(())
    }
    fn write(&mut self, p: AudioPacket, _: &mut Converter) -> SinkResult<()> {
        let AudioPacket::Samples(v) = p else { return Err(SinkError::OnWrite(String::new())) };
        let mut s = self.sortie.lock().unwrap_or_else(|e| e.into_inner());
        if s.voix.ordres().sourd {
            return Ok(());
        }
        self.tampon.clear();
        self.tampon.extend(v.iter().map(|x| *x as f32));
        let mut suite = s.ecrire(&self.tampon);
        // Plus d'appareil de son : librespot attend avec nous, puis recale l'heure lui-même.
        while suite == Suite::Absente {
            suite = s.ecrire(&[]);
        }
        match suite {
            Suite::Arret => Err(SinkError::OnWrite(String::new())),
            _ => Ok(()),
        }
    }
}
/// Quel titre demandé est en cours : librespot numérote chaque demande, on retrouve la nôtre dans l'ordre.
#[derive(Default)]
struct Suivi {
    /// Notre numéro, l'adresse, et où commencer.
    demandes: VecDeque<(u64, Mot, u32)>,
    ici: Option<(u64, u64, Mot, u32)>,
    /// Le numéro de librespot du titre qui vient de finir.
    fini: Option<u64>,
}
impl Suivi {
    fn numero(&mut self, id: u64) {
        // Avancer pendant le chargement le recommence sous le même numéro : c'est toujours le même titre.
        if self.ici.as_ref().is_some_and(|i| i.0 == id) {
            return;
        }
        self.ici = self.demandes.pop_front().map(|(n, u, ms)| (id, n, u, ms));
    }
    fn aller(&mut self, ms: u32) {
        if let Some(d) = self.demandes.back_mut() {
            d.2 = ms;
        } else if let Some(i) = &mut self.ici {
            i.3 = ms;
        }
    }
    /// Le dernier titre demandé, et où il en est.
    fn place(&self) -> Option<(u64, Mot, u32)> {
        self.demandes.back().cloned().or_else(|| self.ici.clone().map(|(_, n, u, ms)| (n, u, ms)))
    }
    /// Une fin annoncée. Vrai si c'est la deuxième pour le même titre : le décodeur est en panne, et le répéterait sans arrêt.
    fn finir(&mut self, id: u64) -> bool {
        self.ici = None;
        std::mem::replace(&mut self.fini, Some(id)) == Some(id)
    }
}
struct Lecteur {
    rang: u64,
    qualite: u32,
    player: Arc<Player>,
    voix: Arc<Voix>,
    sortie: Arc<Mutex<Sortie>>,
    suivi: Suivi,
    /// On l'entend, ou on l'a entendu avant une pause : il est chargé.
    charge: bool,
    /// Déjà redemandé une fois après une coupure.
    deuxieme: bool,
}

// ------------------------------------------------------------------------- L'atelier ------
struct Atelier {
    m: Messager<Nouvelle>,
    reglage: Arc<Reglage>,
    donnees: PathBuf,
    qualite: u32,
    vers: tokio::sync::mpsc::WeakUnboundedSender<Interne>,
    voix: Voie,
    partage: Arc<Partage>,
    /// L'essai de connexion pour lequel on travaille.
    essai: u32,
    session: Option<Session>,
    /// Le jeton rangé vient de cet essai-ci : l'annuler l'efface.
    neuf: bool,
    lecteur: Option<Lecteur>,
    /// La voix qui s'éteint pendant un fondu.
    partante: Option<Arc<Voix>>,
    rang: u64,
    navigateur: Option<(Arret, u32)>,
    joue: bool,
    /// Le titre mis en pause quand on a raccroché, et où il en était.
    reprise: Option<(u64, Mot, u32)>,
    oisif: Instant,
}
const REPOS: Duration = Duration::from_secs(600);
/// Une longue pause rend l'appareil de son à Windows.
const PAUSE: Duration = Duration::from_secs(20);

impl Atelier {
    fn nouveau(m: Messager<Nouvelle>, reglage: Arc<Reglage>, donnees: &Path, qualite: u32, vers: tokio::sync::mpsc::WeakUnboundedSender<Interne>, voix: Voie, partage: Arc<Partage>) -> Atelier {
        Atelier { m, reglage, donnees: donnees.into(), qualite, vers, voix, partage, essai: 0, session: None, neuf: false, lecteur: None, partante: None, rang: 0, navigateur: None, joue: false, reprise: None, oisif: Instant::now() }
    }
    async fn tourner(mut self, mut de: UnboundedReceiver<Interne>) {
        loop {
            // Rien ne joue et on est encore en ligne : un seul réveil, pour raccrocher.
            let fin = (!self.joue && self.session.is_some()).then_some(self.oisif + REPOS);
            let i = tokio::select! {
                i = de.recv() => i,
                _ = async { match fin { Some(f) => tokio::time::sleep_until(f).await, None => std::future::pending().await } } => {
                    self.mettre_de_cote();
                    self.raccrocher();
                    continue;
                }
            };
            match i {
                None => break,
                Some(Interne::Demande(d, essai)) => {
                    (self.oisif, self.essai) = (Instant::now(), essai);
                    self.faire(d).await;
                }
                Some(Interne::Jeton(p, r)) => {
                    // Annulé, ou remplacé par un autre essai : ce jeton ne sert plus.
                    if let Some((_, essai)) = self.navigateur.take_if(|n| n.0.est(p)) {
                        self.essai = essai;
                        self.jeton(r).await;
                    }
                }
                Some(Interne::TropTard(p)) => {
                    if let Some(essai) = self.navigateur.as_ref().filter(|n| n.0.est(p)).map(|n| n.1) {
                        self.essai = essai;
                        self.annuler();
                        self.compte(Compte::Souci(t("La connexion a pris trop de temps. Essaie encore.").into()));
                    }
                }
                Some(Interne::Lecteur(n, e)) => self.evenement(n, e).await,
            }
        }
        self.annuler();
        if let Some(l) = self.lecteur.take() {
            l.voix.dire(|o| o.arret = true);
            let _ = timeout(Duration::from_millis(600), tokio::task::spawn_blocking(move || drop(l))).await;
        }
        self.raccrocher();
        let _ = std::fs::remove_dir_all(self.tampon());
    }
    fn tampon(&self) -> PathBuf {
        self.donnees.join("tampon")
    }
    /// Annulé entre-temps : la fenêtre n'a plus à le savoir.
    fn compte(&self, c: Compte) {
        self.partage.si(self.essai, || self.m.dire(Nouvelle::Compte(c)));
    }
    fn annuler(&mut self) {
        if let Some((a, _)) = self.navigateur.take() {
            a.arreter();
        }
    }
    /// Se sépare du lecteur en pause, en retenant où il en était : « Lecture » en refait un.
    fn mettre_de_cote(&mut self) {
        if let Some(l) = &self.lecteur {
            self.reprise = l.suivi.place();
        }
        self.lacher(Duration::ZERO, false);
    }
    fn raccrocher(&mut self) {
        self.lacher(Duration::ZERO, false);
        if let Some(s) = self.session.take() {
            s.shutdown();
            coffre::connexion_finie(&self.donnees);
        }
    }

    // ------------------------------------------------------------------ La connexion ------
    async fn faire(&mut self, d: Demande) {
        match d {
            Demande::Connecter(demander) => match coffre::lire(&self.donnees) {
                Some(_) => self.reprendre().await,
                None if demander => self.ouvrir_navigateur(),
                None => self.compte(Compte::Aucun),
            },
            Demande::Annuler => {
                self.annuler();
                // Annulé juste au moment où la connexion aboutissait.
                if self.session.is_some() {
                    self.raccrocher();
                }
                if std::mem::take(&mut self.neuf) {
                    let _ = coffre::effacer(&self.donnees);
                }
            }
            Demande::Deconnecter => {
                self.annuler();
                self.raccrocher();
            }
            // Une longue liste n'empêche pas de mettre en pause : elle arrive à côté.
            Demande::Liste(u, genre) => {
                let (s, m) = (self.en_ligne().await, self.m.clone());
                tokio::spawn(async move {
                    let l = match &s {
                        Ok(s) => liste(s, &u, genre).await,
                        Err(e) => Err(e.clone()),
                    };
                    m.dire(Nouvelle::Liste(l.unwrap_or_else(|souci| Liste { souci, attend: false, ..Liste::en_route(&u, "", genre) })));
                });
            }
            Demande::Chercher(q) => {
                let (s, m, uri) = (self.en_ligne().await, self.m.clone(), format!("recherche:{q}"));
                tokio::spawn(async move {
                    let l = match &s {
                        Ok(s) => chercher(s, &q, &uri).await,
                        Err(e) => Err(e.clone()),
                    };
                    m.dire(Nouvelle::Liste(l.unwrap_or_else(|souci| Liste { souci, attend: false, ..Liste::en_route(&uri, &q, Genre::Recherche) })));
                });
            }
            Demande::Titres(v) => {
                if let (Ok(s), m) = (self.en_ligne().await, self.m.clone()) {
                    tokio::spawn(async move {
                        if let Ok(v) = titres(&s, &v).await {
                            m.dire(Nouvelle::Titres(v));
                        }
                    });
                }
            }
            Demande::Jouer { numero, uri, debut, en_pause, fondu } => self.jouer(numero, uri, debut, en_pause, fondu).await,
            Demande::Preparer(u) => {
                if let (Some(l), Ok(u)) = (&self.lecteur, SpotifyUri::from_uri(&u)) {
                    l.player.preload(u);
                }
            }
            Demande::Pause(p) => self.pause(p).await,
            Demande::Aller(ms) => {
                if let Some(r) = &mut self.reprise {
                    r.2 = ms;
                }
                if let Some(l) = &mut self.lecteur {
                    l.suivi.aller(ms);
                    // Arrêté puis relancé : la sortie sait ainsi où finit l'ancien endroit.
                    if l.charge {
                        l.voix.dire(|o| (o.sourd, o.vider) = (true, true));
                    }
                    if l.charge && self.joue {
                        l.player.pause();
                        l.player.seek(ms);
                        l.player.play();
                    } else {
                        l.player.seek(ms);
                    }
                }
            }
            Demande::Arreter(fondu) => {
                self.lacher(fondu, true);
                (self.joue, self.reprise) = (false, None);
            }
            Demande::Qualite(q) => {
                // Le titre en cours garde la sienne, et le suivant prend la nouvelle (voir `preparer`). En pause, il la prend en repartant.
                self.qualite = q;
                if !self.joue {
                    self.mettre_de_cote();
                }
            }
        }
    }
    fn ouvrir_navigateur(&mut self) {
        use windows::core::{w, HSTRING};
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        self.annuler();
        self.neuf = false;
        let a = match Attente::nouvelle(&SessionConfig::default().client_id) {
            Ok(a) => a,
            Err(e) => return self.compte(Compte::Souci(e)),
        };
        let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(a.adresse.as_str()), None, None, SW_SHOWNORMAL) };
        if r.0 as usize <= 32 {
            return self.compte(Compte::Souci(t("Le navigateur n'a pas pu s'ouvrir.").into()));
        }
        self.compte(Compte::Navigateur);
        self.navigateur = Some((a.arret.clone(), self.essai));
        let (port, vers) = (a.arret.port(), self.vers.clone());
        std::thread::spawn(move || {
            if let (Some(r), Some(v)) = (a.attendre(), vers.upgrade()) {
                let _ = v.send(Interne::Jeton(port, r));
            }
        });
        // Une page oubliée ne laisse pas la porte ouverte.
        let vers = self.vers.clone();
        tokio::spawn(async move {
            sleep(Duration::from_secs(300)).await;
            if let Some(v) = vers.upgrade() {
                let _ = v.send(Interne::TropTard(port));
            }
        });
    }
    async fn jeton(&mut self, r: Result<String, String>) {
        let r = match r {
            Ok(j) => {
                self.compte(Compte::EnCours);
                let k = j.clone();
                // Demandé avant tout le reste : librespot, lui, fermerait le programme.
                let premium = tokio::select! {
                    p = tokio::task::spawn_blocking(move || connexion::premium(&k)) => p.unwrap_or(None),
                    _ = self.partage.annule(self.essai) => return,
                };
                match premium {
                    Some(false) => Err(t("Ce compte n'est pas Premium : Spotify ne permet pas de l'écouter ici.").to_string()),
                    _ => self.ouvrir_session(Credentials::with_access_token(j)).await.map_err(|e| e.0),
                }
            }
            Err(e) => Err(e),
        };
        match r {
            Ok(()) => {
                self.neuf = true;
                self.accueillir().await;
            }
            Err(e) => self.compte(Compte::Souci(e)),
        }
    }
    async fn reprendre(&mut self) {
        self.neuf = false;
        if self.session.as_ref().is_some_and(|s| !s.is_invalid()) {
            return self.accueillir().await;
        }
        match self.rappeler().await {
            Ok(()) => self.accueillir().await,
            Err(e) => self.compte(Compte::Souci(e)),
        }
    }
    /// Avec ce qui est rangé dans le coffre.
    async fn rappeler(&mut self) -> Result<(), String> {
        let Some(j) = coffre::lire(&self.donnees) else { return Err(t("Connecte-toi à Spotify pour écouter ce titre.").into()) };
        let c = Credentials { username: Some(j.nom), auth_type: protobuf::Enum::from_i32(j.sorte).unwrap_or_default(), auth_data: j.secret };
        self.ouvrir_session(c).await.map_err(|(e, refuse)| {
            if refuse {
                let _ = coffre::effacer(&self.donnees);
            }
            e
        })
    }
    /// Vrai avec l'erreur : Spotify ne veut plus de ce jeton. Une erreur vide : c'est la personne qui a annulé.
    async fn ouvrir_session(&mut self, c: Credentials) -> Result<(), (String, bool)> {
        let annule = || (String::new(), false);
        let config = self.partage.si(self.essai, || {
            let _ = std::fs::create_dir_all(self.tampon());
            coffre::connexion_commence(&self.donnees);
            SessionConfig { tmp_dir: self.tampon(), device_id: appareil(&self.donnees), ..Default::default() }
        });
        let s = Session::new(config.ok_or_else(annule)?, None);
        let r = tokio::select! {
            r = timeout(Duration::from_secs(20), s.connect(c, false)) => match r {
                Ok(Ok(())) => Ok(()),
                Ok(Err(e)) => Err(refus(&e.to_string())),
                Err(_) => Err((t("Spotify ne répond pas.").to_string(), false)),
            },
            _ = self.partage.annule(self.essai) => Err(annule()),
        };
        // Rangé seulement si personne n'a annulé ou ne s'est déconnecté pendant ce temps.
        let r = r.and_then(|_| {
            self.partage.si(self.essai, || {
                let secret = s.auth_data();
                if !secret.is_empty() {
                    let sorte = protobuf::Enum::value(&proto::authentication::AuthenticationType::AUTHENTICATION_STORED_SPOTIFY_CREDENTIALS);
                    let _ = coffre::ranger(&self.donnees, &Jeton { nom: s.username(), sorte, secret });
                }
            }).ok_or_else(annule)
        });
        if let Err(e) = r {
            s.shutdown();
            coffre::connexion_finie(&self.donnees);
            return Err(e);
        }
        // Le compte est annoncé juste après : passé ce délai, il convient.
        let d = self.donnees.clone();
        tokio::spawn(async move {
            sleep(Duration::from_secs(10)).await;
            coffre::connexion_finie(&d);
        });
        if let Some(l) = &self.lecteur {
            l.player.set_session(s.clone());
        }
        self.session = Some(s);
        Ok(())
    }
    /// La session, rouverte si elle s'est coupée.
    async fn en_ligne(&mut self) -> Result<Session, String> {
        if let Some(s) = self.session.as_ref().filter(|s| !s.is_invalid()) {
            return Ok(s.clone());
        }
        self.session = None;
        self.rappeler().await?;
        self.session.clone().ok_or_else(|| t("Spotify ne répond pas.").into())
    }
    async fn accueillir(&mut self) {
        let Some(s) = self.session.clone() else { return };
        self.compte(Compte::Connecte(s.username()));
        let m = self.m.clone();
        tokio::spawn(async move {
            if let Ok(v) = playlists(&s).await {
                m.dire(Nouvelle::Playlists(v));
            }
            // Son nom affiché, au lieu de l'identifiant.
            if let Some(n) = s.spclient().get_user_profile(&s.username(), Some(1), Some(1)).await.ok().and_then(|o| lire_nom(&o)) {
                m.dire(Nouvelle::Nom(n));
            }
        });
    }

    // ------------------------------------------------------------------- La lecture ------
    fn nouveau_lecteur(&mut self, s: &Session, monter: Duration) -> Lecteur {
        self.rang += 1;
        let voix = Voix::nouvelle(monter);
        *self.voix.lock().unwrap_or_else(|e| e.into_inner()) = Some(voix.clone());
        let sortie = Arc::new(Mutex::new(Sortie::nouvelle(librespot_playback::SAMPLE_RATE, self.reglage.clone(), voix.clone())));
        let bitrate = match self.qualite { 0..=96 => Bitrate::Bitrate96, 97..=160 => Bitrate::Bitrate160, _ => Bitrate::Bitrate320 };
        let (p, rang, vers) = (sortie.clone(), self.rang, self.vers.clone());
        let player = Player::new(PlayerConfig { bitrate, ditherer: None, ..Default::default() }, s.clone(), Box::new(NoOpVolume), move || {
            unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_MULTITHREADED); }
            Box::new(Puits { sortie: p, tampon: vec![] })
        });
        let mut e = player.get_player_event_channel();
        tokio::spawn(async move {
            while let Some(e) = e.recv().await {
                match vers.upgrade() {
                    Some(v) => drop(v.send(Interne::Lecteur(rang, e))),
                    None => break,
                }
            }
        });
        Lecteur { rang, qualite: self.qualite, player, voix, sortie, suivi: Suivi::default(), charge: false, deuxieme: false }
    }
    /// Fait taire tout de suite le titre qui s'éteignait en fondu.
    fn taire_la_partante(&mut self) {
        if let Some(v) = self.partante.take() {
            v.dire(|o| o.arret = true);
        }
    }
    /// Se sépare du lecteur : tout de suite, ou après `dans`. `baisser` : sa voix s'éteint pendant ce temps ; sinon elle finit ce qu'elle a en réserve.
    fn lacher(&mut self, dans: Duration, baisser: bool) {
        self.taire_la_partante();
        let Some(l) = self.lecteur.take() else { return };
        if dans.is_zero() {
            l.voix.dire(|o| o.arret = true);
        } else {
            if baisser {
                l.voix.partir(dans);
            }
            self.partante = Some(l.voix.clone());
        }
        // Le fermer attend la fin de son fil : jamais ici.
        std::thread::spawn(move || {
            std::thread::sleep(dans);
            l.voix.dire(|o| o.arret = true);
            drop(l);
        });
    }
    async fn jouer(&mut self, numero: u64, uri: Mot, debut: u32, en_pause: bool, fondu: Duration) {
        let Ok(u) = SpotifyUri::from_uri(&uri) else { return self.m.dire(Nouvelle::Son(numero, Dit::Souci(t("Ce titre n'est plus disponible.").into()))) };
        let s = match self.en_ligne().await {
            Ok(s) => s,
            Err(e) => return self.m.dire(Nouvelle::Son(numero, Dit::Coupe(e))),
        };
        self.preparer(&s, en_pause, fondu);
        (self.joue, self.reprise) = (!en_pause, None);
        let Some(l) = &mut self.lecteur else { return };
        l.suivi.demandes.push_back((numero, uri, debut));
        REFUSEE.store(false, Relaxed);
        l.player.load(u, !en_pause, debut);
    }
    /// Un lecteur prêt pour le titre suivant : le même si possible, un neuf pour un fondu ou une autre qualité.
    fn preparer(&mut self, s: &Session, en_pause: bool, fondu: Duration) {
        // Le titre d'avant est fini : ce qui reste en réserve se joue, et le nouveau s'enchaîne sans trou. Sinon, on coupe.
        let enchaine = self.joue && !en_pause && self.lecteur.as_ref().is_some_and(|l| l.suivi.ici.is_none() && l.charge);
        if !fondu.is_zero() {
            self.lacher(fondu, true);
        } else if self.lecteur.as_ref().is_some_and(|l| l.qualite != self.qualite || l.player.is_invalid()) {
            let reste = self.lecteur.as_ref().filter(|_| enchaine).and_then(|l| l.sortie.try_lock().ok().map(|s| s.retard())).unwrap_or(0);
            self.lacher(Duration::from_millis(reste as u64), false);
        } else if !enchaine {
            self.taire_la_partante();
        }
        let neuf = self.lecteur.is_none();
        if neuf {
            self.lecteur = Some(self.nouveau_lecteur(s, fondu));
        }
        let Some(l) = &mut self.lecteur else { return };
        let coupe = neuf || !enchaine;
        l.voix.dire(|o| (o.pause, o.sourd, o.vider) = (en_pause, coupe, coupe));
        if coupe {
            l.player.stop();
        }
        (l.deuxieme, l.charge) = (false, false);
    }
    async fn pause(&mut self, p: bool) {
        if p {
            self.taire_la_partante();
        }
        if !p && self.lecteur.is_none() {
            if let Some((n, u, ms)) = self.reprise.take() {
                return self.jouer(n, u, ms, false, Duration::ZERO).await;
            }
        }
        self.joue = !p && self.lecteur.is_some();
        let Some(l) = &self.lecteur else { return };
        l.voix.dire(|o| o.pause = p);
        if !p {
            return l.player.play();
        }
        l.player.pause();
        let (voix, sortie) = (l.voix.clone(), l.sortie.clone());
        tokio::spawn(async move {
            sleep(PAUSE).await;
            if voix.ordres().pause {
                if let Ok(mut s) = sortie.try_lock() {
                    s.fermer();
                }
            }
        });
    }
    async fn evenement(&mut self, rang: u64, e: PlayerEvent) {
        let Some(l) = self.lecteur.as_mut().filter(|l| l.rang == rang) else { return };
        if let PlayerEvent::PlayRequestIdChanged { play_request_id } = e {
            l.suivi.numero(play_request_id);
            return;
        }
        let Some((id, numero, uri, debut)) = l.suivi.ici.clone() else {
            // En panne de données, librespot répète la fin du titre sans jamais s'arrêter.
            if let PlayerEvent::EndOfTrack { play_request_id, .. } = e {
                if l.suivi.demandes.is_empty() && l.suivi.finir(play_request_id) {
                    l.player.stop();
                }
            }
            return;
        };
        if e.get_play_request_id() != Some(id) {
            return;
        }
        l.charge |= matches!(e, PlayerEvent::Playing { .. } | PlayerEvent::Paused { .. });
        match e {
            // Ce qui est en réserve n'a pas été entendu : il reprendra de là si l'appareil est rendu à Windows.
            PlayerEvent::Paused { position_ms, .. } => {
                let retard = l.sortie.try_lock().map_or(0, |s| s.retard());
                l.suivi.ici = Some((id, numero, uri, position_ms.saturating_sub(retard)));
            }
            PlayerEvent::Playing { position_ms, .. } | PlayerEvent::Seeked { position_ms, .. } | PlayerEvent::PositionCorrection { position_ms, .. } => {
                // Ce qui est encore en réserve s'entend d'abord : les paroles doivent suivre l'oreille.
                let retard = if l.voix.ordres().sourd { 0 } else { l.sortie.try_lock().map_or(0, |s| s.retard()) };
                let m = self.m.clone();
                let dire = move || m.dire(Nouvelle::Son(numero, Dit::Joue(position_ms)));
                if retard < 40 || !matches!(e, PlayerEvent::Playing { .. }) {
                    dire();
                } else {
                    tokio::spawn(async move {
                        sleep(Duration::from_millis(retard as u64)).await;
                        dire();
                    });
                }
            }
            PlayerEvent::TimeToPreloadNextTrack { .. } => self.m.dire(Nouvelle::Bientot(numero)),
            PlayerEvent::EndOfTrack { .. } => {
                l.suivi.finir(id);
                self.oisif = Instant::now();
                self.m.dire(Nouvelle::Son(numero, Dit::Fini));
            }
            PlayerEvent::Unavailable { track_id, .. } => {
                // Celui qu'on préparait n'existe plus : on le saura en y arrivant.
                if track_id.to_uri().ok().as_deref() != Some(&*uri) {
                    return;
                }
                // Inutile d'essayer les autres : c'est ce lecteur que Spotify refuse, pas ce titre.
                if REFUSEE.swap(false, Relaxed) {
                    self.joue = false;
                    return self.m.dire(Nouvelle::Son(numero, Dit::Refus));
                }
                // Coupé d'Internet un moment : une deuxième fois avec une session neuve.
                let coupe = self.session.as_ref().is_none_or(|s| s.is_invalid());
                if coupe && !std::mem::replace(&mut l.deuxieme, true) {
                    let en_pause = l.voix.ordres().pause;
                    match self.en_ligne().await {
                        Ok(_) => {
                            if let Some(l) = &mut self.lecteur {
                                l.suivi.demandes.push_back((numero, uri, debut));
                                l.player.load(track_id, !en_pause, debut);
                            }
                        }
                        Err(e) => self.m.dire(Nouvelle::Son(numero, Dit::Coupe(e))),
                    }
                    return;
                }
                // Lui, ou Internet ? Si sa fiche n'arrive pas non plus, les titres suivants ne marcheraient pas mieux.
                let (s, m) = (self.session.clone(), self.m.clone());
                tokio::spawn(async move {
                    let fiche = match &s {
                        Some(s) => timeout(Duration::from_secs(8), titres(s, &[uri.to_string()])).await.is_ok_and(|r| r.is_ok()),
                        None => false,
                    };
                    m.dire(Nouvelle::Son(numero, if fiche { Dit::Souci(t("Spotify ne le propose pas ici.").into()) } else { Dit::Coupe(t("Spotify est injoignable : vérifie ta connexion à Internet.").into()) }));
                });
            }
            _ => {}
        }
    }
}
/// Un nom d'appareil à lui, tiré au hasard une fois : il ne dit rien du PC.
fn appareil(d: &Path) -> String {
    let f = coffre::appareil(d);
    if let Some(s) = std::fs::read_to_string(&f).ok().filter(|s| s.len() == 36) {
        return s;
    }
    let s = SessionConfig::default().device_id;
    let _ = crate::reglages::ecrire(&f, s.as_bytes());
    s
}
/// Ce que Spotify répond à une connexion refusée, en clair. Vrai : le jeton ne vaut plus rien.
fn refus(e: &str) -> (String, bool) {
    let a = |m: &str| e.contains(m);
    if a("Premium account required") {
        (t("Ce compte n'est pas Premium : Spotify ne permet pas de l'écouter ici.").into(), true)
    } else if a("Bad credentials") || a("Could not validate credentials") {
        (t("Spotify n'accepte plus la connexion gardée. Connecte-toi à nouveau.").into(), true)
    } else if a("Travel restriction") {
        (t("Spotify limite ce compte dans ce pays.").into(), false)
    } else if a("Application banned") || a("Invalid app key") {
        (t("Spotify bloque maintenant ce type de lecteur.").into(), false)
    } else {
        (t("Spotify est injoignable : vérifie ta connexion à Internet.").into(), false)
    }
}

// ------------------------------------------------------- Ce que Spotify sait, en titres ------
/// Combien de titres par demande.
const LOT: usize = 60;
const MAX_TITRES: usize = 5000;

fn souci<E>(_: E) -> String {
    t("Spotify n'a pas pu donner cette page. Essaie encore.").into()
}
fn hexa(o: &[u8]) -> String {
    o.iter().map(|c| format!("{c:02x}")).collect()
}
fn adresse(genre: &str, gid: &[u8]) -> Mot {
    SpotifyId::from_raw(gid).and_then(|i| i.to_base62()).map(|i| format!("spotify:{genre}:{i}")).unwrap_or_default().into()
}
/// « image:64=...,300=...,640=... »
fn pochette(v: &[proto::metadata::Image]) -> Mot {
    use proto::metadata::image::Size;
    let v: Vec<String> = v.iter().filter(|i| !i.file_id().is_empty()).map(|i| {
        let px = match i.width() {
            0 => match i.size() { Size::SMALL => 64, Size::DEFAULT => 300, _ => 640 },
            n => n,
        };
        format!("{px}={}", hexa(i.file_id()))
    }).collect();
    if v.is_empty() { "".into() } else { format!("image:{}", v.join(",")).into() }
}
fn couverture(a: &proto::metadata::Album) -> Mot {
    if a.cover_group.image.is_empty() { pochette(&a.cover) } else { pochette(&a.cover_group.image) }
}
fn noms(v: &[proto::metadata::Artist]) -> Mot {
    v.iter().map(|a| a.name()).filter(|n| !n.is_empty()).collect::<Vec<_>>().join(", ").into()
}
fn titre(uri: &str, x: &proto::metadata::Track) -> Titre {
    Titre {
        uri: uri.into(),
        nom: x.name().into(),
        artistes: noms(&x.artist),
        artiste_uri: x.artist.first().map(|a| adresse("artist", a.gid())).unwrap_or_default(),
        album: x.album.name().into(),
        album_uri: if x.album.gid().is_empty() { "".into() } else { adresse("album", x.album.gid()) },
        pochette: couverture(&x.album),
        duree: x.duration().max(0) as u32,
    }
}
fn seul(uri: Mot) -> Titre {
    Titre { uri, ..Default::default() }
}
fn carte_album(a: &proto::metadata::Album) -> Carte {
    let an = if a.date.year() > 0 { a.date.year().to_string() } else { String::new() };
    Carte { uri: adresse("album", a.gid()), nom: a.name().into(), sous: if an.is_empty() { noms(&a.artist) } else { an.into() }, pochette: couverture(a) }
}
fn image_playlist(a: &proto::playlist4_external::ListAttributes) -> Mot {
    if a.picture().is_empty() { "".into() } else { format!("image:300={}", hexa(a.picture())).into() }
}
/// Les playlists du compte, dans leur ordre. Les dossiers n'ont pas de page à eux : ce qu'ils contiennent se suit.
fn lire_playlists(l: &proto::playlist4_external::SelectedListContent) -> Vec<Carte> {
    let vides = proto::playlist4_external::MetaItem::new();
    l.contents.items.iter().enumerate().filter(|(_, i)| i.uri().starts_with("spotify:playlist:")).map(|(n, i)| {
        let m = l.contents.meta_items.get(n).unwrap_or(&vides);
        Carte { uri: i.uri().into(), nom: m.attributes.name().into(), sous: t("Playlist").into(), pochette: image_playlist(&m.attributes) }
    }).filter(|c| !c.nom.is_empty()).collect()
}
fn lire_nom(o: &[u8]) -> Option<String> {
    serde_json::from_slice::<serde_json::Value>(o).ok()?["name"].as_str().filter(|n| !n.is_empty()).map(str::to_string)
}
fn est_titre(u: &str) -> bool {
    u.starts_with("spotify:track:")
}
/// Les titres d'un artiste écoutés dans ce pays, sinon les premiers donnés.
fn populaires(a: &proto::metadata::Artist, pays: &str) -> Vec<Titre> {
    a.top_track.iter().find(|x| x.country() == pays).or(a.top_track.first()).map(|x| x.track.iter().map(|x| seul(adresse("track", x.gid()))).collect()).unwrap_or_default()
}

async fn playlists(s: &Session) -> Result<Vec<Carte>, String> {
    let (mut v, mut de) = (vec![], 0);
    loop {
        let o = s.spclient().get_rootlist(de, Some(200)).await.map_err(souci)?;
        let l = proto::playlist4_external::SelectedListContent::parse_from_bytes(&o).map_err(souci)?;
        v.extend(lire_playlists(&l));
        de += l.contents.items.len();
        if l.contents.items.is_empty() || !l.contents.truncated() || de >= 1000 {
            return Ok(v);
        }
    }
}
/// Beaucoup de fiches d'un coup : les titres, ou les albums d'un artiste.
async fn fiches(s: &Session, uris: &[String], sorte: ExtensionKind) -> Result<Vec<(String, Vec<u8>)>, String> {
    use proto::extended_metadata::{BatchedEntityRequest, EntityRequest, ExtensionQuery};
    let mut v = vec![];
    for lot in uris.chunks(LOT) {
        let entity_request = lot.iter().map(|u| EntityRequest { entity_uri: u.clone(), query: vec![ExtensionQuery { extension_kind: EnumOrUnknown::new(sorte), ..Default::default() }], ..Default::default() }).collect();
        let r = s.spclient().get_extended_metadata(BatchedEntityRequest { entity_request, ..Default::default() }).await.map_err(souci)?;
        for x in r.extended_metadata.into_iter().flat_map(|a| a.extension_data) {
            if let Some(d) = x.extension_data.into_option() {
                v.push((x.entity_uri, d.value));
            }
        }
    }
    Ok(v)
}
async fn titres(s: &Session, uris: &[String]) -> Result<Vec<Titre>, String> {
    let v = fiches(s, uris, ExtensionKind::TRACK_V4).await?;
    Ok(v.iter().filter_map(|(u, o)| Some(titre(u, &proto::metadata::Track::parse_from_bytes(o).ok()?))).filter(|t| !t.nom.is_empty()).collect())
}
/// Les adresses d'un « contexte » : les titres aimés, une recherche. Il arrive par pages.
async fn contexte(s: &Session, uri: &str, max: usize) -> Result<Vec<Titre>, String> {
    let c = s.spclient().get_context(uri).await.map_err(souci)?;
    let mut v = vec![];
    let mut pages: VecDeque<_> = c.pages.into();
    let mut lues = 0;
    while let Some(p) = pages.pop_front() {
        v.extend(p.tracks.iter().map(|x| if x.uri().is_empty() && !x.gid().is_empty() { adresse("track", x.gid()) } else { x.uri().into() }).filter(|u: &Mot| est_titre(u)).map(seul));
        let suite = if p.tracks.is_empty() { p.page_url() } else { p.next_page_url() };
        lues += 1;
        if v.len() >= max || lues > 100 {
            break;
        }
        if !suite.is_empty() {
            let o = s.spclient().get_next_page(suite).await.map_err(souci)?;
            if let Ok(p) = std::str::from_utf8(&o).map_err(souci).and_then(lire_page) {
                pages.push_front(p);
            }
        }
    }
    v.truncate(max);
    Ok(v)
}
fn lire_page(o: &str) -> Result<proto::context_page::ContextPage, String> {
    protobuf_json_mapping::parse_from_str_with_options(o, &protobuf_json_mapping::ParseOptions { ignore_unknown_fields: true, ..Default::default() }).map_err(souci)
}
async fn liste(s: &Session, uri: &str, genre: Genre) -> Result<Liste, String> {
    let mut l = Liste { attend: false, ..Liste::en_route(uri, "", genre) };
    let u = SpotifyUri::from_uri(uri);
    match (genre, u) {
        (Genre::Playlist, Ok(SpotifyUri::Playlist { id, .. })) => {
            let o = s.spclient().get_playlist(&id).await.map_err(souci)?;
            let p = proto::playlist4_external::SelectedListContent::parse_from_bytes(&o).map_err(souci)?;
            (l.nom, l.sous, l.pochette) = (p.attributes.name().into(), t("Playlist").into(), image_playlist(&p.attributes));
            l.titres = p.contents.items.iter().filter(|i| est_titre(i.uri())).take(MAX_TITRES).map(|i| seul(i.uri().into())).collect();
        }
        (Genre::Album, Ok(u)) => {
            let o = s.spclient().get_album_metadata(&u).await.map_err(souci)?;
            let a = proto::metadata::Album::parse_from_bytes(&o).map_err(souci)?;
            (l.nom, l.sous, l.pochette) = (a.name().into(), noms(&a.artist), couverture(&a));
            l.titres = a.disc.iter().flat_map(|d| &d.track).map(|x| seul(adresse("track", x.gid()))).collect();
        }
        (Genre::Artiste, Ok(u)) => {
            let o = s.spclient().get_artist_metadata(&u).await.map_err(souci)?;
            let a = proto::metadata::Artist::parse_from_bytes(&o).map_err(souci)?;
            (l.nom, l.sous) = (a.name().into(), t("Artiste").into());
            l.pochette = if a.portrait_group.image.is_empty() { pochette(&a.portrait) } else { pochette(&a.portrait_group.image) };
            l.titres = populaires(&a, &s.country());
            // Chaque groupe est un même album dans plusieurs éditions : la première suffit.
            let v: Vec<String> = a.album_group.iter().chain(&a.single_group).filter_map(|g| g.album.first()).map(|x| adresse("album", x.gid()).to_string()).take(LOT).collect();
            let f = fiches(s, &v, ExtensionKind::ALBUM_V4).await.unwrap_or_default();
            l.cartes = v.iter().filter_map(|u| f.iter().find(|x| x.0 == *u)).filter_map(|x| proto::metadata::Album::parse_from_bytes(&x.1).ok()).map(|a| carte_album(&a)).collect();
        }
        (Genre::Aimes, _) => {
            l.nom = t("Titres aimés").into();
            l.titres = contexte(s, &format!("spotify:user:{}:collection", s.username()), MAX_TITRES).await?;
        }
        _ => return Err(souci(())),
    }
    Ok(l)
}
/// Une recherche rend des titres ; leurs albums et leurs artistes en sont tirés.
async fn chercher(s: &Session, q: &str, uri: &str) -> Result<Liste, String> {
    let mots: Vec<String> = q.split_whitespace().map(crate::web::pour_adresse).collect();
    let v: Vec<String> = contexte(s, &format!("spotify:search:{}", mots.join("+")), LOT).await?.iter().map(|x| x.uri.to_string()).collect();
    let connus = titres(s, &v).await?;
    let titres: Vec<Titre> = v.iter().filter_map(|u| connus.iter().find(|x| *x.uri == **u)).cloned().collect();
    Ok(Liste { cartes: autour(&titres), titres, attend: false, ..Liste::en_route(uri, q, Genre::Recherche) })
}
fn autour(v: &[Titre]) -> Vec<Carte> {
    let mut c: Vec<Carte> = vec![];
    for x in v {
        let artiste = x.artistes.split(", ").next().unwrap_or("");
        let deux = [(&x.artiste_uri, artiste, t("Artiste")), (&x.album_uri, &*x.album, &*x.artistes)];
        for (uri, nom, sous) in deux {
            if !uri.is_empty() && !c.iter().any(|y| y.uri == *uri) {
                c.push(Carte { uri: uri.clone(), nom: nom.into(), sous: sous.into(), pochette: x.pochette.clone() });
            }
        }
    }
    // Les artistes d'abord, trois au plus.
    let (a, b): (Vec<_>, Vec<_>) = c.into_iter().partition(|c| c.uri.starts_with("spotify:artist:"));
    a.into_iter().take(3).chain(b).take(12).collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    use proto::metadata::{image::Size, Album, AlbumGroup, Artist, Date, Image, ImageGroup, TopTracks, Track};
    use proto::playlist4_external::{Item, ListAttributes, ListItems, MetaItem, SelectedListContent};
    use protobuf::MessageField;

    fn image(id: u8, taille: Size, px: i32) -> Image {
        let mut i = Image::new();
        i.set_file_id(vec![id; 20]);
        i.set_size(taille);
        if px > 0 { i.set_width(px) }
        i
    }
    fn artiste(n: u8, nom: &str) -> Artist {
        Artist { gid: Some(vec![n; 16]), name: Some(nom.into()), ..Default::default() }
    }
    fn album(n: u8, nom: &str) -> Album {
        Album { gid: Some(vec![n; 16]), name: Some(nom.into()), artist: vec![artiste(9, "Zoé")], date: MessageField::some(Date { year: Some(2019), ..Default::default() }), cover_group: MessageField::some(ImageGroup { image: vec![image(0xab, Size::SMALL, 0), image(0xcd, Size::DEFAULT, 0), image(0xef, Size::LARGE, 640)], ..Default::default() }), ..Default::default() }
    }
    fn dossier(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("opti-musique-{n}-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    /// Un atelier dont on garde les nouvelles. Rien ne part sur Internet tant qu'on ne lui demande pas de titre.
    fn atelier(d: &Path) -> (Atelier, std::sync::mpsc::Receiver<Nouvelle>, UnboundedSender<Interne>, UnboundedReceiver<Interne>) {
        let (m, nouvelles) = Messager::nouveau(Default::default());
        let (vers, de) = unbounded_channel();
        (Atelier::nouveau(m, Arc::default(), d, 160, vers.downgrade(), Voie::default(), Arc::default()), nouvelles, vers, de)
    }
    fn essai<F: std::future::Future<Output = ()>>(f: F) {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(f);
    }
    /// Avancer pendant le chargement : librespot annonce deux fois le même numéro.
    #[test]
    fn avancer_pendant_le_chargement() {
        let mut s = Suivi::default();
        s.demandes.push_back((1, "a".into(), 0));
        s.aller(5000);
        s.numero(70);
        assert_eq!(s.ici, Some((70, 1, "a".into(), 5000)));
        s.numero(70);
        assert_eq!(s.ici.as_ref().map(|i| i.1), Some(1), "le même titre, pas un titre perdu");
        s.aller(9000);
        assert_eq!(s.place(), Some((1, "a".into(), 9000)));
        s.demandes.push_back((2, "b".into(), 100));
        assert_eq!(s.place(), Some((2, "b".into(), 100)), "le dernier demandé compte");
        s.numero(71);
        assert_eq!(s.ici, Some((71, 2, "b".into(), 100)));
        assert!(!s.finir(71) && s.ici.is_none());
        assert!(s.finir(71), "une fin répétée : le décodeur est en panne");
        s.numero(72);
        assert!(s.ici.is_none() && s.place().is_none());
    }
    /// « Annuler » et « Se déconnecter » comptent même si la connexion aboutit juste après.
    #[test]
    fn rien_ne_se_range_apres_une_annulation() {
        let d = dossier("annulation");
        let j = Jeton { nom: "quelqu'un".into(), sorte: 1, secret: vec![1, 2, 3] };
        let (p, ranger) = (Partage::default(), |p: &Partage, n| p.si(n, || coffre::ranger(&d, &j).unwrap()));
        let n = p.essai();
        assert!(ranger(&p, n).is_some() && coffre::existe(&d));
        coffre::effacer(&d).unwrap();
        p.annuler();
        assert!(ranger(&p, n).is_none() && !coffre::existe(&d), "annulé");
        let n = p.essai();
        assert!(ranger(&p, n).is_some(), "l'essai suivant vaut");
        p.fermer();
        coffre::effacer(&d).unwrap();
        assert!(ranger(&p, n).is_none() && !coffre::existe(&d), "déconnecté");
        std::fs::remove_dir_all(&d).unwrap();
    }
    #[test]
    fn annuler_reveille_la_connexion() {
        essai(async {
            let p = Arc::new(Partage::default());
            let (q, n) = (p.clone(), p.essai());
            let attente = tokio::spawn(async move { q.annule(n).await });
            sleep(Duration::from_millis(30)).await;
            assert!(!attente.is_finished());
            p.annuler();
            timeout(Duration::from_secs(2), attente).await.unwrap().unwrap();
            timeout(Duration::from_secs(2), p.annule(n)).await.expect("déjà annulé : tout de suite");
        });
    }
    /// Le navigateur revient après « Annuler » : rien n'est rangé, et la fenêtre n'en entend plus parler.
    #[test]
    fn un_jeton_en_retard() {
        let d = dossier("retard");
        essai(async {
            let (mut a, nouvelles, _vers, _de) = atelier(&d);
            a.compte(Compte::Navigateur);
            assert!(matches!(nouvelles.try_recv(), Ok(Nouvelle::Compte(Compte::Navigateur))));
            a.partage.annuler();
            a.jeton(Err("refusé".into())).await;
            assert_eq!(a.ouvrir_session(Credentials::with_access_token("faux")).await, Err((String::new(), false)));
            a.compte(Compte::Connecte("x".into()));
            assert!(nouvelles.try_recv().is_err());
            assert_eq!(std::fs::read_dir(&d).unwrap().count(), 0, "ni jeton, ni marque, ni tampon");
        });
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Fermer au milieu d'une connexion n'est pas un compte refusé.
    #[test]
    fn fermer_retire_la_marque() {
        let d = dossier("marque");
        let (m, _nouvelles) = Messager::nouveau(Default::default());
        let l = Lien::nouveau(m, Arc::default(), &d, 160).unwrap();
        coffre::connexion_commence(&d);
        let t = std::time::Instant::now();
        drop(l);
        assert!(!coffre::connexion_finie(&d) && t.elapsed() < Duration::from_millis(900), "{:?}", t.elapsed());
        std::fs::remove_dir_all(&d).unwrap();
    }
    /// Une autre qualité : un lecteur neuf au titre suivant, et une pause qui sait reprendre.
    #[test]
    fn changer_de_qualite() {
        let d = dossier("qualite");
        essai(async {
            let (mut a, _nouvelles, _vers, _de) = atelier(&d);
            let s = Session::new(SessionConfig::default(), None);
            let rang = |a: &Atelier| a.lecteur.as_ref().map(|l| (l.rang, l.qualite));
            a.preparer(&s, false, Duration::ZERO);
            assert_eq!(rang(&a), Some((1, 160)));
            a.preparer(&s, false, Duration::ZERO);
            assert_eq!(rang(&a), Some((1, 160)), "le même lecteur sert encore");
            a.joue = true;
            a.faire(Demande::Qualite(320)).await;
            assert_eq!(rang(&a), Some((1, 160)), "le titre en cours continue");
            a.preparer(&s, false, Duration::ZERO);
            assert_eq!(rang(&a), Some((2, 320)));
            a.lecteur.as_mut().unwrap().suivi.ici = Some((9, 4, "spotify:track:x".into(), 61_000));
            a.joue = false;
            a.faire(Demande::Qualite(96)).await;
            assert!(a.lecteur.is_none());
            assert_eq!(a.reprise, Some((4, "spotify:track:x".into(), 61_000)), "« Lecture » reprend là");
            a.faire(Demande::Aller(70_000)).await;
            a.faire(Demande::Qualite(160)).await;
            a.faire(Demande::Pause(true)).await;
            assert_eq!(a.reprise.as_ref().map(|r| r.2), Some(70_000));
        });
        let _ = std::fs::remove_dir_all(&d);
    }
    /// La clé refusée : dit tout de suite, sans rien redemander. Un titre vraiment absent, ou une clé qui n'arrive pas, reste autre chose.
    #[test]
    fn la_cle_refusee() {
        let d = dossier("refus");
        let _ = log::set_logger(&Journal);
        log::set_max_level(log::LevelFilter::Error);
        essai(async {
            let (mut a, nouvelles, _vers, _de) = atelier(&d);
            let s = Session::new(SessionConfig::default(), None);
            a.preparer(&s, false, Duration::ZERO);
            let uri = "spotify:track:4uLU6hMCjMI75M1A2tKUQC";
            let echec = || PlayerEvent::Unavailable { play_request_id: 9, track_id: SpotifyUri::from_uri(uri).unwrap() };
            let rang = a.rang;
            let mut essayer = async |cible: &str, dit: &str| {
                REFUSEE.store(false, Relaxed);
                a.lecteur.as_mut().unwrap().suivi.ici = Some((9, 4, uri.into(), 0));
                a.lecteur.as_mut().unwrap().deuxieme = true;
                log::error!(target: cible, "{dit}");
                a.evenement(rang, echec()).await;
                tokio::task::yield_now().await;
                nouvelles.try_recv().ok().map(|n| match n { Nouvelle::Son(4, d) => d, _ => panic!() })
            };
            assert_eq!(essayer("librespot_core::audio_key", "error audio key 0 1").await, Some(Dit::Refus));
            assert_eq!(essayer("librespot_core::audio_key", "error audio key 0 2").await, Some(Dit::Refus));
            assert!(matches!(essayer("librespot_core::audio_key", "Audio key response timeout").await, Some(Dit::Coupe(_))));
            assert!(matches!(essayer("librespot_playback::player", "error audio key 0 1").await, Some(Dit::Coupe(_))));
        });
        let _ = std::fs::remove_dir_all(&d);
    }
    /// Pendant un fondu, le titre qui part se tait dès la pause.
    #[test]
    fn pause_pendant_un_fondu() {
        let d = dossier("fondu");
        essai(async {
            let (mut a, _nouvelles, _vers, _de) = atelier(&d);
            let s = Session::new(SessionConfig::default(), None);
            for d in [Demande::Pause(true), Demande::Arreter(Duration::ZERO)] {
                a.preparer(&s, false, Duration::ZERO);
                let v = a.lecteur.as_ref().unwrap().voix.clone();
                a.preparer(&s, false, Duration::from_secs(5));
                assert!(!v.ordres().arret, "il baisse doucement");
                a.faire(d).await;
                assert!(v.ordres().arret);
            }
        });
        let _ = std::fs::remove_dir_all(&d);
    }
    #[test]
    fn une_fiche_de_titre() {
        let x = Track { gid: Some(vec![1; 16]), name: Some("Été".into()), artist: vec![artiste(2, "Zoé"), artiste(3, "Max")], album: MessageField::some(album(4, "Bleu")), duration: Some(185_000), ..Default::default() };
        // Comme sur le réseau : écrite, puis relue.
        let x = Track::parse_from_bytes(&x.write_to_bytes().unwrap()).unwrap();
        let t = titre("spotify:track:x", &x);
        assert_eq!((&*t.nom, &*t.artistes, &*t.album, t.duree), ("Été", "Zoé, Max", "Bleu", 185_000));
        assert_eq!(&*t.pochette, format!("image:64={},300={},640={}", "ab".repeat(20), "cd".repeat(20), "ef".repeat(20)));
        assert_eq!(crate::images::adresse_spotify(t.pochette.strip_prefix("image:").unwrap(), 200).unwrap(), format!("https://i.scdn.co/image/{}", "cd".repeat(20)));
        assert!(t.artiste_uri.starts_with("spotify:artist:") && SpotifyUri::from_uri(&t.album_uri).is_ok());
        assert_eq!(titre("u", &Track::new()), Titre { uri: "u".into(), ..Default::default() }, "une fiche vide ne casse rien");
    }
    #[test]
    fn les_playlists_du_compte() {
        let fiche = |u: &str, n: &str, i: u8| (Item { uri: Some(u.into()), ..Default::default() }, MetaItem { attributes: MessageField::some(ListAttributes { name: Some(n.into()), picture: (i > 0).then(|| vec![i; 20]), ..Default::default() }), ..Default::default() });
        let (items, meta_items) = [fiche("spotify:start-group:1:Dossier", "", 0), fiche("spotify:playlist:37i9dQZF1DXcBWIGoYBM5M", "Matin", 0x11), fiche("spotify:end-group:1", "", 0), fiche("spotify:playlist:37i9dQZF1DXcBWIGoYBM5N", "Soir", 0), fiche("spotify:playlist:37i9dQZF1DXcBWIGoYBM5P", "", 0)].into_iter().unzip();
        let l = SelectedListContent { contents: MessageField::some(ListItems { pos: Some(0), truncated: Some(false), items, meta_items, ..Default::default() }), ..Default::default() };
        let v = lire_playlists(&SelectedListContent::parse_from_bytes(&l.write_to_bytes().unwrap()).unwrap());
        assert_eq!(v.iter().map(|c| (&*c.nom, &*c.pochette)).collect::<Vec<_>>(), [("Matin", &*format!("image:300={}", "11".repeat(20))), ("Soir", "")], "ni les dossiers, ni une playlist effacée");
        assert!(lire_playlists(&SelectedListContent::new()).is_empty());
    }
    #[test]
    fn un_artiste() {
        let top = |p: &str, n: u8| TopTracks { country: Some(p.into()), track: vec![Track { gid: Some(vec![n; 16]), ..Default::default() }], ..Default::default() };
        let a = Artist { top_track: vec![top("US", 1), top("FR", 2)], album_group: vec![AlbumGroup { album: vec![album(5, "A")], ..Default::default() }], ..Default::default() };
        assert_eq!(populaires(&a, "FR")[0].uri, adresse("track", &[2; 16]));
        assert_eq!(populaires(&a, "BE")[0].uri, adresse("track", &[1; 16]));
        assert!(populaires(&Artist::new(), "FR").is_empty());
        let c = carte_album(&a.album_group[0].album[0]);
        assert_eq!((&*c.nom, &*c.sous), ("A", "2019"));
    }
    #[test]
    fn autour_d_une_recherche() {
        let x = |n: u8, a: u8, b: u8| Titre { uri: adresse("track", &[n; 16]), nom: "T".into(), artistes: format!("Artiste {a}, Autre").into(), artiste_uri: adresse("artist", &[a; 16]), album: format!("Album {b}").into(), album_uri: adresse("album", &[b; 16]), ..Default::default() };
        let v = autour(&[x(1, 1, 1), x(2, 1, 1), x(3, 1, 2), x(4, 2, 3), x(5, 3, 4), x(6, 4, 5)]);
        assert_eq!(v.iter().map(|c| &*c.nom).collect::<Vec<_>>(), ["Artiste 1", "Artiste 2", "Artiste 3", "Album 1", "Album 2", "Album 3", "Album 4", "Album 5"]);
        assert!(autour(&[Titre::default()]).is_empty());
    }
    #[test]
    fn une_page_de_plus() {
        let p = lire_page(r#"{"next_page_url":"hm://suite","tracks":[{"uri":"spotify:track:4uLU6hMCjMI75M1A2tKUQC","uid":"1"},{"uri":"spotify:local:a:b:c:1"}],"nouveau":1}"#).unwrap();
        assert_eq!((p.tracks.len(), p.next_page_url()), (2, "hm://suite"));
        assert!(est_titre(p.tracks[0].uri()) && !est_titre(p.tracks[1].uri()));
        assert!(lire_page("pas du json").is_err());
        assert_eq!(lire_nom(br#"{"name":"Quelqu'un"}"#).as_deref(), Some("Quelqu'un"));
        assert_eq!(lire_nom(b"{}"), None);
    }
    #[test]
    fn refuse_en_clair() {
        assert!(refus("Permission denied { Login failed with reason: Bad credentials }").1, "le jeton est effacé");
        assert!(refus("Login failed with reason: Premium account required").1 && refus("Login failed with reason: Premium account required").0.contains("Premium"));
        assert!(!refus("n'importe quoi").1);
    }
    /// Le chemin du son, sans Spotify : ce que librespot écrit, ce qu'on jette quand on change d'endroit.
    #[test]
    fn le_puits() {
        let (r, voix) = (Arc::new(Reglage::default()), Voix::nouvelle(Duration::ZERO));
        r.muet.store(true, std::sync::atomic::Ordering::SeqCst);
        let sortie = Arc::new(Mutex::new(Sortie::nouvelle(44_100, r, voix.clone())));
        let mut p = Puits { sortie: sortie.clone(), tampon: vec![] };
        let mut c = Converter::new(None);
        let morceau = || AudioPacket::Samples(vec![0.1; 4410]);
        voix.dire(|o| o.pause = true);
        assert!(p.write(morceau(), &mut c).is_ok(), "une pause n'est pas une panne");
        voix.dire(|o| (o.pause, o.sourd, o.vider) = (false, true, true));
        assert!(p.write(morceau(), &mut c).is_ok() && p.stop().is_ok() && p.start().is_ok());
        assert!(!voix.ordres().sourd, "relancé : il écoute à nouveau");
        voix.dire(|o| o.arret = true);
        assert!(p.write(morceau(), &mut c).is_err() && p.stop().is_ok());
    }
    /// Sans jeton et sans clic, rien ne part sur Internet.
    #[test]
    fn rien_sans_demander() {
        let d = std::env::temp_dir().join(format!("opti-musique-lien-{}", std::process::id()));
        let (m, de) = Messager::nouveau(Default::default());
        let l = Lien::nouveau(m, Arc::default(), &d, 160).unwrap();
        l.dire(Demande::Connecter(false));
        assert!(matches!(de.recv_timeout(Duration::from_secs(5)), Ok(Nouvelle::Compte(Compte::Aucun))));
        l.dire(Demande::Jouer { numero: 7, uri: "spotify:track:4uLU6hMCjMI75M1A2tKUQC".into(), debut: 0, en_pause: false, fondu: Duration::ZERO });
        assert!(matches!(de.recv_timeout(Duration::from_secs(5)), Ok(Nouvelle::Son(7, Dit::Coupe(_)))));
        let t = std::time::Instant::now();
        drop(l);
        assert!(t.elapsed() < Duration::from_millis(900), "il se ferme vite");
        assert!(!d.exists(), "et ne laisse rien");
    }
    /// Demande Internet, sans compte (`--ignored`) : le réseau et la sécurité marchent, le moteur s'ouvre, un titre impossible à charger se dit, et tout se ferme.
    #[test]
    #[ignore]
    fn sans_compte_en_vrai() {
        let d = std::env::temp_dir().join(format!("opti-musique-reseau-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let (m, recu) = Messager::nouveau(Default::default());
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async {
            let s = Session::new(SessionConfig { tmp_dir: d.clone(), ..Default::default() }, None);
            let (hote, port) = timeout(Duration::from_secs(15), s.apresolver().resolve("accesspoint")).await.unwrap().unwrap();
            assert!(hote.ends_with(".spotify.com") && port > 0, "{hote}");
            let (vers, mut de) = unbounded_channel();
            let mut a = Atelier { session: Some(s), ..Atelier::nouveau(m, Arc::default(), &d, 160, vers.downgrade(), Voie::default(), Arc::default()) };
            a.jouer(5, "spotify:track:4uLU6hMCjMI75M1A2tKUQC".into(), 0, false, Duration::ZERO).await;
            let mut vus = 0;
            let r = timeout(Duration::from_secs(50), async {
                loop {
                    if let Ok(Some(Interne::Lecteur(n, e))) = timeout(Duration::from_millis(100), de.recv()).await {
                        vus += 1;
                        a.evenement(n, e).await;
                    }
                    // Sans compte, aucune fiche n'arrive : c'est la connexion qui est en cause.
                    if let Ok(Nouvelle::Son(n, Dit::Coupe(s))) = recu.try_recv() {
                        return (n, s);
                    }
                }
            }).await;
            eprintln!("{vus} nouvelles du moteur, {r:?}");
            assert_eq!(r.unwrap().0, 5);
            let l = a.lecteur.take().unwrap();
            l.voix.dire(|o| o.arret = true);
            timeout(Duration::from_secs(5), tokio::task::spawn_blocking(move || drop(l))).await.unwrap().unwrap();
        });
        let _ = std::fs::remove_dir_all(&d);
    }
}
