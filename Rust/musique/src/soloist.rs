//! Spotify Soloist, le moteur officiel de Spotify : un programme à part, obtenu par la personne (`obtenir.rs`). Il joue lui-même le son ; ici, on le lance, on lui dit quoi faire, et on écoute ce qu'il raconte.
//! On lui parle par une prise de ce PC seulement (`prise.rs`). Il s'arrête avec nous. Un seul fil, qui dort tant qu'il ne se passe rien.
use crate::appli::Nouvelle;
use crate::catalogue::{Mot, Titre};
use crate::langue::{t, tf};
use crate::lecteur::{Demande, Dit};
use crate::obtenir::{self, attendre, installer, tenir, Source, Version, PROGRAMME, SANS_FENETRE};
use crate::prise::{self, Prise};
use crate::travail::Messager;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::io::Write;
use std::os::windows::{io::AsRawHandle, process::CommandExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows::Win32::Foundation::{CloseHandle, HANDLE};

/// Le nom à choisir dans l'application Spotify.
pub const APPAREIL: &str = "Opti Monor";
/// En dessous, on prévient que cette version s'arrête bientôt.
pub const BIENTOT: i64 = 14;

/// La plus longue clé que Soloist accepte.
pub const MAX_CLE: usize = 4096;
/// La clé personnelle, le temps de la donner à Soloist. Elle ne s'écrit nulle part, et s'efface de la mémoire ensuite.
#[derive(Clone, PartialEq)]
pub struct Cle(Vec<u8>);
impl Cle {
    /// Ce que Soloist accepte : de 1 à 4096 signes simples, sans espace. Ceux du début et de la fin viennent du copier-coller.
    pub fn nouvelle(s: &[u8]) -> Option<Cle> {
        let s = s.trim_ascii();
        ((1..=MAX_CLE).contains(&s.len()) && s.iter().all(|c| c.is_ascii_graphic())).then(|| Cle(s.to_vec()))
    }
}
impl std::fmt::Debug for Cle {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("Cle(***)")
    }
}
impl Drop for Cle {
    fn drop(&mut self) {
        oublier(&mut self.0);
    }
}
/// Des zéros à la place, sans que le compilateur juge ça inutile.
pub fn oublier(o: &mut [u8]) {
    for c in o {
        unsafe { std::ptr::write_volatile(c, 0) };
    }
}

#[derive(Debug, PartialEq)]
pub enum Ordre {
    /// Les mêmes demandes qu'à librespot.
    Lecture(Demande),
    Volume(u8),
    /// Vrai : le suivant. Pour ce qui a été choisi dans l'application Spotify : la suite est chez elle.
    Passer(bool),
    /// Ce qui a été choisi là-bas porte maintenant ce numéro.
    Suivre(u64, Mot),
    Telecharger,
    /// Une archive déjà téléchargée par la personne.
    Fichier(PathBuf),
    Cle(Cle),
    Demarrer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Panne {
    /// Le téléchargement, l'archive, la clé... : la phrase dit quoi.
    Autre,
    Signature,
    Expire,
    /// Il s'arrête sans cesse.
    Chute,
}
/// Où en est la mise en route.
#[derive(Clone, Debug, PartialEq)]
pub enum Etape {
    Absent,
    /// Ce qui est arrivé et ce qui est attendu, en Mo (0 : inconnu).
    Telecharge(u32, u32),
    SansCle,
    /// Prêt à être lancé.
    Repos,
    Demarre,
    /// Il attend d'être choisi dans l'application Spotify.
    Jumelage,
    Pret,
    Souci(Panne, String),
}
impl Etape {
    /// Il n'y a plus rien à régler.
    pub fn en_route(&self) -> bool {
        matches!(self, Etape::Repos | Etape::Demarre | Etape::Pret)
    }
}

fn racine(d: &Path) -> PathBuf {
    d.join("soloist")
}
fn chez(d: &Path, n: &str) -> PathBuf {
    racine(d).join(n)
}
/// Ce qui est déjà sur ce PC. Rien n'est lancé pour le savoir.
pub fn sur_place(d: &Path) -> (Etape, Option<Version>) {
    let p = chez(d, "programme");
    if !p.join(PROGRAMME).is_file() {
        return (Etape::Absent, None);
    }
    let v = Version::gardee(&p);
    if v.as_ref().and_then(|v| v.jours()).is_some_and(|j| j <= 0) {
        return (Etape::Souci(Panne::Expire, expire()), v);
    }
    (if cle_donnee(d) { Etape::Repos } else { Etape::SansCle }, v)
}
/// Dit avant que cette version s'arrête, `j` jours plus tôt.
pub fn fin_proche(j: i64) -> String {
    if j > 1 { tf("Cette version de Soloist s'arrêtera dans %1 jours : Spotify les limite toutes à 90 jours.", &[&j]) } else { t("Cette version de Soloist s'arrête demain : Spotify les limite toutes à 90 jours.").into() }
}
fn expire() -> String {
    t("Cette version de Soloist a expiré : Spotify les arrête toutes au bout de 90 jours. Prends la nouvelle pour continuer.").into()
}
/// Le programme est là, la clé est donnée, et il a déjà été choisi dans Spotify.
pub fn jalons(d: &Path) -> [bool; 3] {
    let p = chez(d, "programme").join(PROGRAMME).is_file();
    [p, p && cle_donnee(d), p && cle_donnee(d) && chez(d, "choisi.txt").exists()]
}
fn cle_donnee(d: &Path) -> bool {
    chez(d, "cle-donnee.txt").exists()
}
/// La clé et la connexion gardées par Soloist, et ce qu'il gardait des titres. Le programme reste.
pub fn effacer(d: &Path) -> Result<(), String> {
    let mut r = Ok(());
    for n in ["donnees", "cache"] {
        if let Err(e) = std::fs::remove_dir_all(chez(d, n)) {
            if e.kind() != std::io::ErrorKind::NotFound {
                r = Err(e.to_string());
            }
        }
    }
    for n in ["cle-donnee.txt", "choisi.txt"] {
        let _ = std::fs::remove_file(chez(d, n));
    }
    r
}
/// Un dossier que seule cette personne peut ouvrir : Soloist y garde sa clé et sa connexion.
fn dossier_prive(d: &Path) -> std::io::Result<()> {
    use windows::core::*;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::{Authorization::*, *};
    use windows::Win32::Storage::FileSystem::CreateDirectoryW;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    if d.is_dir() {
        return Ok(());
    }
    if let Some(p) = d.parent() {
        std::fs::create_dir_all(p)?;
    }
    let prive = || -> Result<()> {
        unsafe {
            let mut j = HANDLE::default();
            OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j)?;
            let (mut o, mut n) = ([0u64; 16], 0);
            let r = GetTokenInformation(j, TokenUser, Some(o.as_mut_ptr() as _), size_of_val(&o) as u32, &mut n);
            let _ = CloseHandle(j);
            r?;
            let mut s = PWSTR::null();
            ConvertSidToStringSidW((*(o.as_ptr() as *const TOKEN_USER)).User.Sid, &mut s)?;
            let regle = HSTRING::from(format!("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;{})", s.display()));
            LocalFree(Some(HLOCAL(s.0 as _)));
            let mut p = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&regle, SDDL_REVISION_1, &mut p, None)?;
            let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: p.0, bInheritHandle: false.into() };
            let r = CreateDirectoryW(&HSTRING::from(d.as_os_str()), Some(&a));
            LocalFree(Some(HLOCAL(p.0)));
            r
        }
    };
    prive().map_err(|e| std::io::Error::other(e.message()))
}

