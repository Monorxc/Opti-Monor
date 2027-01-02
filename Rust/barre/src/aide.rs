//! L'aide : un second exemplaire de la barre, ouvert quelques secondes quand il faut parler à l'Explorateur (icônes, noms,
//! raccourcis épinglés, liste des applications, ouvrir un programme). Windows charge pour cela une soixantaine de bibliothèques
//! et ne les rend jamais : en les chargeant ailleurs, la barre reste petite. Sans l'aide, le même travail se fait ici.
//! Une question sans réponse au bout de dix secondes est abandonnée. Ouvrir un programme peut attendre bien plus longtemps, le temps que la
//! personne réponde à Windows : chaque ouverture a donc sa propre aide, et ne retient ni les icônes, ni l'ouverture suivante.
use crate::epingles;
use crate::fenetres::{self, Epingle};
use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::os::windows::io::AsRawHandle;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
use windows::Win32::System::Threading::{RegisterWaitForSingleObject, TerminateProcess, UnregisterWaitEx, INFINITE, WT_EXECUTEONLYONCE};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Largeur, hauteur, couleurs (BGRA prémultiplié).
pub type Dessin = Option<(u32, u32, Vec<u8>)>;

#[derive(Clone, Debug, PartialEq)]
pub enum Demande {
    /// L'icône et le nom d'un programme : son identité, son chemin.
    Programme(String, String),
    /// L'image d'un résultat de la recherche.
    Image(String),
    Epingles,
    /// Ceux du menu Démarrer de Windows.
    EpinglesMenu,
    Applications,
    Ouvrir(String),
    /// La fenêtre de Windows pour choisir un fichier de disposition : enregistrer ou ouvrir, le nom proposé, et le nom de cette sorte de fichier.
    Choisir(bool, String, String),
    /// Le raccourci qui rend la barre de Windows : où l'écrire, et son nom.
    Raccourci(String),
}
#[derive(Clone, Debug)]
pub enum Reponse {
    Programme(String, Dessin, String),
    Image(String, Dessin),
    Epingles(Vec<Epingle>),
    EpinglesMenu(Vec<Epingle>),
    /// Nom, puis ce qui l'ouvre.
    Applications(Vec<(String, String)>),
    Ouvert(String, bool),
    /// Le fichier choisi : pour enregistrer ou non, le nom proposé, où.
    Fichier(bool, String, std::path::PathBuf),
    Rien,
}

#[derive(Default)]
struct Boite {
    pretes: Mutex<(Vec<Reponse>, usize)>,
    arrivee: Condvar,
}

pub struct Aide {
    demandes: Sender<Demande>,
    boite: Arc<Boite>,
    prevenir: (isize, u32),
}
/// Pour chaque question, sauf ouvrir un programme.
const AU_PLUS: u32 = 10_000;

impl Aide {
    pub fn nouvelle(prevenir: isize, message: u32) -> Aide {
        let (demandes, recues) = channel();
        let boite: Arc<Boite> = Default::default();
        let b = boite.clone();
        let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || servir(recues, &b, prevenir, message));
        Aide { demandes, boite, prevenir: (prevenir, message) }
    }
    pub fn demander(&self, d: Demande) {
        if matches!(d, Demande::Ouvrir(_) | Demande::Choisir(..) | Demande::EpinglesMenu) {
            // Une seule fenêtre de choix à la fois.
            static CHOIX: AtomicBool = AtomicBool::new(false);
            let choix = matches!(d, Demande::Choisir(..));
            if choix && CHOIX.swap(true, Ordering::AcqRel) {
                return;
            }
            let (b, (f, m)) = (self.boite.clone(), self.prevenir);
            let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(move || {
                let r = match Ouverte::ouvrir() {
                    // Partie, une demande d'ouverture n'est jamais refaite : Windows poserait sa question deux fois.
                    Some(mut o) => o.demander(&d, INFINITE).unwrap_or(Reponse::Rien),
                    None if choix || d == Demande::EpinglesMenu => Reponse::Rien,
                    None => ici(&d),
                };
                if choix {
                    CHOIX.store(false, Ordering::Release);
                }
                b.pretes.lock().unwrap_or_else(|e| e.into_inner()).0.push(r);
                let _ = unsafe { PostMessageW(Some(HWND(f as _)), m, WPARAM(0), LPARAM(0)) };
            });
            return;
        }
        self.boite.pretes.lock().unwrap_or_else(|e| e.into_inner()).1 += 1;
        let _ = self.demandes.send(d);
    }
    pub fn recues(&self) -> Vec<Reponse> {
        std::mem::take(&mut self.boite.pretes.lock().unwrap_or_else(|e| e.into_inner()).0)
    }
    /// Attend que tout ce qui a été demandé soit là, pas plus longtemps que cela.
    pub fn attendre(&self, au_plus: Duration) {
        let g = self.boite.pretes.lock().unwrap_or_else(|e| e.into_inner());
        let _ = self.boite.arrivee.wait_timeout_while(g, au_plus, |p| p.1 > 0);
    }
}

