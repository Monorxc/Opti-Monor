//! La batterie des appareils que Battery Hub sait lire (github.com/battery-hub/battery-hub, licence MIT).
//! Ses pilotes sont pris tels quels, réunis dans Pilotes.js, et exécutés par le moteur JavaScript de Windows. Ils ne voient que les fonctions données ici : ouvrir un appareil HID, lui parler, l'écouter. Ni fichiers, ni Internet, ni programmes.
//! Rien n'est chargé tant qu'aucun appareil connu n'est branché.
use crate::base::{lire_texte, mot, nombre, vrai};
use crate::hid::{self, Fiche, Fichier, Operation};
use crate::moteur::{Moteur, Rendu};
use crate::sources::Batterie;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Ce que les pilotes peuvent faire. Les essais le remplacent par de faux appareils.
pub trait Transport {
    /// `None` : refusé.
    fn ouvrir(&mut self, chemin: &str) -> Option<i32>;
    /// Vide si rien n'est arrivé, `None` si l'appareil est parti.
    fn lire(&mut self, canal: i32) -> Option<Vec<u8>>;
    fn ecrire(&mut self, canal: i32, octets: Vec<u8>) -> bool;
    fn lire_fonction(&mut self, canal: i32, numero: u8, taille: usize) -> Option<Vec<u8>>;
    fn ecrire_fonction(&mut self, canal: i32, octets: Vec<u8>) -> bool;
    fn lire_entree(&mut self, chemin: &str, numero: u8, taille: usize) -> Option<Vec<u8>>;
    fn ecrire_sortie(&mut self, chemin: &str, octets: Vec<u8>) -> bool;
    fn fermer(&mut self, canal: i32);
}

static GHUB: AtomicBool = AtomicBool::new(false);
/// Les appareils laissés à ces pilotes. Les autres ne sont même pas ouverts.
fn confie(chemin: &str) -> bool {
    let Some((v, p)) = hid::identifier(chemin) else { return false };
    if v == 0x3285 || v == 0x046D && GHUB.load(Relaxed) || crate::appareils::connu(v, p) {
        // Casques RIG et Nacon : rien ne leur est envoyé d'ici, le RIG 800 a sa propre lecture, sur accord (rig.rs). Logitech : G HUB les lit déjà. Les derniers sont lus par appareils.rs.
        return false;
    }
    v == 0x057E || !chemin.to_ascii_lowercase().contains("vid&") // en Bluetooth, Windows donne déjà le niveau, sauf pour les manettes Nintendo
}

// ----------------------------------------------------------------- Appareils HID ------