enum Recu {
    Ordre(Ordre),
    /// D'une prise, par son numéro. Rien : elle est fermée.
    Trame(u32, Option<String>),
    Progres(u32, u32),
    Paquet(Result<Version, obtenir::Rate>),
    Fin,
}
/// Ce qui change dans les essais : un faux Soloist n'est pas signé par Spotify.
#[derive(Clone, Copy)]
pub struct Moyens {
    pub controle: bool,
}
/// La porte entre la fenêtre et le fil de Soloist. La lâcher l'arrête.
pub struct Officiel {
    vers: Sender<Recu>,
    fini: Receiver<()>,
    arret: Arc<AtomicBool>,
}
impl Officiel {
    pub fn nouveau(m: Messager<Nouvelle>, donnees: &Path, volume: u8) -> Option<Officiel> {
        Self::avec(m, donnees, volume, Moyens { controle: !cfg!(feature = "faux-soloist") })
    }
    pub fn avec(m: Messager<Nouvelle>, donnees: &Path, volume: u8, moyens: Moyens) -> Option<Officiel> {
        let ((vers, de), (dit_fini, fini)) = (channel(), channel());
        let arret = Arc::new(AtomicBool::new(false));
        let a = Atelier::nouveau(m, donnees, volume, moyens, vers.clone(), arret.clone());
        std::thread::Builder::new().name("soloist".into()).spawn(move || {
            a.tourner(de);
            drop(dit_fini);
        }).ok()?;
        Some(Officiel { vers, fini, arret })
    }
    pub fn dire(&self, o: Ordre) {
        let _ = self.vers.send(Recu::Ordre(o));
    }
    /// Arrête le téléchargement en cours.
    pub fn annuler(&self) {
        self.arret.store(true, Relaxed);
    }
    /// Pour les essais de la fenêtre : personne au bout, et ce qui lui est demandé.
    #[cfg(test)]
    pub fn d_essai() -> (Officiel, impl FnMut() -> Vec<Ordre>) {
        let (vers, de) = channel();
        (Officiel { vers, fini: channel().1, arret: Arc::default() }, move || std::iter::from_fn(|| de.try_recv().ok()).filter_map(|r| if let Recu::Ordre(o) = r { Some(o) } else { None }).collect())
    }
}
impl Drop for Officiel {
    fn drop(&mut self) {
        self.arret.store(true, Relaxed);
        let _ = self.vers.send(Recu::Fin);
        let _ = self.fini.recv_timeout(Duration::from_millis(1500));
    }
}

/// Un groupe Windows à lui seul : même si notre programme est arrêté brutalement, Windows arrête Soloist avec lui.
struct Groupe(HANDLE);
unsafe impl Send for Groupe {}
impl Groupe {
    fn nouveau(e: &Child) -> windows::core::Result<Groupe> {
        use windows::Win32::System::JobObjects::*;
        unsafe {
            let g = Groupe(CreateJobObjectW(None, None)?);
            let mut l = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
            l.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(g.0, JobObjectExtendedLimitInformation, &l as *const _ as _, size_of_val(&l) as u32)?;
            AssignProcessToJobObject(g.0, HANDLE(e.as_raw_handle()))?;
            Ok(g)
        }
    }
}
impl Drop for Groupe {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
struct Marche {
    enfant: Child,
    prise: Option<Prise>,
    ne: Instant,
    _groupe: Groupe,
}
/// Ce qu'on lui a demandé de jouer.
struct Ici {
    numero: u64,
    uri: Mot,
    /// Le même titre peut avoir une autre adresse dans ce pays : celle que Soloist donne.
    vrai: Mot,
    /// Soloist a reçu la demande, puis il y est passé.
    accepte: bool,
    arrive: bool,
    /// Où commencer, ou reprendre.
    debut: u32,
    pause: bool,
    /// Il a perdu ce titre : à redemander en entier.
    a_refaire: bool,
    /// Choisi dans l'application Spotify : la suite est chez elle.
    ailleurs: bool,
    /// Il finit bientôt : le suivant a été demandé à la fenêtre.
    annonce: bool,
    duree: u32,
}
/// Où il en est, d'après lui.
#[derive(Default)]
struct La {
    titre: Titre,
    statut: String,
    /// Il répète, d'après un choix fait dans l'application Spotify.
    repete: bool,
}
impl La {
    fn joue(&self) -> bool {
        matches!(self.statut.as_str(), "playing" | "buffering")
    }
}

const MINUTE: Duration = Duration::from_secs(60);
/// Sans musique pendant ce temps, il est arrêté ; il repart tout seul au besoin.
const REPOS: Duration = Duration::from_secs(600);
/// Le titre suivant lui est donné un peu avant la fin, pour passer sans trou.
const AVANCE: u32 = 10_000;
/// Combien de fois il est relancé en cinq minutes, et après combien de secondes.
const RELANCES: [u64; 3] = [1, 3, 8];

struct Atelier {
    m: Messager<Nouvelle>,
    donnees: PathBuf,
    moyens: Moyens,
    vers: Sender<Recu>,
    arret: Arc<AtomicBool>,
    etape: Etape,
    version: Option<Version>,
    marche: Option<Marche>,
    tour: u32,
    connecte: bool,
    chutes: Vec<Instant>,
    telecharge: bool,