struct Ouverte {
    enfant: Child,
    vers: Option<ChildStdin>,
    de: BufReader<ChildStdout>,
}
impl Ouverte {
    fn ouvrir() -> Option<Ouverte> {
        use std::os::windows::process::CommandExt;
        const SANS_FENETRE: u32 = 0x0800_0000;
        let mut enfant = Command::new(std::env::current_exe().ok()?).arg("--aide").stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).creation_flags(SANS_FENETRE).spawn().ok()?;
        let (vers, de) = (enfant.stdin.take(), BufReader::new(enfant.stdout.take()?));
        Some(Ouverte { enfant, vers, de })
    }
    /// Au bout de `ms`, l'aide est arrêtée : la lecture en cours échoue aussitôt.
    fn demander(&mut self, d: &Demande, ms: u32) -> Result<Reponse, Echec> {
        let garde = Limite::poser(&self.enfant, ms);
        let r = self.echanger(d);
        let trop_long = garde.is_some_and(|g| g.depassee());
        r.ok_or(if trop_long { Echec::TropLong } else { Echec::Perdue })
    }
    fn echanger(&mut self, d: &Demande) -> Option<Reponse> {
        self.vers.as_mut()?.write_all(ecrire(d).as_bytes()).ok()?;
        let mut n = [0u8; 4];
        self.de.read_exact(&mut n).ok()?;
        let mut o = vec![0u8; (u32::from_le_bytes(n) as usize).min(32 << 20)];
        self.de.read_exact(&mut o).ok()?;
        lire(d, &o)
    }
}
impl Drop for Ouverte {
    fn drop(&mut self) {
        // Plus de question : elle se ferme toute seule.
        self.vers = None;
        for _ in 0..40 {
            if !matches!(self.enfant.try_wait(), Ok(None)) {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        let _ = self.enfant.kill();
    }
}

#[derive(Debug, PartialEq)]
enum Echec {
    /// Elle ne répondait plus : poser la même question ici figerait ce fil à son tour.
    TropLong,
    Perdue,
}
/// Arrête l'aide si elle dépasse le temps donné, sans fil ni réveil de plus.
struct Limite {
    attente: HANDLE,
    etat: Box<(HANDLE, AtomicBool)>,
}
unsafe extern "system" fn depasser(etat: *mut core::ffi::c_void, temps_ecoule: bool) {
    if temps_ecoule {
        let e = &*(etat as *const (HANDLE, AtomicBool));
        e.1.store(true, Ordering::Release);
        let _ = TerminateProcess(e.0, 1);
    }
}
impl Limite {
    fn poser(enfant: &Child, ms: u32) -> Option<Limite> {
        if ms == INFINITE {
            return None;
        }
        let p = HANDLE(enfant.as_raw_handle() as _);
        let mut l = Limite { attente: HANDLE::default(), etat: Box::new((p, AtomicBool::new(false))) };
        unsafe { RegisterWaitForSingleObject(&mut l.attente, p, Some(depasser), Some(&*l.etat as *const _ as _), ms, WT_EXECUTEONLYONCE) }.ok()?;
        Some(l)
    }
    fn depassee(&self) -> bool {
        self.etat.1.load(Ordering::Acquire)
    }
}
impl Drop for Limite {
    fn drop(&mut self) {
        if !self.attente.is_invalid() {
            // Attend la fin de l'appel en cours avant de rendre ce qu'il lit.
            let _ = unsafe { UnregisterWaitEx(self.attente, Some(INVALID_HANDLE_VALUE)) };
        }
    }
}
/// Sans l'aide, sur le fil qui appelle.
fn ici(d: &Demande) -> Reponse {
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    lire(d, &repondre(d)).unwrap_or(Reponse::Rien)
}
/// La réponse quand il n'y en aura pas : le programme garde le nom de son fichier et une icône ordinaire.
fn sans_reponse(d: &Demande) -> Reponse {
    match d {
        Demande::Programme(cle, _) => Reponse::Programme(cle.clone(), None, String::new()),
        Demande::Image(q) => Reponse::Image(q.clone(), None),
        _ => Reponse::Rien,
    }
}

fn servir(recues: Receiver<Demande>, b: &Boite, prevenir: isize, message: u32) {
    let mut ouverte: Option<Ouverte> = None;
    let mut echecs = 0;
    loop {
        // Personne ne demande rien : l'aide se ferme, et ce fil dort sans jamais se réveiller.
        let d = if ouverte.is_some() {
            match recues.recv_timeout(Duration::from_millis(1500)) {
                Ok(d) => d,
                Err(RecvTimeoutError::Timeout) => {
                    ouverte = None;
                    continue;
                }
                Err(_) => return,
            }
        } else {
            match recues.recv() {
                Ok(d) => d,
                Err(_) => return,
            }
        };
        let mut r = None;
        if echecs < 3 {
            if ouverte.is_none() {
                ouverte = Ouverte::ouvrir();
            }
            match ouverte.as_mut().map_or(Err(Echec::Perdue), |o| o.demander(&d, AU_PLUS)) {
                Ok(x) => r = Some(x),
                Err(e) => {
                    ouverte = None;
                    if e == Echec::TropLong {
                        crate::noter("l'aide n'a pas répondu en dix secondes : question abandonnée");
                        r = Some(sans_reponse(&d));
                    } else {
                        echecs += 1;
                    }
                }
            }
        }
        let r = r.unwrap_or_else(|| ici(&d));
        {
            let mut p = b.pretes.lock().unwrap_or_else(|e| e.into_inner());
            p.0.push(r);
            p.1 = p.1.saturating_sub(1);
        }
        b.arrivee.notify_all();
        if unsafe { PostMessageW(Some(HWND(prevenir as _)), message, WPARAM(0), LPARAM(0)) }.is_err() {
            return;
        }
    }
}

// ------------------------------------------------------------- Ce qui s'échange ------

/// Une demande tient sur une ligne : aucun chemin de Windows ne contient de tabulation ni de retour à la ligne.
fn ecrire(d: &Demande) -> String {
    let net = |t: &str| t.replace(['\t', '\n', '\r'], " ");
    match d {
        Demande::Programme(cle, chemin) => format!("programme\t{}\t{}\n", net(cle), net(chemin)),
        Demande::Image(q) => format!("image\t{}\n", net(q)),
        Demande::Epingles => "epingles\n".into(),
        Demande::EpinglesMenu => "epingles-menu\n".into(),
        Demande::Applications => "applications\n".into(),
        Demande::Ouvrir(q) => format!("ouvrir\t{}\n", net(q)),
        Demande::Choisir(e, nom, sorte) => format!("choisir\t{}\t{}\t{}\n", *e as u8, net(nom), net(sorte)),
        Demande::Raccourci(q) => format!("raccourci\t{}\n", net(q)),
    }
}
fn comprendre(l: &str) -> Option<Demande> {
    let mut c = l.trim_end_matches(['\n', '\r']).split('\t');
    let quoi = c.next()?;
    let mut suite = || c.next().unwrap_or_default().to_string();
    Some(match quoi {
        "programme" => Demande::Programme(suite(), suite()),
        "image" => Demande::Image(suite()),
        "epingles" => Demande::Epingles,
        "epingles-menu" => Demande::EpinglesMenu,
        "applications" => Demande::Applications,
        "ouvrir" => Demande::Ouvrir(suite()),
        "choisir" => Demande::Choisir(suite() == "1", suite(), suite()),
        "raccourci" => Demande::Raccourci(suite()),
        _ => return None,
    })
}
fn dessin(d: Dessin) -> Vec<u8> {
    let (l, h, px) = d.unwrap_or_default();
    [l.to_le_bytes().as_slice(), &h.to_le_bytes(), &px].concat()
}
fn lire_dessin(o: &[u8]) -> Option<(Dessin, &[u8])> {
    let n = |a: usize| o.get(a..a + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let (l, h) = (n(0)?, n(4)?);
    let fin = 8 + (l as usize).checked_mul(h as usize)?.checked_mul(4)?;
    let px = o.get(8..fin)?;
    Some(((l > 0 && h > 0).then(|| (l, h, px.to_vec())), &o[fin..]))
}
/// Le travail lui-même, dans l'aide.
fn repondre(d: &Demande) -> Vec<u8> {
    let image = |cle: &str, chemin: &str| dessin(fenetres::icone(cle, chemin, 64));
    match d {
        Demande::Programme(cle, chemin) => [epingles::image_choisie(cle, chemin).map_or_else(|| image(cle, chemin), |i| image(&i, &i)), fenetres::nom(cle, chemin).into_bytes()].concat(),
        Demande::Image(q) => match q.strip_prefix("shell:AppsFolder\\") {
            Some(id) => image(id, ""),
            None => image(q, q),
        },
        Demande::Epingles => epingles::de_la_barre().iter().map(epingles::ligne).collect::<String>().into_bytes(),
        Demande::EpinglesMenu => epingles::du_menu().iter().map(epingles::ligne).collect::<String>().into_bytes(),
        Demande::Applications => crate::index::applications().iter().map(|(n, o)| format!("{n}\t{o}\n")).collect::<String>().into_bytes(),
        Demande::Ouvrir(q) => vec![crate::magasin::ouvrir_seule(q).unwrap_or_else(|| crate::dossier::ouvrir_tout(q)) as u8],
        Demande::Choisir(e, nom, sorte) => fenetres::choisir_fichier(*e, nom, sorte).map(String::into_bytes).unwrap_or_default(),
        Demande::Raccourci(q) => vec![fenetres::ecrire_raccourci(q).is_ok() as u8],
    }
}
fn lire(d: &Demande, o: &[u8]) -> Option<Reponse> {
    let texte = || String::from_utf8_lossy(o).into_owned();
    Some(match d {
        Demande::Programme(cle, _) => {
            let (i, reste) = lire_dessin(o)?;
            Reponse::Programme(cle.clone(), i, String::from_utf8_lossy(reste).into_owned())
        }
        Demande::Image(q) => Reponse::Image(q.clone(), lire_dessin(o)?.0),
        Demande::Epingles => Reponse::Epingles(texte().lines().filter_map(epingles::de_la_ligne).collect()),
        Demande::EpinglesMenu => Reponse::EpinglesMenu(texte().lines().filter_map(epingles::de_la_ligne).collect()),
        Demande::Applications => Reponse::Applications(texte().lines().filter_map(|l| l.split_once('\t')).map(|(n, o)| (n.into(), o.into())).collect()),
        Demande::Ouvrir(q) => Reponse::Ouvert(q.clone(), o.first() == Some(&1)),
        Demande::Choisir(e, nom, _) => if o.is_empty() { Reponse::Rien } else { Reponse::Fichier(*e, nom.clone(), texte().into()) },
        Demande::Raccourci(_) => Reponse::Rien,
    })
}

/// `--aide` : répond aux questions posées sur l'entrée, puis se ferme avec elle.
pub fn aider() {
    // Pour essayer la limite : une aide qui ne répond jamais.
    #[cfg(feature = "scenario")]
    if std::env::var_os("OPTI_AIDE_MUETTE").is_some() {
        std::thread::sleep(Duration::from_secs(3600));
    }
    let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
    let mut sortie = std::io::stdout().lock();
    let depart = Instant::now();
    for l in std::io::stdin().lock().lines() {
        let Some(d) = l.ok().and_then(|l| comprendre(&l)) else { return };
        let o = repondre(&d);
        if sortie.write_all(&(o.len() as u32).to_le_bytes()).and_then(|_| sortie.write_all(&o)).and_then(|_| sortie.flush()).is_err() || depart.elapsed() > Duration::from_secs(600) {
            return;
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour() {
        for d in [Demande::Programme("Brave".into(), r"C:\é b.exe".into()), Demande::Image(r"shell:AppsFolder\X!y".into()), Demande::Epingles, Demande::EpinglesMenu, Demande::Applications, Demande::Ouvrir("ms-settings:sound".into()), Demande::Raccourci(r"C:\x.lnk".into())] {
            assert_eq!(comprendre(&ecrire(&d)), Some(d));
        }
        assert_eq!(comprendre("n'importe quoi\n"), None);
        assert_eq!(ecrire(&Demande::Ouvrir("a\nouvrir\tb".into())).matches('\n').count(), 1, "un nom ne peut pas glisser une deuxième demande");
    }
    #[test]
    fn une_aide_muette_est_arretee() {
        // `cmd /c pause` attend une touche pour toujours et ne répond à rien.
        let mut enfant = Command::new("cmd").args(["/c", "pause >nul"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let _garde_ouvert = enfant.stdin.take();
        let de = BufReader::new(enfant.stdout.take().unwrap());
        let vers = None;
        let mut o = Ouverte { enfant, vers, de };
        let l = Limite::poser(&o.enfant, 300).unwrap();
        let d = Instant::now();
        let mut n = [0u8; 4];
        assert!(o.de.read_exact(&mut n).is_err() && d.elapsed() < Duration::from_secs(5));
        assert!(l.depassee(), "finie toute seule au bout de {:?} : {:?}", d.elapsed(), o.enfant.wait());
        drop(l);
        let l = Limite::poser(&o.enfant, 300).unwrap();
        std::thread::sleep(Duration::from_millis(500));
        assert!(!l.depassee(), "finie d'elle-même : ce n'est pas un dépassement");
        assert!(matches!(sans_reponse(&Demande::Programme("a".into(), "b".into())), Reponse::Programme(c, None, _) if c == "a"));
    }
    #[test]
    fn dessins() {
        let d: Dessin = Some((2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8]));
        let mut o = dessin(d.clone());
        o.extend("Nom é".bytes());
        let (lu, reste) = lire_dessin(&o).unwrap();
        assert_eq!((lu, reste), (d, "Nom é".as_bytes()));
        assert_eq!(lire_dessin(&dessin(None)).unwrap().0, None);
        assert!(lire_dessin(&[255; 12]).is_none(), "une taille folle ne fait pas réserver des gigaoctets");
    }
}