/// Les mêmes gestes que hidapi, la bibliothèque de Battery Hub : ses pilotes comptent sur sa façon de ranger les octets.
#[derive(Default)]
struct TransportHid {
    canaux: HashMap<i32, Canal>,
    numero: i32,
    /// Une partie déjà lue n'est pas rouverte : il suffit de voir qu'elle est toujours là.
    connus: Vec<Fiche>,
}
struct Canal {
    ecoute: Option<Operation>, // avant le fichier : elle doit finir avant qu'il se ferme
    fichier: Fichier,
    chemin: String,
    entree: usize,
    sortie: usize,
    fonction: usize,
}
fn ouvrir_canal(chemin: &str) -> Option<Canal> {
    if !confie(chemin) {
        return None;
    }
    // Souris et claviers : Windows se les réserve, mais leurs réglages restent lisibles sans droit d'accès.
    let fichier = Fichier::ouvrir(chemin, hid::LIRE_ECRIRE, true).or_else(|| Fichier::ouvrir(chemin, 0, true))?;
    let c = fichier.capacites()?;
    Some(Canal { ecoute: None, fichier, chemin: chemin.into(), entree: c.InputReportByteLength as usize, sortie: c.OutputReportByteLength as usize, fonction: c.FeatureReportByteLength as usize })
}
fn question(numero: u8, taille: usize) -> Option<Vec<u8>> {
    if !(1..=4096).contains(&taille) {
        return None;
    }
    let mut q = vec![0; taille];
    q[0] = numero;
    Some(q)
}
fn au_moins(mut o: Vec<u8>, n: usize) -> Vec<u8> {
    if o.len() < n {
        o.resize(n, 0);
    }
    o
}
impl TransportHid {
    fn lister(&mut self) -> Vec<Fiche> {
        let mut v = vec![];
        for c in hid::chemins().into_iter().filter(|c| confie(c)) {
            v.extend(self.connus.iter().find(|f| f.chemin == c).cloned().or_else(|| hid::fiche(&c)));
        }
        self.connus = v.clone();
        v
    }
    /// Quand le moteur s'arrête, plus personne ne fermera ce qu'il avait ouvert.
    fn tout_fermer(&mut self) {
        self.canaux.clear();
    }
}
/// Ce que les pilotes savent d'un appareil.
fn decrire(f: &Fiche) -> Value {
    let bas = f.chemin.to_ascii_lowercase();
    let partie = bas.split_once("&mi_").and_then(|(_, r)| i32::from_str_radix(r.get(..2)?, 16).ok()).unwrap_or(-1);
    json!({ "path": f.chemin, "vendorId": f.vendeur, "productId": f.produit, "usagePage": f.page, "usage": f.usage, "interface": partie, "product": f.nom, "manufacturer": f.fabricant, "serialNumber": f.serie, "contenant": hid::contenant(&f.chemin) })
}
impl Transport for TransportHid {
    fn ouvrir(&mut self, chemin: &str) -> Option<i32> {
        let c = ouvrir_canal(chemin)?;
        // Les pilotes laissent de côté, sans le fermer, un canal qui attendait encore une réponse. Ils n'en utilisent qu'un par appareil : l'ancien ne sert plus.
        self.canaux.retain(|_, x| x.chemin != chemin);
        unsafe { windows::Win32::Devices::HumanInterfaceDevice::HidD_SetNumInputBuffers(c.fichier.0, 64) };
        self.numero += 1;
        self.canaux.insert(self.numero, c);
        Some(self.numero)
    }
    fn lire(&mut self, canal: i32) -> Option<Vec<u8>> {
        let c = self.canaux.get_mut(&canal)?;
        if c.entree == 0 {
            return Some(vec![]);
        }
        if c.ecoute.is_none() {
            c.ecoute = Operation::neuve(&c.fichier, vec![0; c.entree]);
        }
        let e = c.ecoute.as_mut()?;
        if !e.ecouter() {
            return None;
        }
        match e.finir(Duration::ZERO) {
            Ok(n) => {
                let debut = (n > 0 && e.tampon[0] == 0) as usize; // sans numéro de message, hidapi ne donne pas le zéro du début
                Some(e.tampon[debut..n].to_vec())
            }
            Err(true) => Some(vec![]),
            Err(false) => None,
        }
    }
    fn ecrire(&mut self, canal: i32, octets: Vec<u8>) -> bool {
        self.canaux.get(&canal).is_some_and(|c| hid::ecrire(&c.fichier, au_moins(octets, c.sortie)))
    }
    fn lire_fonction(&mut self, canal: i32, numero: u8, taille: usize) -> Option<Vec<u8>> {
        let (mut o, mut n) = hid::commander(&self.canaux.get(&canal)?.fichier, hid::REGLAGE_LIRE, question(numero, taille)?, true)?;
        if o[0] == 0 {
            n += 1; // sans numéro de message, Windows ne compte pas le premier octet
        }
        o.truncate(n);
        Some(o)
    }
    fn ecrire_fonction(&mut self, canal: i32, octets: Vec<u8>) -> bool {
        self.canaux.get(&canal).is_some_and(|c| hid::commander(&c.fichier, hid::REGLAGE_ECRIRE, au_moins(octets, c.fonction), false).is_some())
    }
    fn lire_entree(&mut self, chemin: &str, numero: u8, taille: usize) -> Option<Vec<u8>> {
        let q = question(numero, taille)?;
        hid::commander(&ouvrir_canal(chemin)?.fichier, hid::ENTREE_LIRE, q, true).map(|r| r.0)
    }
    fn ecrire_sortie(&mut self, chemin: &str, octets: Vec<u8>) -> bool {
        ouvrir_canal(chemin).is_some_and(|c| hid::commander(&c.fichier, hid::SORTIE_ECRIRE, octets, false).is_some())
    }
    fn fermer(&mut self, canal: i32) {
        self.canaux.remove(&canal);
    }
}