    ici: Option<Ici>,
    la: La,
    /// Position annoncée, quand, et à quelle vitesse elle avance.
    ancre: (u32, Instant, f64),
    /// L'écart entre son horloge et la nôtre, en millisecondes : le plus petit vu.
    ecart: Option<i64>,
    /// Le titre auquel il vient de passer tout seul, qu'on s'apprête à lui demander.
    enchaine: Option<Mot>,
    /// Ce qu'on a mis dans sa file, et qu'il n'a pas encore pris.
    en_file: VecDeque<Mot>,
    /// Le dernier choix fait ailleurs, déjà annoncé.
    annonce: Mot,
    /// Le dernier titre joué sous une autre adresse que celle demandée.
    alias: Option<(Mot, Mot)>,
    /// Notre dernier ordre : juste après, il raconte encore l'état d'avant.
    dernier: Instant,
    calme: Instant,
    volume: u8,
    volume_dit: Instant,
    volume_a_dire: bool,

    // Les réveils.
    appel: Option<Instant>,
    relance: Option<Instant>,
    choix: Option<Instant>,
    reponse: Option<Instant>,
    repos: Option<Instant>,
    verifier: Option<Instant>,
}

impl Atelier {
    fn nouveau(m: Messager<Nouvelle>, donnees: &Path, volume: u8, moyens: Moyens, vers: Sender<Recu>, arret: Arc<AtomicBool>) -> Atelier {
        let (etape, version) = sur_place(donnees);
        let n = Instant::now();
        Atelier {
            m, donnees: donnees.into(), moyens, vers, arret, etape, version, marche: None, tour: 0, connecte: false, chutes: vec![], telecharge: false,
            ici: None, la: La::default(), ancre: (0, n, 0.0), ecart: None, enchaine: None, en_file: VecDeque::new(), annonce: "".into(), alias: None, dernier: n, calme: n, volume, volume_dit: n, volume_a_dire: false,
            appel: None, relance: None, choix: None, reponse: None, repos: None, verifier: None,
        }
    }
    fn tourner(mut self, de: Receiver<Recu>) {
        // Un arrêt brutal a pu en laisser : des morceaux de titres, chiffrés par Spotify.
        let _ = std::fs::remove_dir_all(chez(&self.donnees, "cache"));
        loop {
            let r = match self.reveil() {
                Some(q) => de.recv_timeout(q.saturating_duration_since(Instant::now())),
                None => de.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match r {
                Ok(Recu::Fin) | Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {}
                Ok(Recu::Ordre(o)) => self.ordre(o),
                Ok(Recu::Trame(n, s)) if n == self.tour => match s {
                    Some(s) => self.trame(&s),
                    None => self.coupee(),
                },
                Ok(Recu::Trame(..)) => {}
                Ok(Recu::Progres(a, b)) => self.passer_a(Etape::Telecharge(a, b)),
                Ok(Recu::Paquet(r)) => self.paquet(r),
            }
            self.a_l_heure();
        }
        self.eteindre();
        let _ = std::fs::remove_dir_all(chez(&self.donnees, "cache"));
    }
    fn reveil(&self) -> Option<Instant> {
        let volume = self.volume_a_dire.then(|| self.volume_dit + Duration::from_millis(60));
        [self.appel, self.relance, self.choix, self.reponse, self.repos, self.verifier, volume, self.fin_proche()].into_iter().flatten().min()
    }
    fn a_l_heure(&mut self) {
        let n = Instant::now();
        let vient = |q: &mut Option<Instant>| q.take_if(|q| *q <= n).is_some();
        if vient(&mut self.appel) {
            self.appeler();
        }
        if vient(&mut self.relance) {
            self.demarrer();
        }
        if vient(&mut self.choix) {
            // Déjà choisi une fois, mais la connexion gardée n'est pas revenue.
            self.jumelage();
        }
        if vient(&mut self.verifier) {
            self.commander("get_state");
        }
        if vient(&mut self.reponse) {
            self.couper(t("Spotify ne répond pas."));
        }
        if vient(&mut self.repos) {
            self.retenir();
            self.eteindre();
            self.passer_a(Etape::Repos);
        }
        if self.volume_a_dire && self.volume_dit + Duration::from_millis(60) <= n {
            self.dire_volume();
        }
        if self.fin_proche().is_some_and(|q| q <= n) {
            if let Some(i) = &mut self.ici {
                i.annonce = true;
                self.m.dire(Nouvelle::Bientot(i.numero));
            }
        }
    }
    fn passer_a(&mut self, e: Etape) {
        self.etape = e.clone();
        self.m.dire(Nouvelle::Soloist(e, self.version.clone()));
    }

    // ---------------------------------------------------------------- Le programme ------
    /// Prêt à lancer Soloist : contrôlé, et tenu pour que personne ne le change entre-temps.
    fn commande(&self) -> Result<(Command, std::fs::File), (Panne, String)> {
        let f = chez(&self.donnees, "programme").join(PROGRAMME);
        let tenu = tenir(&f).map_err(|e| (Panne::Autre, tf("Soloist ne peut pas être ouvert : %1", &[&e])))?;
        if self.moyens.controle && !obtenir::de_spotify(&tenu, &f, false) {
            return Err((Panne::Signature, t("Ce programme n'est pas signé par Spotify : il n'a pas été lancé.").into()));
        }
        dossier_prive(&chez(&self.donnees, "donnees")).map_err(|e| (Panne::Autre, e.to_string()))?;
        let mut c = Command::new(&f);
        c.creation_flags(SANS_FENETRE).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        Ok((c, tenu))
    }
    fn demarrer(&mut self) {
        self.relance = None;
        if self.marche.is_some() || self.telecharge {
            return;
        }
        let (e, v) = sur_place(&self.donnees);
        self.version = v;
        if e != Etape::Repos {
            let s = if let Etape::Souci(_, s) = &e { s.clone() } else { t("Soloist n'est pas encore prêt : termine sa mise en route.").into() };
            self.passer_a(e);
            return self.couper(&s);
        }
        self.passer_a(Etape::Demarre);
        let d = chez(&self.donnees, "donnees");
        // Laissés par un arrêt brutal, ils mèneraient à une autre prise.
        for n in ["ws.port", "ws.addr"] {
            let _ = std::fs::remove_file(d.join(n));
        }
        let r = self.commande().and_then(|(mut c, _tenu)| {
            c.arg("-n").arg(APPAREIL).arg("-D").arg(&d).arg("-C").arg(chez(&self.donnees, "cache")).args(["-z", "200", "-w", "127.0.0.1:0", "-i"]).arg(self.volume.to_string());
            let mut enfant = c.spawn().map_err(|e| (Panne::Autre, tf("Soloist n'a pas pu démarrer : %1", &[&e])))?;
            match Groupe::nouveau(&enfant) {
                Ok(g) => Ok(Marche { enfant, prise: None, ne: Instant::now(), _groupe: g }),
                // Sans ce groupe, il pourrait nous survivre : autant ne pas le garder.
                Err(e) => {
                    let _ = enfant.kill();
                    Err((Panne::Autre, tf("Soloist n'a pas pu démarrer : %1", &[&e.message()])))
                }
            }
        });
        match r {
            Ok(m) => {
                self.marche = Some(m);
                self.appel = Some(Instant::now() + Duration::from_millis(60));
            }
            Err((p, s)) => self.panne(p, s),
        }
    }
    fn panne(&mut self, p: Panne, s: String) {
        self.passer_a(Etape::Souci(p, s.clone()));
        self.couper(&s);
    }
    /// Il écrit le numéro de sa prise quand elle est prête.
    fn appeler(&mut self) {
        let Some(m) = &mut self.marche else { return };
        if let Ok(Some(_)) = m.enfant.try_wait() {
            return self.coupee();
        }
        let port = std::fs::read_to_string(chez(&self.donnees, "donnees").join("ws.port")).ok().and_then(|s| s.trim().parse::<u16>().ok()).filter(|p| *p > 0);
        if let Some((p, mut e)) = port.and_then(|p| prise::ouvrir(p).ok()) {
            m.prise = Some(p);
            self.tour += 1;
            let (n, vers) = (self.tour, self.vers.clone());
            std::thread::spawn(move || {
                while let Ok(s) = e.suivant() {
                    if vers.send(Recu::Trame(n, Some(s))).is_err() {
                        return;
                    }
                }
                let _ = vers.send(Recu::Trame(n, None));
            });
            // Il retrouve sa connexion en quelques secondes. La première fois, il faut le choisir dans Spotify.
            self.choix = Some(Instant::now() + if chez(&self.donnees, "choisi.txt").exists() { Duration::from_secs(8) } else { Duration::from_millis(400) });
        } else if m.ne.elapsed() < Duration::from_secs(20) {
            self.appel = Some(Instant::now() + Duration::from_millis(120));
        } else {
            self.coupee();
        }
    }
    fn envoyer(&mut self, v: Value) {
        let Some(p) = self.marche.as_mut().and_then(|m| m.prise.as_mut()) else { return };
        // Si elle est cassée, le fil qui écoute le dira.
        let _ = p.dire(&v.to_string());
    }
    fn commander(&mut self, c: &str) {
        self.envoyer(json!({"type": "command", "command": c}));
    }
    /// L'arrête, s'il tourne. Rend son code de sortie s'il était déjà parti.
    fn eteindre(&mut self) -> Option<i32> {
        (self.appel, self.relance, self.choix, self.reponse, self.repos, self.verifier) = (None, None, None, None, None, None);
        self.tour += 1;
        let mut m = self.marche.take()?;
        let mut parti = m.enfant.try_wait().ok().flatten();
        if parti.is_none() {
            if self.connecte {
                // Les autres appareils voient ainsi qu'il s'en va. Il n'a pas d'ordre pour se fermer : Windows s'en charge.
                for c in ["pause", "deactivate"] {
                    let _ = m.prise.as_mut().map(|p| p.dire(&json!({"type": "command", "command": c}).to_string()));
                }
                std::thread::sleep(Duration::from_millis(150));
                parti = m.enfant.try_wait().ok().flatten();
            }
            let _ = m.enfant.kill();
            let _ = m.enfant.wait();
        }
        (self.connecte, self.la, self.ecart, self.enchaine) = (false, La::default(), None, None);
        self.en_file.clear();
        self.annonce = "".into();
        parti.map(|s| s.code().unwrap_or(-1))
    }
    /// Où il en était, pour y revenir.
    fn retenir(&mut self) {
        let p = self.position();
        if let Some(i) = &mut self.ici {
            if i.arrive {
                i.debut = p;
            }
            (i.arrive, i.accepte, i.a_refaire) = (false, false, true);
        }
        self.ancre = (p, Instant::now(), 0.0);
    }
    /// Il est parti, ou sa prise s'est fermée, sans qu'on le demande.
    fn coupee(&mut self) {
        // La prise se ferme juste avant lui.
        let code = self.marche.as_mut().and_then(|m| attendre(&mut m.enfant, Duration::from_millis(700)));
        let etait_pret = self.connecte;
        self.retenir();
        self.eteindre();
        if code == Some(10) {
            return self.panne(Panne::Expire, expire());
        }
        self.chutes.retain(|c| c.elapsed() < MINUTE * 5);
        self.chutes.push(Instant::now());
        let Some(s) = RELANCES.get(self.chutes.len() - 1) else {
            return self.panne(Panne::Chute, if etait_pret { t("Soloist s'arrête sans cesse sur ce PC. Réessaie plus tard, ou prends l'autre moteur.") } else { t("Soloist ne reste pas ouvert. Vérifie ta clé, ou crée-en une nouvelle sur le site de Spotify.") }.into());
        };
        if let Some(i) = self.ici.as_ref().filter(|i| !i.pause) {
            self.m.dire(Nouvelle::Son(i.numero, Dit::Attend(i.debut)));
        }
        self.passer_a(Etape::Demarre);
        self.relance = Some(Instant::now() + Duration::from_secs(*s));
    }
    fn jumelage(&mut self) {
        self.choix = None;
        self.passer_a(Etape::Jumelage);
        self.compter_le_repos();
        self.couper(t("Choisis « Opti Monor » dans l'application Spotify, puis relance ce titre."));
    }

    // --------------------------------------------------------------- La mise en route ------
    fn telecharger(&mut self, s: Source) {
        if std::mem::replace(&mut self.telecharge, true) {
            return;
        }
        self.arret.store(false, Relaxed);
        self.passer_a(Etape::Telecharge(0, 0));
        let (d, vers, arret, controle) = (chez(&self.donnees, "neuf"), self.vers.clone(), self.arret.clone(), self.moyens.controle);
        std::thread::spawn(move || {
            let p = vers.clone();
            let r = installer(s, &d, controle, &arret, &move |a, b| drop(p.send(Recu::Progres(a, b))));
            if r.is_err() {
                let _ = std::fs::remove_dir_all(&d);
            }
            let _ = vers.send(Recu::Paquet(r));
        });
    }
    /// Le nouveau est là, contrôlé : il prend la place de l'ancien.
    fn paquet(&mut self, r: Result<Version, obtenir::Rate>) {
        self.telecharge = false;
        let nouvelle = match r {
            Ok(v) => v,
            Err((signature, s)) => {
                // Une phrase vide : c'est la personne qui a arrêté.
                let arrete = s.is_empty();
                if !arrete {
                    self.passer_a(Etape::Souci(if signature { Panne::Signature } else { Panne::Autre }, s));
                }
                // L'ancien marche encore : le titre en cours ne s'arrête pas pour ça.
                let e = if self.connecte { Etape::Pret } else { sur_place(&self.donnees).0 };
                if arrete || e.en_route() {
                    self.passer_a(e);
                }
                return;
            }
        };
        let tournait = self.marche.is_some() || self.ici.as_ref().is_some_and(|i| !i.pause);
        self.retenir();
        self.eteindre();
        let (p, vieux, neuf) = (chez(&self.donnees, "programme"), chez(&self.donnees, "ancien"), chez(&self.donnees, "neuf"));
        let _ = std::fs::remove_dir_all(&vieux);
        // L'antivirus regarde souvent un fichier tout neuf : il le tient un instant.
        let patiemment = |a: &Path, b: &Path| (0..40).any(|n| {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(100));
            }
            std::fs::rename(a, b).is_ok()
        });
        let bon = (!p.exists() || patiemment(&p, &vieux)) && patiemment(&neuf, &p);
        if !bon {
            let _ = std::fs::rename(&vieux, &p);
            return self.panne(Panne::Autre, t("Soloist n'a pas pu être rangé : un autre programme le tient. Réessaie.").into());
        }
        let _ = std::fs::remove_dir_all(&vieux);
        self.version = Some(nouvelle);
        self.chutes.clear();
        self.passer_a(sur_place(&self.donnees).0);
        if tournait && self.etape == Etape::Repos {
            self.demarrer();
        }
    }
    fn donner_cle(&mut self, c: Cle) {
        self.retenir();
        self.eteindre();
        let r = self.commande().and_then(|(mut k, _tenu)| {
            let rate = |e: std::io::Error| (Panne::Autre, tf("Soloist n'a pas pu démarrer : %1", &[&e]));
            // Seulement par son entrée : jamais dans la ligne de commande, que les autres programmes peuvent lire.
            let mut e = k.arg("setup-api-key").arg("-D").arg(chez(&self.donnees, "donnees")).stdin(Stdio::piped()).spawn().map_err(rate)?;
            if let Some(mut s) = e.stdin.take() {
                let _ = s.write_all(&c.0).and_then(|_| s.write_all(b"\n"));
            }
            match attendre(&mut e, Duration::from_secs(10)) {
                Some(0) => Ok(()),
                Some(10) => Err((Panne::Expire, expire())),
                _ => Err((Panne::Autre, t("Soloist n'a pas accepté cette clé. Recopie-la en entier depuis le site de Spotify.").into())),
            }
        });
        drop(c);
        match r {
            Ok(()) => {
                // Une autre clé peut être celle d'un autre compte : il faudra peut-être le choisir à nouveau.
                let _ = std::fs::write(chez(&self.donnees, "cle-donnee.txt"), "1");
                let _ = std::fs::remove_file(chez(&self.donnees, "choisi.txt"));
                self.chutes.clear();
                self.demarrer();
            }
            Err((p, s)) => self.panne(p, s),
        }
    }