// ----------------------------------------------------------------------- Lecture ------

/// Secondes entre deux lectures d'un même appareil, comme Battery Hub.
const RYTHME: Duration = Duration::from_secs(55);

struct Suivi {
    lancee: bool,
    demande: bool,
    /// Le premier tour est fini.
    premier: bool,
    lues: Vec<Batterie>,
}
static SUIVI: (Mutex<Suivi>, Condvar) = (Mutex::new(Suivi { lancee: false, demande: false, premier: false, lues: vec![] }), Condvar::new());
fn suivi() -> MutexGuard<'static, Suivi> {
    SUIVI.0.lock().unwrap_or_else(|e| e.into_inner())
}
/// Les derniers niveaux lus. Attend au plus `attente` la première lecture ; ensuite, elle se fait en arrière-plan.
pub fn lire(code: &Path, avec_ghub: bool, attente: Duration) -> Vec<Batterie> {
    GHUB.store(avec_ghub, Relaxed);
    if !code.is_file() {
        return vec![];
    }
    let mut s = suivi();
    if !s.lancee {
        s.lancee = true;
        let code = code.to_path_buf();
        std::thread::spawn(move || {
            if std::panic::catch_unwind(|| tourner(code)).is_err() {
                // Arrêté brusquement : la prochaine lecture le relance.
                *suivi() = Suivi { lancee: false, demande: false, premier: true, lues: vec![] };
                SUIVI.1.notify_all();
            }
        });
    }
    s.demande = true;
    SUIVI.1.notify_all();
    let s = SUIVI.1.wait_timeout_while(s, attente, |s| !s.premier).unwrap_or_else(|e| e.into_inner()).0;
    s.lues.iter().filter(|b| !(avec_ghub && b.logitech)).cloned().collect()
}
fn tourner(code: PathBuf) {
    let transport = Rc::new(RefCell::new(TransportHid::default()));
    let mut moteur: Option<Moteur> = None;
    let mut inconnus = None; // rien à lire parmi ces appareils-là : inutile de garder le moteur
    let mut dernier: Option<Instant> = None;
    loop {
        {
            let mut s = SUIVI.1.wait_while(suivi(), |s| !s.demande).unwrap_or_else(|e| e.into_inner());
            s.demande = false;
        }
        if dernier.is_some_and(|d| d.elapsed() < RYTHME) {
            continue;
        }
        dernier = Some(Instant::now());
        let fiches = transport.borrow_mut().lister();
        let branches: Vec<String> = fiches.iter().map(|f| f.chemin.clone()).collect();
        if branches.is_empty() || inconnus.as_ref() == Some(&branches) {
            suivi().lues.clear();
        } else {
            // L'application et les logos ne parlent pas à un appareil en même temps.
            let fait = crate::verrou::tour("OptiMonor.Pilotes", 4000, || {
                if moteur.is_none() {
                    moteur = Some(charger(&code, transport.clone())?);
                }
                let bruts = Value::Array(fiches.iter().map(decrire).collect());
                tour(moteur.as_ref().ok_or("sans moteur")?, &bruts, Duration::from_secs(25), |neuves| {
                    let mut s = suivi();
                    s.lues.retain(|a| !neuves.iter().any(|n| n.modele == a.modele)); // un appareil éteint garde sa dernière mesure, qui vieillit
                    s.lues.extend(neuves);
                })
            });
            match fait {
                Some(Ok((true, _))) => inconnus = None,
                Some(r) => {
                    // Aucun appareil reconnu, ou une lecture ratée : on repart de zéro la prochaine fois.
                    if r.is_ok() {
                        inconnus = Some(branches);
                    }
                    moteur = None;
                    transport.borrow_mut().tout_fermer();
                }
                None => {}
            }
        }
        suivi().premier = true;
        SUIVI.1.notify_all();
    }
}