    // ------------------------------------------------------------------- Les ordres ------
    fn ordre(&mut self, o: Ordre) {
        match o {
            Ordre::Telecharger => self.telecharger(Source::Spotify),
            Ordre::Fichier(f) => self.telecharger(Source::Fichier(f)),
            Ordre::Cle(c) => self.donner_cle(c),
            Ordre::Demarrer => {
                self.chutes.clear();
                self.demarrer();
            }
            Ordre::Volume(v) => (self.volume, self.volume_a_dire) = (v.min(100), true),
            Ordre::Passer(suivant) => {
                self.dernier = Instant::now();
                self.commander(if suivant { "skip_next" } else { "skip_prev" });
            }
            Ordre::Suivre(numero, uri) => {
                self.ici = Some(Ici { numero, vrai: uri.clone(), uri, accepte: true, arrive: true, debut: 0, pause: false, a_refaire: false, ailleurs: true, annonce: false, duree: 0 });
                self.regarder(0);
            }
            Ordre::Lecture(d) => self.lecture(d),
        }
        self.compter_le_repos();
    }
    fn dire_volume(&mut self) {
        (self.volume_a_dire, self.volume_dit) = (false, Instant::now());
        if self.connecte {
            let v = self.volume;
            self.envoyer(json!({"type": "command", "command": "set_volume", "volume": v}));
        }
    }
    fn compter_le_repos(&mut self) {
        let joue = self.ici.as_ref().is_some_and(|i| !i.pause) || self.la.joue();
        self.repos = ((self.connecte || self.etape == Etape::Jumelage) && !joue).then(|| self.repos.unwrap_or(Instant::now() + REPOS));
    }
    fn lecture(&mut self, d: Demande) {
        self.dernier = Instant::now();
        self.repos = None;
        match d {
            Demande::Jouer { numero, uri, debut, en_pause, .. } => {
                let la_deja = self.enchaine.take().is_some_and(|e| e == uri) && self.la.joue() && !en_pause;
                self.ici = Some(Ici { numero, vrai: self.la.titre.uri.clone(), uri, accepte: false, arrive: false, debut, pause: en_pause, a_refaire: en_pause, ailleurs: false, annonce: false, duree: 0 });
                self.reponse = None;
                if la_deja {
                    // Il y est passé tout seul, sans trou.
                    if let Some(i) = &mut self.ici {
                        (i.accepte, i.arrive) = (true, true);
                    }
                    self.regarder(0);
                } else if en_pause {
                    self.ancre = (debut, Instant::now(), 0.0);
                } else {
                    self.jouer();
                }
            }
            Demande::Preparer(u) => {
                // Un titre d'avant y est encore : le nouveau passerait après lui.
                if self.connecte && self.en_file.is_empty() {
                    self.envoyer(json!({"type": "command", "command": "add_to_queue", "uri": &*u}));
                    self.en_file.push_back(u);
                }
            }
            Demande::Pause(p) => {
                let ici = self.position();
                let Some(i) = &mut self.ici else { return };
                i.pause = p;
                match (p, i.arrive && !i.a_refaire && self.connecte) {
                    (true, arrive) => {
                        self.ancre = (ici, Instant::now(), 0.0);
                        if arrive {
                            self.commander("pause");
                        }
                    }
                    (false, true) => {
                        self.ancre.1 = Instant::now();
                        self.commander("play");
                    }
                    (false, false) => {
                        if i.arrive {
                            i.debut = ici;
                        }
                        self.jouer();
                    }
                }
            }
            Demande::Aller(ms) => {
                self.ancre = (ms, Instant::now(), self.ancre.2);
                let Some(i) = &mut self.ici else { return };
                i.debut = ms;
                if i.arrive && !i.a_refaire {
                    self.envoyer(json!({"type": "command", "command": "seek", "position_ms": ms}));
                }
            }
            Demande::Arreter(_) => {
                (self.ici, self.reponse) = (None, None);
                self.calme = Instant::now() + Duration::from_secs(3);
                self.annonce = "".into();
                if self.la.joue() {
                    self.commander("pause");
                }
            }
            _ => {}
        }
    }
    /// Demande le titre voulu, ou le garde pour quand Soloist sera prêt.
    fn jouer(&mut self) {
        if !self.connecte {
            return match self.etape {
                Etape::Demarre | Etape::Telecharge(..) => {}
                Etape::Jumelage => self.jumelage(),
                _ => self.demarrer(),
            };
        }
        let Some(i) = &mut self.ici else { return };
        (i.accepte, i.arrive, i.a_refaire, i.annonce) = (false, false, false, false);
        i.vrai = self.la.titre.uri.clone();
        let u = i.uri.clone();
        self.ancre = (i.debut, Instant::now(), 0.0);
        self.reponse = Some(Instant::now() + Duration::from_secs(12));
        // « Répéter » se décide ici : chez lui, le titre recommencerait sans fin.
        if std::mem::take(&mut self.la.repete) {
            for c in ["set_repeat_track", "set_repeat_context"] {
                self.envoyer(json!({"type": "command", "command": c, "enabled": false}));
            }
        }
        self.envoyer(json!({"type": "command", "command": "play", "uri": &*u}));
    }
    /// Le titre demandé s'arrête là, sans être en cause : « Lecture » y revient.
    fn couper(&mut self, raison: &str) {
        self.reponse = None;
        if let Some(i) = self.ici.take() {
            self.m.dire(Nouvelle::Son(i.numero, Dit::Coupe(raison.into())));
        }
    }