fn charger<T: Transport + 'static>(code: &Path, t: Rc<RefCell<T>>) -> Result<Moteur, String> {
    let mut m = Moteur::neuf()?;
    let ou = |o: Option<Vec<u8>>| o.map_or(Rendu::Rien, Rendu::Octets);
    macro_rules! geste {
        (|$t:ident, $d:ident| $r:expr) => {{
            let t = t.clone();
            Box::new(move |$d: &crate::moteur::Donnes| {
                let mut $t = t.borrow_mut();
                $r
            })
        }};
    }
    m.donner(
        "natif",
        vec![
            ("ouvrir", geste!(|t, d| Rendu::Nombre(t.ouvrir(&d.texte(0)).unwrap_or(-1)))),
            ("lire", geste!(|t, d| ou(t.lire(d.nombre(0))))),
            ("ecrire", geste!(|t, d| Rendu::Oui(t.ecrire(d.nombre(0), d.octets(1))))),
            ("lireFonction", geste!(|t, d| ou(t.lire_fonction(d.nombre(0), d.nombre(1) as u8, d.nombre(2).max(0) as usize)))),
            ("ecrireFonction", geste!(|t, d| Rendu::Oui(t.ecrire_fonction(d.nombre(0), d.octets(1))))),
            ("lireEntree", geste!(|t, d| ou(t.lire_entree(&d.texte(0), d.nombre(1) as u8, d.nombre(2).max(0) as usize)))),
            ("ecrireSortie", geste!(|t, d| Rendu::Oui(t.ecrire_sortie(&d.texte(0), d.octets(1))))),
            ("fermer", geste!(|t, d| {
                t.fermer(d.nombre(0));
                Rendu::Rien
            })),
        ],
    )?;
    m.executer(&lire_texte(code, 0).ok_or("Pilotes.js illisible")?, "Pilotes.js")?;
    Ok(m)
}