    // ------------------------------------------------------------- Ce qu'il raconte ------
    fn position(&self) -> u32 {
        let (ms, q, v) = self.ancre;
        let p = ms.saturating_add((q.elapsed().as_millis() as f64 * v) as u32);
        if self.la.titre.duree > 0 { p.min(self.la.titre.duree) } else { p }
    }
    /// Quand préparer le titre suivant.
    fn fin_proche(&self) -> Option<Instant> {
        let i = self.ici.as_ref().filter(|i| i.arrive && !i.annonce && !i.pause)?;
        let d = self.la.titre.duree;
        (d > 0 && self.ancre.2 > 0.0 && self.la.statut == "playing" && *i.vrai == *self.la.titre.uri).then(|| {
            let reste = d.saturating_sub(AVANCE).saturating_sub(self.ancre.0);
            self.ancre.1 + Duration::from_millis((reste as f64 / self.ancre.2) as u64)
        })
    }
    fn ancrer(&mut self, p: &Value) {
        let Some(ms) = p["position_ms"].as_u64() else { return };
        let v = p["speed"].as_f64().filter(|v| (0.0..=4.0).contains(v)).unwrap_or(0.0);
        let mut age = 0;
        if let Some(ts) = p["timestamp_ms"].as_i64().filter(|t| *t > 0) {
            // Son horloge n'est peut-être pas la nôtre : une nouvelle toute fraîche donne l'écart.
            let e = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64) - ts;
            let ecart = self.ecart.map_or(e, |x| x.min(e));
            self.ecart = Some(ecart);
            age = e - ecart;
        }
        let ms = ms.saturating_add((age as f64 * v) as u64).min(u32::MAX as u64) as u32;
        self.ancre = (ms, Instant::now(), v);
    }
    fn trame(&mut self, s: &str) {
        let Ok(v) = serde_json::from_str::<Value>(s) else { return };
        let avant = self.position();
        match v["type"].as_str().unwrap_or("") {
            "auth_state" => self.compte(v["logged_in"] == true),
            "playback_state" => {
                self.titre(&v["item"]);
                self.ancrer(&v["position"]);
                self.la.repete = v["options"]["repeat"].as_str().is_some_and(|r| r != "off");
                self.la.statut = v["status"].as_str().unwrap_or("").into();
                if let Some(q) = qualite(&v["audio_quality"]) {
                    self.m.dire(Nouvelle::Qualite(q));
                }
                self.actif(v["is_active"] != false);
                self.regarder(avant);
            }
            "track_changed" => {
                self.titre(&v["item"]);
                self.regarder(avant);
            }
            "playback_changed" => {
                self.la.statut = v["status"].as_str().unwrap_or("").into();
                if !self.la.joue() {
                    self.ancre = (avant, Instant::now(), 0.0);
                }
                self.regarder(avant);
            }
            "position_sync" => {
                self.ancrer(&v["position"]);
                self.regarder(avant);
            }
            "volume_changed" => {
                let n = v["volume"].as_u64().unwrap_or(0).min(100) as u8;
                // Changé dans l'application Spotify, et pas l'écho du nôtre.
                if !self.volume_a_dire && n != self.volume && self.volume_dit.elapsed() > Duration::from_millis(1500) {
                    self.volume = n;
                    self.m.dire(Nouvelle::Volume(n as f32 / 100.0));
                }
            }
            "device_changed" => self.actif(v["is_active"] != false),
            "command_result" if v["command"] == "play" => {
                if let Some(i) = &mut self.ici {
                    i.accepte = true;
                }
                self.regarder(avant);
            }
            "error" => self.erreur(v["message"].as_str().unwrap_or("")),
            _ => {}
        }
        self.compter_le_repos();
    }
    fn compte(&mut self, oui: bool) {
        if oui && !self.connecte {
            (self.connecte, self.choix) = (true, None);
            let _ = std::fs::write(chez(&self.donnees, "choisi.txt"), "1");
            self.passer_a(Etape::Pret);
            self.dire_volume();
            if self.ici.as_ref().is_some_and(|i| !i.pause) {
                self.jouer();
            }
        } else if !oui && self.connecte {
            self.connecte = false;
            self.retenir();
            self.jumelage();
        }
    }
    /// Un autre appareil a pris la musique : ici, c'est une pause.
    fn actif(&mut self, oui: bool) {
        if !oui && self.ici.as_ref().is_some_and(|i| i.arrive) && self.dernier.elapsed() > Duration::from_secs(2) {
            self.pause_d_ailleurs(true);
        }
    }
    fn pause_d_ailleurs(&mut self, a_refaire: bool) {
        let p = self.position();
        let Some(i) = &mut self.ici else { return };
        i.a_refaire |= a_refaire;
        i.debut = p;
        self.ancre = (p, Instant::now(), 0.0);
        if !std::mem::replace(&mut i.pause, true) {
            self.m.dire(Nouvelle::Son(i.numero, Dit::Pause(p)));
        }
    }
    fn titre(&mut self, v: &Value) {
        let x = lire_titre(v);
        if x.uri.is_empty() {
            return;
        }
        if x.uri != self.la.titre.uri {
            // Un autre titre commence : la position d'avant n'est pas la sienne.
            (self.ancre.0, self.ancre.1) = (0, Instant::now());
        }
        self.la.titre = x;
    }
    fn erreur(&mut self, s: &str) {
        if s.contains("requires authentication") {
            return self.compte(false);
        }
        // Il a refusé le titre demandé. Le reste (avancer, le volume...) n'est pas grave.
        if self.ici.as_ref().is_some_and(|i| !i.accepte && !i.arrive) && self.reponse.take().is_some() {
            if let Some(i) = self.ici.take() {
                self.m.dire(Nouvelle::Son(i.numero, Dit::Souci(t("Spotify ne le propose pas ici.").into())));
            }
        }
    }
    /// Compare ce qu'il fait à ce qu'on lui a demandé. `avant` : où il en était juste avant cette nouvelle.
    fn regarder(&mut self, avant: u32) {
        let (la, joue, ici) = (self.la.titre.uri.clone(), self.la.joue(), self.position());
        let recent = self.dernier.elapsed() < Duration::from_millis(1500);
        let Some(i) = &mut self.ici else {
            // On ne lui a rien demandé, ou plus rien : c'est un choix fait dans l'application Spotify.
            if self.la.statut == "playing" && Instant::now() > self.calme && self.annonce != la && !la.is_empty() {
                self.annonce = la;
                self.m.dire(Nouvelle::Ailleurs(self.la.titre.clone()));
            }
            return;
        };
        if !i.arrive {
            // `vrai` tient encore l'adresse d'avant la demande.
            let connu = self.alias.as_ref().is_some_and(|a| a.0 == i.uri && a.1 == la);
            let lui = i.accepte && !la.is_empty() && (la == i.uri || la != i.vrai || connu);
            if !lui || !(joue || self.la.statut == "paused") {
                return;
            }
            (i.arrive, i.vrai, i.duree) = (true, la.clone(), self.la.titre.duree);
            self.reponse = None;
            if la != i.uri {
                self.alias = Some((i.uri.clone(), la.clone()));
            }
            let (n, debut, pause) = (i.numero, i.debut, i.pause);
            // Sa fiche, si la fenêtre n'avait que l'adresse.
            self.m.dire(Nouvelle::Titres(vec![Titre { uri: i.uri.clone(), ..self.la.titre.clone() }]));
            if debut > 0 {
                self.ancre = (debut, Instant::now(), self.ancre.2);
                self.envoyer(json!({"type": "command", "command": "seek", "position_ms": debut}));
            }
            if pause {
                return self.commander("pause");
            }
            return self.m.dire(Nouvelle::Son(n, if self.la.statut == "playing" { Dit::Joue(debut.max(self.position())) } else { Dit::Attend(debut) }));
        }
        let (numero, meme) = (i.numero, la == i.vrai);
        let prevu = self.en_file.front() == Some(&la);
        // Le même encore une fois (« Répéter ») : il est revenu au début.
        let recommence = avant > ici.saturating_add(1000) && (prevu || (i.annonce && i.duree > 0 && avant + 1500 >= i.duree));
        if !meme || recommence {
            if (i.ailleurs && !prevu && !meme) || !(i.annonce || prevu || i.duree == 0) {
                (self.ici, self.annonce) = (None, la);
                return self.m.dire(Nouvelle::Ailleurs(self.la.titre.clone()));
            }
            // Passé tout seul au suivant : à la fin du titre, ou parce qu'on a appuyé sur « Suivant » dans l'application Spotify.
            self.ici = None;
            self.calme = Instant::now() + Duration::from_secs(3);
            // Autre chose que la suite prévue : il choisirait à notre place. On l'arrête en attendant la vraie suite.
            self.enchaine = self.en_file.pop_front().filter(|_| prevu);
            if !prevu {
                self.commander("pause");
            }
            return self.m.dire(Nouvelle::Son(numero, Dit::Fini));
        }
        let duree = self.la.titre.duree;
        i.duree = duree;
        match self.la.statut.as_str() {
            // Juste après un ordre, il raconte encore l'état d'avant : on lui redemandera.
            "playing" if i.pause && recent => self.verifier = Some(self.dernier + Duration::from_secs(2)),
            "playing" if std::mem::take(&mut i.pause) => {
                i.a_refaire = false;
                self.m.dire(Nouvelle::Son(numero, Dit::Reprend(ici)));
            }
            "playing" => self.m.dire(Nouvelle::Son(numero, Dit::Joue(ici))),
            "buffering" if !i.pause => self.m.dire(Nouvelle::Son(numero, Dit::Attend(ici))),
            "paused" | "idle" if !i.pause => {
                // Arrivé au bout sans rien après : il s'arrête, ou revient au début.
                let fini = duree > 0 && avant + 1200 >= duree;
                if fini && !i.ailleurs {
                    self.ici = None;
                    self.calme = Instant::now() + Duration::from_secs(3);
                    self.m.dire(Nouvelle::Son(numero, Dit::Fini));
                } else if !recent || fini {
                    let perdu = self.la.statut == "idle";
                    self.pause_d_ailleurs(perdu);
                } else {
                    self.verifier = Some(self.dernier + Duration::from_secs(2));
                }
            }
            _ => {}
        }
    }
}
fn mot(v: &Value) -> Mot {
    v.as_str().unwrap_or("").into()
}
/// Un titre, comme Soloist le décrit.
fn lire_titre(v: &Value) -> Titre {
    let d = &v["decorations"];
    let nom = |e: &Value| e["decorations"]["identity"]["name"].as_str().unwrap_or("").to_string();
    let album = &d["parent"]["entity"];
    let artistes: Vec<&Value> = d["creators"].as_array().into_iter().flatten().map(|c| &c["entity"]).collect();
    let noms: Vec<String> = artistes.iter().map(|a| nom(a)).filter(|n| !n.is_empty()).collect();
    // Les pochettes viennent du serveur d'images de Spotify, comme les autres : seule leur empreinte est gardée.
    let images: Vec<String> = d["visual_identity"]["cover"].as_array().into_iter().flatten().filter_map(|c| {
        let h = c["url"].as_str()?.strip_prefix("https://i.scdn.co/image/")?;
        let px = match c["size"].as_str()? { "small" => 64, "default" => 300, "large" => 640, _ => return None };
        (!h.is_empty() && h.bytes().all(|c| c.is_ascii_hexdigit())).then(|| format!("{px}={h}"))
    }).collect();
    Titre {
        uri: mot(&v["uri"]),
        nom: nom(v).as_str().into(),
        artistes: noms.join(", ").as_str().into(),
        artiste_uri: artistes.first().map(|a| mot(&a["uri"])).unwrap_or_default(),
        album: nom(album).as_str().into(),
        album_uri: if album["entity_type"] == "album" { mot(&album["uri"]) } else { "".into() },
        pochette: if images.is_empty() { "".into() } else { format!("image:{}", images.join(",")).as_str().into() },
        duree: d["playback"]["duration_ms"].as_u64().unwrap_or(0).min(u32::MAX as u64) as u32,
    }
}
fn qualite(v: &Value) -> Option<String> {
    let q = match v["tier"].as_str()? {
        "low" => t("légère"),
        "normal" => t("normale"),
        "high" => t("haute"),
        "very_high" => t("très haute"),
        "lossless" => return Some(match v["source_bit_depth"].as_u64() {
            Some(b) => tf("sans perte, %1 bits", &[&b]),
            None => t("sans perte").into(),
        }),
        _ => return None,
    };
    Some(q.into())
}

#[cfg(test)]
#[path = "soloist_essais.rs"]
mod essais;