/// Une lecture de tous les appareils. Rend si l'un d'eux au moins est reconnu, et ce qui n'a pas répondu.
fn tour(m: &Moteur, bruts: &Value, limite: Duration, mut publier: impl FnMut(Vec<Batterie>)) -> Result<(bool, String), String> {
    let fin = Instant::now() + limite;
    m.appeler("pilotes.commencer", &[&bruts.to_string()])?;
    let (mut publies, mut vides) = (0, 0);
    loop {
        let fini = m.appeler("pilotes.fini", &[])? == "true";
        let r: Value = serde_json::from_str(&m.appeler("pilotes.resultat", &[])?).map_err(|e| e.to_string())?;
        let lus = r["lus"].as_array().ok_or("réponse sans liste")?;
        if lus.len() > publies {
            let neuve = |l: &Value| Batterie { nom: mot(&l["nom"]), genre: mot(&l["genre"]), source: "Opti Monor", modele: mot(&l["modele"]), pourcent: nombre(&l["pourcent"]) as i32, charge: vrai(&l["charge"]), logitech: mot(&l["pilote"]).starts_with("hidpp"), ..Default::default() };
            publier(lus[publies..].iter().map(neuve).collect());
            publies = lus.len();
        }
        if fini {
            let notes: Vec<String> = r["notes"].as_array().into_iter().flatten().map(|n| format!("{} ({}) : {}", mot(&n["nom"]), mot(&n["pilote"]), mot(&n["erreur"]))).collect();
            return Ok((nombre(&r["reconnus"]) > 0.0, notes.join("\n") + &mot(&r["erreur"])));
        }
        if Instant::now() > fin {
            return Err("Lecture trop longue".into()); // un appareil bloqué : on repart de zéro la prochaine fois
        }
        let attente = m.appeler("avancer", &[])?.trim().parse::<f64>().map_err(|e| e.to_string())? as i64;
        if attente > 0 {
            std::thread::sleep(Duration::from_millis(attente.min(15) as u64));
        }
        // Plus rien de prévu : la suite vient d'être lancée, ou rien ne viendra plus.
        vides = if attente < 0 { vides + 1 } else { 0 };
        if vides > 3 {
            return Err("Lecture arrêtée en route".into());
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::VecDeque;

    fn octets(h: &str) -> Vec<u8> {
        let h: Vec<u8> = h.bytes().filter(|c| *c != b' ').collect();
        h.chunks_exact(2).map(|c| u8::from_str_radix(std::str::from_utf8(c).unwrap(), 16).unwrap()).collect()
    }
    /// Une question connue donne une réponse. Tout ce qui est envoyé est noté.
    #[derive(Default)]
    struct Faux {
        branches: Vec<Value>,
        envois: Vec<Vec<u8>>,
        ouverts: Vec<String>,
        /// Chemin, genre (S sortie, F fonction, E entrée), début de la question, réponse.
        reponses: Vec<(String, char, Vec<u8>, Vec<u8>)>,
        canaux: HashMap<i32, String>,
        arrives: HashMap<String, VecDeque<Vec<u8>>>,
        fonction: Option<Vec<u8>>,
        numero: i32,
    }
    impl Faux {
        fn brancher(mut self, chemin: &str, v: u16, p: u16, nom: &str, page: u16, usage: u16, partie: i32) -> Faux {
            self.branches.push(json!({ "path": chemin, "vendorId": v, "productId": p, "usagePage": page, "usage": usage, "interface": partie, "product": nom, "manufacturer": "", "serialNumber": "", "contenant": format!("0000000{}-1111-2222-3333-444444444444", chemin.len()) }));
            self.arrives.insert(chemin.into(), VecDeque::new());
            self
        }
        fn repondre(mut self, chemin: &str, genre: char, question: &str, reponse: &str) -> Faux {
            self.reponses.push((chemin.into(), genre, octets(question), octets(reponse)));
            self
        }
        fn chercher(&self, chemin: &str, genre: char, q: &[u8]) -> Option<Vec<u8>> {
            self.reponses.iter().find(|r| r.0 == chemin && r.1 == genre && q.starts_with(&r.2)).map(|r| r.3.clone())
        }
    }
    fn ajuster(mut o: Vec<u8>, t: usize) -> Vec<u8> {
        o.resize(t, 0);
        o
    }
    impl Transport for Faux {
        fn ouvrir(&mut self, c: &str) -> Option<i32> {
            self.ouverts.push(c.into());
            self.arrives.get(c)?;
            self.numero += 1;
            self.canaux.insert(self.numero, c.into());
            Some(self.numero)
        }
        fn lire(&mut self, n: i32) -> Option<Vec<u8>> {
            Some(self.arrives.get_mut(&self.canaux[&n])?.pop_front().unwrap_or_default())
        }
        fn ecrire(&mut self, n: i32, o: Vec<u8>) -> bool {
            let c = self.canaux[&n].clone();
            if let Some(r) = self.chercher(&c, 'S', &o) {
                self.arrives.get_mut(&c).unwrap().push_back(r);
            }
            self.envois.push(o);
            true
        }
        fn lire_fonction(&mut self, _: i32, _: u8, t: usize) -> Option<Vec<u8>> {
            self.fonction.clone().map(|f| ajuster(f, t))
        }
        fn ecrire_fonction(&mut self, n: i32, o: Vec<u8>) -> bool {
            self.fonction = self.chercher(&self.canaux[&n], 'F', &o);
            self.envois.push(o);
            true
        }
        fn lire_entree(&mut self, c: &str, id: u8, t: usize) -> Option<Vec<u8>> {
            self.chercher(c, 'E', &[id]).map(|r| ajuster(r, t))
        }
        fn ecrire_sortie(&mut self, _: &str, o: Vec<u8>) -> bool {
            self.envois.push(o);
            true
        }
        fn fermer(&mut self, n: i32) {
            self.canaux.remove(&n);
        }
    }
    fn code() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..\\..\\Application\\Lanceur\\Pilotes.js")
    }
    /// Une lecture complète, écrite sur une ligne : « Nom [genre] 78+ », puis ce qui n'a pas répondu.
    fn lecture(f: Faux) -> (String, Faux) {
        let bruts = Value::Array(f.branches.clone());
        let t = Rc::new(RefCell::new(f));
        let mut lus = vec![];
        let m = charger(&code(), t.clone()).unwrap();
        let (reconnu, notes) = tour(&m, &bruts, Duration::from_secs(15), |l| lus.extend(l)).unwrap();
        drop(m);
        lus.sort_by(|a: &Batterie, b| a.nom.cmp(&b.nom));
        let v: Vec<String> = lus.iter().map(|b| format!("{} [{}] {}{}{}", b.nom, b.genre, b.pourcent, if b.charge { "+" } else { "" }, if b.logitech { " L" } else { "" })).collect();
        let texte = format!("{}{}{}", if reconnu { "" } else { "rien " }, v.join(", "), if notes.is_empty() { String::new() } else { format!(" / {notes}") });
        (texte, Rc::try_unwrap(t).ok().expect("le moteur a tout rendu").into_inner())
    }
    #[test]
    fn jamais_ouverts() {
        assert!(!confie(r"\\?\hid#vid_3285&pid_0a75&mi_03#1") && !confie(r"\\?\hid#VID_3285&PID_0001#1"), "casque RIG, et tout ce qui porte sa marque");
        assert!(!confie(r"\\?\hid#vid_0951&pid_1718&mi_03&col02#8") && !confie(r"\\?\hid#vid_054c&pid_0df2#9"), "déjà lus : HyperX, manettes PlayStation");
        assert!(!confie(r"\\?\hid#{00001124}_vid&0002046d_pid&b023#1") && confie(r"\\?\hid#{00001124}_vid&0002057e_pid&2009#1"), "en Bluetooth, Windows donne le niveau, sauf pour Nintendo");
        assert!(confie(r"\\?\hid#vid_1532&pid_007b&mi_00#1"), "une souris Razer, elle, est confiée");
        let (t, f) = lecture(Faux::default().brancher("rig", 0x3285, 0x0a75, "RIG 800", 0xff1c, 0x92, 3).brancher("rig2", 0x3285, 0x0a75, "RIG 800", 0xff00, 1, 3));
        assert_eq!((t.as_str(), f.ouverts.len(), f.envois.len()), ("rien ", 0, 0), "même s'il arrivait jusqu'aux pilotes");
    }
    #[test]
    fn lectures() {
        let (t, f) = lecture(Faux::default().brancher("x", 0x1234, 1, "Clavier inconnu", 1, 6, 0));
        assert_eq!((t.as_str(), f.ouverts.len()), ("rien ", 0));
        let compx = || Faux::default().brancher("c", 0x3554, 0xf58a, "VXE R1 SE", 0xff02, 2, 1);
        let f = compx().repondre("c", 'S', "0803", "08 03 00 00 00 01 01 00 00 00 00 00 00 00 00 00 48").repondre("c", 'S', "0804", "08 04 00 00 00 02 4E 01 0F A0 00 00 00 00 00 00 00");
        assert_eq!(lecture(f).0, "VXE R1 SE [souris] 78+");
        let f = Faux::default().brancher("r", 0x1532, 0x007b, "Razer Viper Ultimate", 1, 2, 0).repondre("r", 'F', "00 00 FF 00 00 00 02 07 80", "00 02 FF 00 00 00 02 07 80 00 C8").repondre("r", 'F', "00 00 FF 00 00 00 02 07 84", "00 02 FF 00 00 00 02 07 84 00 01");
        assert_eq!(lecture(f).0, "Razer Viper Ultimate [souris] 78+");
        let arctis = |f: Faux, r: &str| f.brancher("ss", 0x1038, 0x2202, "SteelSeries Arctis Nova 7", 0xffc0, 1, 3).repondre("ss", 'S', "00 B0", r);
        assert_eq!(lecture(arctis(Faux::default(), "B0 00 03 03")).0, "SteelSeries Arctis Nova 7 [casque] 75");
        let f = Faux::default().brancher("m", 0x3329, 0x4b19, "Audeze Maxwell", 0xff13, 1, 3).repondre("m", 'E', "07", "07 09 00 05 5D 05 00 D6 0C 00 00 40");
        assert_eq!(lecture(f).0, "Audeze Maxwell [casque] 64");
        let mut f = Faux::default().brancher("g", 0x046d, 0xc54d, "USB Receiver", 0xff00, 2, 2);
        for (q, r) in [("11 01 00 0B 10 04", "11 01 00 0B 06 00 00"), ("11 01 06 1B", "11 01 06 1B 52 08 00 00"), ("11 01 00 0D 00 05", "11 01 00 0D 03 00 00"), ("11 01 03 0D", "11 01 03 0D 12 00 00"), ("11 01 03 1D 00", "11 01 03 1D 50 52 4F 20 58 20 53 55 50 45 52 4C 49 47 48 54"), ("11 01 03 1D 10", "11 01 03 1D 20 32 00 00"), ("11 01 03 2D", "11 01 03 2D 03 00")] {
            f = f.repondre("g", 'S', q, r);
        }
        assert_eq!(lecture(f).0, "PRO X SUPERLIGHT 2 [souris] 82 L", "son vrai nom, pas « USB Receiver »");
        let (t, _) = lecture(arctis(compx(), "B0 00 04 01"));
        assert!(t.starts_with("SteelSeries Arctis Nova 7 [casque] 100+ / VXE R1 SE (kysona) : "), "un appareil éteint ne cache pas les autres : {t}");
    }
    #[test]
    fn jamais_regler() {
        let (t, f) = lecture(Faux::default().brancher("k", 0x3554, 0xfa09, "AULA F99 Pro", 0xff02, 2, 1).repondre("k", 'S', "13 4A 01", "13 4A 01 00 02 5F 00 00 00 00 00 00 00 00 00 00 00 00 00 BF"));
        assert_eq!((t.as_str(), f.envois.iter().filter(|e| e.starts_with(&[0x13, 5])).count()), ("AULA F99 Pro [clavier] 95", 0), "la question seule, sans ouvrir de session");
        let (_, f) = lecture(Faux::default().brancher("h", 0x35bb, 0xa00b, "HECATE G5 Max", 0xff02, 2, 3).brancher("h2", 0x35bb, 0xa00b, "HECATE G5 Max", 0xff13, 1, 3));
        assert!(!f.envois.is_empty() && !f.envois.iter().any(|e| e[0] == 0xED), "pas de message à ses lumières");
        let (_, f) = lecture(Faux::default().brancher("p", 0x24ae, 0x1413, "RAPOO VT3", 0xff00, 2, 1).brancher("p2", 0x24ae, 0x1413, "RAPOO VT3", 0xff00, 0x0e, 1));
        assert!(f.ouverts.iter().any(|o| o == "p") && f.envois.is_empty(), "souris Rapoo : seulement écoutée");
        let mut f = Faux::default();
        for (i, (v, p, page, usage)) in [(0x3537, 0x1001, 0xff00, 1), (0x1532, 0x0550, 0xff00, 1), (0x3299, 0x2736, 0xff00, 1), (0x10f5, 0x5004, 0xff00, 1), (0x1915, 0x232a, 0xff00, 1), (0x1b1c, 0x1b50, 0xff42, 1), (0x047f, 0x02ee, 0xffa0, 3), (0x248a, 0xff30, 0xff00, 1)].into_iter().enumerate() {
            f = f.brancher(&format!("e{i}"), v, p, "Appareil écarté", page, usage, 1);
        }
        let (t, f) = lecture(f);
        assert_eq!((t.as_str(), f.ouverts.len()), ("rien ", 0), "ceux qu'il faudrait régler pour les lire : laissés tranquilles");
    }
    #[test]
    fn moteur_seul() {
        let m = Moteur::neuf().unwrap();
        m.executer("var o = { plus: function (a, b) { return a + '-' + b }, rate: function () { throw new Error('zut') } }; var n = 0; Promise.resolve().then(function () { n = 5 });", "essai").unwrap();
        assert_eq!(m.appeler("o.plus", &["é", "2"]).unwrap(), "é-2");
        assert_eq!(m.appeler("o.rate", &[]).unwrap_err(), "Error: zut");
        m.executer("function voir() { return n }", "essai").unwrap();
        assert_eq!(m.appeler("voir", &[]).unwrap(), "5", "les suites sont faites");
        assert!(m.executer("ceci n'est pas du code", "essai").is_err());
        assert_eq!(m.appeler("o.plus", &["a", "b"]).unwrap(), "a-b", "il sert encore après une erreur");
    }
}
