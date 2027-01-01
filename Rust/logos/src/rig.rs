//! La batterie du casque sans fil RIG 800 (récepteur USB 3285:0A75).
//! Son récepteur parle comme ceux de plusieurs casques Razer : le 24/12/2026, un vrai RIG a annoncé « allumé » et « éteint » avec exactement les mêmes octets.
//! Messages décrits par github.com/leag/razer-barracuda, github.com/nightdevx/barracuda-x-battery et github.com/Sapd/HeadsetControl :
//!   question   02 80 <longueur> <contrôle, 2 octets> puis 50 41 <groupe> <numéro> <contenu>
//!   réponse    02 <longueur> puis une ou plusieurs trames 50 49 <groupe> <numéro> <heure, 4 octets> <longueur, 2 octets> <contenu>
//!   accusé     une trame du groupe 01 : groupe de la question, 80 + son numéro, 00 si elle est acceptée
//! Le niveau lui-même n'a pas encore été vu sur un vrai RIG. Rien n'est donc demandé sans l'accord de la personne (« Rig » dans batteries.json, après un essai dans l'onglet Batteries).
//! Le récepteur est d'abord interrogé seul : s'il ne répond pas comme prévu, tout s'arrête là. Aucun réglage n'est changé.
use crate::base::{lire_json, maintenant, vrai};
use crate::hid::{self, Parler};
use crate::sources::Batterie;
use std::path::Path;
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

const RECEPTEUR: u8 = 0x0E;
const CASQUE: u8 = 0x08;
const MESURES: u8 = 0x06;
const ACCUSE: u8 = 0x01;
const LIEN: u8 = 0xE6;
const RELIE: u8 = 0xE3;
const RELAIS: u8 = 0xE1;
const NIVEAU: u8 = 0x21;
const CABLE: u8 = 0x2A;
const VOLTS: u8 = 0x31;

#[derive(Clone, Debug, PartialEq)]
pub struct Lecture {
    /// absent, occupe, muet (le récepteur ne répond pas comme prévu), eteint, sans (pas de niveau), lu
    pub etat: &'static str,
    pub pourcent: i32,
    pub tension: i32,
    pub charge: bool,
    /// Estimé d'après la tension.
    pub environ: bool,
}
impl Lecture {
    fn dire(etat: &'static str) -> Lecture {
        Lecture { etat, pourcent: 0, tension: 0, charge: false, environ: false }
    }
}

struct Rig<'a> {
    ligne: &'a mut dyn Parler,
    journal: &'a mut Vec<String>,
    chrono: Instant,
    numero: u8,
    controle: bool,
    retour: bool,
}

// ------------------------------------------------------------------------ Messages ------

/// CRC-16/XMODEM, avec les deux octets de contrôle à zéro.
fn controle(message: &[u8]) -> u16 {
    message.iter().fold(0u16, |c, o| (0..8).fold(c ^ (*o as u16) << 8, |c, _| if c & 0x8000 != 0 { c << 1 ^ 0x1021 } else { c << 1 }))
}
fn message(demande: &[u8], avec: bool) -> Vec<u8> {
    let mut m = vec![0u8; 64];
    m[..3].copy_from_slice(&[2, 0x80, demande.len() as u8]);
    m[5..5 + demande.len()].copy_from_slice(demande);
    if avec {
        let c = controle(&m);
        m[3..5].copy_from_slice(&c.to_le_bytes());
    }
    m
}
/// Un message peut porter plusieurs trames. Après la longueur annoncée, il reste des morceaux des messages d'avant.
fn trames(m: &[u8]) -> Vec<&[u8]> {
    let mut v = vec![];
    if m.len() < 2 || m[0] != 2 {
        return v;
    }
    let fin = (2 + m[1] as usize).min(m.len());
    let mut i = 2;
    while i + 10 <= fin {
        let suite = i + 10 + m[i + 8] as usize + 256 * m[i + 9] as usize;
        if m[i] != 0x50 || m[i + 1] != 0x49 || suite > fin {
            break;
        }
        v.push(&m[i..suite]);
        i = suite;
    }
    v
}
fn est_accuse(t: &[u8], groupe: u8, n: u8) -> bool {
    t.len() >= 13 && t[2] == ACCUSE && t[10] == groupe && t[11] == 0x80 | n
}

impl Rig<'_> {
    fn noter(&mut self, sens: &str, m: &[u8], n: usize) {
        let octets: Vec<String> = m[..n.min(m.len())].iter().map(|o| format!("{o:02X}")).collect();
        self.journal.push(format!("{:>6} ms {sens} {}", self.chrono.elapsed().as_millis(), octets.join(" ")));
    }
    /// La trame qui répond. Une question restée sans réponse est reposée : après un silence, le récepteur peut manquer la première.
    /// Au bout de 3,5 secondes, plus rien n'est reposé, sauf le retour à l'état normal : la fenêtre n'attend pas une lecture plus de 8 secondes.
    fn demander(&mut self, groupe: u8, contenu: &[u8], voulue: impl Fn(&[u8], u8) -> bool, essais: usize, attente: u64) -> Option<Vec<u8>> {
        for essai in 0..essais {
            if essai > 0 && !self.retour && self.chrono.elapsed() > Duration::from_millis(3500) {
                return None;
            }
            self.numero = self.numero % 127 + 1;
            let n = self.numero;
            let m = message(&[&[0x50, 0x41, groupe, n], contenu].concat(), self.controle);
            self.noter(">", &m, 5 + m[2] as usize);
            if !self.ligne.envoyer(&m) {
                self.journal.push("          non envoyé".into());
                return None;
            }
            let fin = Instant::now() + Duration::from_millis(attente);
            loop {
                let reste = fin.saturating_duration_since(Instant::now());
                let Some(recu) = Some(reste).filter(|r| !r.is_zero()).and_then(|r| self.ligne.recevoir(r)) else { break };
                self.noter("<", &recu, 2 + recu.get(1).copied().unwrap_or(0) as usize);
                if let Some(t) = trames(&recu).into_iter().find(|t| voulue(t, n)) {
                    return Some(t.to_vec());
                }
            }
        }
        None
    }

    // -------------------------------------------------------------------- Questions ------

    /// Au récepteur seul, qui répond lui-même. `None` : il ne connaît pas la question. Faux : casque éteint. Vrai : casque relié.
    fn demander_lien(&mut self) -> Option<bool> {
        // Selon les récepteurs, les deux octets de contrôle sont remplis ou laissés à zéro.
        for avec in [true, false] {
            self.controle = avec;
            for quoi in [LIEN, RELIE] {
                if let Some(t) = self.demander(RECEPTEUR, &[1, quoi], |x, _| x.len() >= 12 && x[2] == RECEPTEUR && x[10] == quoi, 2, 300) {
                    return Some(if quoi == LIEN { t[11] & 8 != 0 } else { t[11] == 1 });
                }
            }
        }
        None
    }
    /// Le récepteur transmet les questions au casque, ou revient à son état normal.
    fn relayer(&mut self, oui: bool) -> bool {
        self.demander(RECEPTEUR, &[2, RELAIS, oui as u8], |x, n| est_accuse(x, RECEPTEUR, n), 3, 300).is_some_and(|t| t[12] == 0)
    }
    fn demander_valeur(&mut self, quoi: u8) -> i32 {
        let voulue = |x: &[u8], _| x.len() >= 14 && x[2] == CASQUE && x[10] == quoi && (x[11] == 1 || x[11] == 2) && x[12] == 1;
        self.demander(CASQUE, &[3, quoi, 0, 0], voulue, 3, 600).map_or(-1, |t| t[13] as i32)
    }
    fn demander_tension(&mut self) -> i32 {
        let t = self.demander(MESURES, &[1, 0, VOLTS], |x, n| est_accuse(x, MESURES, n), 3, 500);
        let mv = t.filter(|t| t.len() >= 15 && t[12] == 0).map_or(0, |t| t[13] as i32 + 256 * t[14] as i32);
        if (2500..=4500).contains(&mv) { mv } else { 0 }
    }
    fn lire(&mut self) -> Lecture {
        while self.ligne.recevoir(Duration::ZERO).is_some() {} // ce qui attendait déjà
        match self.demander_lien() {
            None => return Lecture::dire("muet"),
            Some(false) => return Lecture::dire("eteint"),
            Some(true) => {}
        }
        let mut r = Lecture::dire("muet");
        let mesures = self.relayer(true).then(|| {
            let niveau = self.demander_valeur(NIVEAU);
            let cable = if niveau >= 0 { self.demander_valeur(CABLE) } else { -1 };
            r.tension = self.demander_tension();
            (niveau, cable)
        });
        // Quoi qu'il arrive, le récepteur est remis comme il était.
        self.retour = true;
        self.relayer(false);
        mesures.map_or(r.clone(), |(niveau, cable)| juger(r, niveau, cable))
    }
}
/// D'après la tension, en millivolts.
fn estimer(mv: i32) -> i32 {
    const PALIERS: [i32; 11] = [3300, 3680, 3740, 3780, 3810, 3840, 3890, 3945, 4000, 4075, 4150]; // 0, 10 ... 100 %
    if mv <= PALIERS[0] {
        return 0;
    }
    PALIERS.windows(2).position(|p| mv < p[1]).map_or(100, |i| i as i32 * 10 + (mv - PALIERS[i]) * 10 / (PALIERS[i + 1] - PALIERS[i]))
}
/// Un pourcentage que la tension contredit n'est pas cru : sur ce modèle, ce numéro voudrait dire autre chose. En charge, la tension monte et ne prouve rien.
fn juger(mut r: Lecture, niveau: i32, cable: i32) -> Lecture {
    r.charge = cable == 1 || cable == 2;
    let croyable = (0..=100).contains(&niveau) && (niveau > 0 || r.charge) && (r.tension == 0 || r.charge || (estimer(r.tension) - niveau).abs() <= 35);
    r.etat = if croyable || r.tension > 0 { "lu" } else { "sans" };
    r.environ = !croyable && r.tension > 0;
    r.pourcent = if croyable { niveau } else if r.environ { ((estimer(r.tension) + 5) / 10 * 10).max(5) } else { 0 };
    r
}

// ------------------------------------------------------------------ Le vrai casque ------

const SANS_NOM: &str = "Casque RIG";
fn de_la_marque(nom: &str) -> bool {
    nom.to_lowercase().starts_with("rig ")
}
/// Une mesure prise ici. Sans l'accord de la personne, l'ancienne n'est plus montrée non plus.
pub fn est_sienne(b: &Batterie) -> bool {
    b.genre == "casque" && b.source == "Opti Monor" && (b.nom == SANS_NOM || de_la_marque(&b.nom))
}
/// Rend aussi le nom que le récepteur se donne.
fn interroger(journal: &mut Vec<String>) -> (Lecture, String) {
    let sien = |v, p| v == 0x3285 && p == 0x0A75;
    let Some(h) = hid::chercher(sien).into_iter().find(|x| x.page == 0xFF00 && x.usage == 1 && x.entree == 64 && x.sortie == 64) else { return (Lecture::dire("absent"), SANS_NOM.into()) };
    let nom = if de_la_marque(&h.nom) { h.nom.clone() } else { SANS_NOM.into() };
    // L'application et les logos ne lui parlent pas en même temps.
    let r = crate::verrou::tour("OptiMonor.Rig", 1500, || {
        let mut l = h.converser(true)?;
        Some(Rig { ligne: &mut l, journal, chrono: Instant::now(), numero: 0, controle: true, retour: false }.lire())
    });
    (r.flatten().unwrap_or(Lecture::dire("occupe")), nom)
}

#[derive(Default)]
struct Suivi {
    en_cours: bool,
    /// En millisecondes depuis 1970.
    prochaine: i64,
    derniere: Option<Batterie>,
}
static SUIVI: (Mutex<Suivi>, Condvar) = (Mutex::new(Suivi { en_cours: false, prochaine: 0, derniere: None }), Condvar::new());
fn suivi() -> std::sync::MutexGuard<'static, Suivi> {
    SUIVI.0.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn permis(reglages: &Path) -> bool {
    lire_json(reglages).is_some_and(|v| vrai(&v["Rig"]))
}
/// La dernière mesure. La lecture se fait à côté, et on l'attend au plus `attente` : toutes les 4 minutes, ou chaque minute s'il est éteint.
pub fn batteries(reglages: &Path, attente: Duration) -> Vec<Batterie> {
    let mut s = suivi();
    if !permis(reglages) {
        s.derniere = None;
        s.prochaine = 0;
        return vec![];
    }
    if !s.en_cours && maintenant() >= s.prochaine {
        s.en_cours = true;
        std::thread::spawn(tour);
    }
    let s = SUIVI.1.wait_timeout_while(s, attente, |s| s.en_cours).unwrap_or_else(|e| e.into_inner()).0;
    s.derniere.iter().cloned().collect()
}
fn tour() {
    // Débranché pendant la lecture, ou une erreur : ce tour ne compte pas, mais il finit toujours.
    let lu = std::panic::catch_unwind(|| interroger(&mut vec![])).ok();
    let mut s = suivi();
    let mut minutes = 1;
    match lu {
        Some((r, _)) if r.etat == "occupe" => {} // déjà lu par l'autre programme : la dernière mesure reste
        Some((r, nom)) if r.etat == "lu" => {
            minutes = 4;
            s.derniere = Some(Batterie { nom, genre: "casque".into(), source: "Opti Monor", pourcent: r.pourcent, charge: r.charge, environ: r.environ, ..Default::default() });
        }
        _ => s.derniere = None,
    }
    s.prochaine = maintenant() + minutes * 60_000;
    s.en_cours = false;
    SUIVI.1.notify_all();
}
/// « Batteries.exe lire » s'arrête juste après : le récepteur ne doit pas être laissé au milieu d'une question.
pub fn finir() {
    let _ = SUIVI.1.wait_timeout_while(suivi(), Duration::from_secs(3), |s| s.en_cours);
}
/// « Batteries.exe rig » : un essai demandé par la personne. Tout ce qui est dit est gardé, pour comprendre s'il ne marche pas.
pub fn essayer(fichier: &Path) -> String {
    let mut journal = vec![];
    let (r, _) = interroger(&mut journal);
    let vrai = |b: bool| if b { "True" } else { "False" };
    let d = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let mut texte = format!("\u{feff}Essai de lecture de la batterie, casque RIG 3285:0A75, {:02}/{:02}/{:04} {:02}:{:02}\r\nRésultat : {}, {} %, charge {}, {} mV, estimé {}\r\n> question, < réponse\r\n\r\n", d.wDay, d.wMonth, d.wYear, d.wHour, d.wMinute, r.etat, r.pourcent, vrai(r.charge), r.tension, vrai(r.environ));
    for l in &journal {
        texte += l;
        texte += "\r\n";
    }
    let _ = std::fs::write(fichier, texte);
    format!("{}\t{}\t{}\t{}", r.etat, r.pourcent, r.charge as u8, r.environ as u8)
}

/// La batterie du casque RIG, avec un faux casque : aucun appareil branché n'est ouvert ni interrogé.
/// Les messages « vrais » ont été enregistrés sur un RIG 800 (allumé, éteint, volume) et sur des casques Razer qui parlent de la même façon.
#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::VecDeque;
    fn octets(h: &str) -> Vec<u8> {
        h.split(' ').map(|x| u8::from_str_radix(x, 16).unwrap()).collect()
    }
    fn hexa(o: &[u8]) -> String {
        o.iter().map(|x| format!("{x:02X}")).collect::<Vec<_>>().join(" ")
    }
    /// Un casque et son récepteur. Tout ce qui est envoyé est noté.
    #[derive(Clone)]
    struct Faux {
        envois: Vec<String>,
        muet: bool,
        eteint: bool,
        sans_controle: bool,
        perdu: bool,
        refus: bool,
        bavard: bool,
        sans_e6: bool,
        /// -1 et 0 : pas de réponse.
        pourcent: i32,
        cable: i32,
        tension: i32,
        relaye: bool,
        etranges: u32,
        arrives: VecDeque<Vec<u8>>,
        trame: u8,
        recus: u32,
    }
    impl Default for Faux {
        fn default() -> Self {
            Faux { envois: vec![], muet: false, eteint: false, sans_controle: false, perdu: false, refus: false, bavard: false, sans_e6: false, pourcent: -1, cable: -1, tension: 0, relaye: false, etranges: 0, arrives: VecDeque::new(), trame: 0, recus: 0 }
        }
    }
    impl Faux {
        fn repondre(&mut self, trames: &[&[u8]]) {
            // Après la longueur annoncée, un vieux message, avec un faux niveau de 7 %.
            let restes = octets("50 49 01 C0 AD 5D A5 00 03 00 11 B0 17 50 49 08 E6 F7 0E 2D 00 04 00 21 01 01 07 50 49 08 E6 F7");
            let mut m = vec![2u8, 0];
            for t in trames {
                m.extend([0x50, 0x49, t[0], self.trame, 0, 0, 0, 0, t.len() as u8 - 1, 0]);
                m.extend(&t[1..]);
                self.trame = self.trame.wrapping_add(1);
            }
            m[1] = m.len() as u8 - 2;
            m.extend(&restes);
            m.resize(64, 0);
            self.arrives.push_back(m);
        }
    }
    impl Parler for Faux {
        fn envoyer(&mut self, m: &[u8]) -> bool {
            let fin = 5 + m[2] as usize;
            let demande = hexa(&m[5..fin]);
            // Seulement les questions prévues, et rien d'autre.
            let (g, n, q) = (m[7], 0x80 | m[8], m[10]);
            let permise = match (g, &m[9..fin]) {
                (0x0E, [1, 0xE6 | 0xE3]) | (0x0E, [2, 0xE1, 0 | 1]) | (8, [3, 0x21 | 0x2A, 0, 0]) | (6, [1, 0, 0x31]) => true,
                _ => false,
            };
            self.envois.push(demande);
            if m.len() != 64 || m[0] != 2 || m[1] != 0x80 || m[5] != 0x50 || m[6] != 0x41 || m[fin..].iter().any(|x| *x != 0) || !permise {
                self.etranges += 1;
                return true;
            }
            let mut seul = m.to_vec();
            seul[3..5].fill(0);
            if u16::from_le_bytes([m[3], m[4]]) != if self.sans_controle { 0 } else { controle(&seul) } {
                return true; // mauvais contrôle : ignoré
            }
            self.recus += 1;
            if self.muet || self.perdu && self.recus % 2 == 1 {
                return true;
            }
            if self.bavard {
                self.repondre(&[&[0x11, 0x20, 0xE9, 0]]);
                self.repondre(&[&[0x11, 0x20, 0, 0], &[8, 0x20, 2, 1, 1]]);
            }
            match (g, q) {
                (0x0E, 0xE6) if !self.sans_e6 => self.repondre(&[&[1, g, n, 0], &[g, q, if self.eteint { 0x13 } else { 0x1B }]]),
                (0x0E, 0xE3) => self.repondre(&[&[1, g, n, 0], &[g, q, !self.eteint as u8]]),
                (0x0E, 0xE1) => {
                    if !self.refus {
                        self.relaye = m[11] == 1;
                    }
                    self.repondre(&[&[1, g, n, self.refus as u8]]);
                }
                (8, 0x21) if self.relaye && self.pourcent >= 0 => {
                    self.repondre(&[&[1, g, n, 0]]);
                    self.repondre(&[&[g, q, 1, 1, self.pourcent as u8]]);
                }
                (8, 0x2A) if self.relaye && self.cable >= 0 => self.repondre(&[&[g, q, 1, 1, self.cable as u8]]),
                (6, _) if self.relaye && self.tension > 0 => self.repondre(&[&[1, g, n, 0, self.tension as u8, (self.tension >> 8) as u8, 0, 0]]),
                _ => {}
            }
            true
        }
        fn recevoir(&mut self, attente: Duration) -> Option<Vec<u8>> {
            let m = self.arrives.pop_front();
            if m.is_none() {
                std::thread::sleep(attente.min(Duration::from_millis(700)));
            }
            m
        }
    }
    fn dire(r: Lecture) -> String {
        if r.etat != "lu" {
            return r.etat.into();
        }
        format!("lu {}{}{}", if r.environ { "environ " } else { "" }, r.pourcent, if r.charge { "+" } else { "" })
    }
    fn par(ligne: &mut dyn Parler, journal: &mut Vec<String>) -> String {
        dire(Rig { ligne, journal, chrono: Instant::now(), numero: 0, controle: true, retour: false }.lire())
    }
    /// Le résultat, le casque, ce qui serait écrit pour comprendre un échec, et la durée.
    fn lu(mut f: Faux) -> (String, Faux, Vec<String>, u128) {
        let (mut journal, debut) = (vec![], Instant::now());
        let r = par(&mut f, &mut journal);
        assert!(f.etranges == 0 && !f.relaye, "message interdit, ou récepteur pas remis : {:?}", f.envois);
        (r, f, journal, debut.elapsed().as_millis())
    }
    fn plein() -> Faux {
        Faux { pourcent: 78, cable: 0, tension: 4010, ..Default::default() }
    }
    #[test]
    fn messages() {
        assert_eq!(controle(b"123456789"), 0x31C3, "la valeur de référence");
        let m = |d: &str, avec| {
            let m = message(&octets(d), avec);
            assert!(m.len() == 64 && m[5 + m[2] as usize..].iter().all(|x| *x == 0));
            hexa(&m[..5 + m[2] as usize])
        };
        // Comme sur un vrai casque.
        for (d, attendu) in [("50 41 0E 01 01 E6", "02 80 06 1A 40"), ("50 41 0E 03 02 E1 01", "02 80 07 BD BD"), ("50 41 0E 08 02 E1 00", "02 80 07 72 DE"), ("50 41 06 06 01 00 31", "02 80 07 F6 5D")] {
            assert_eq!(m(d, true), format!("{attendu} {d}"));
        }
        assert_eq!(m("50 41 0E 01 01 E6", false), "02 80 06 00 00 50 41 0E 01 01 E6");
        let t = |d: &str| trames(&octets(d)).iter().map(|t| format!("{:02X}:{}", t[2], hexa(&t[10..]))).collect::<Vec<_>>().join(" | ");
        assert_eq!([t("02 0E 50 49 08 FD FD F5 A5 00 04 00 20 02 01 00"), t("02 0E 50 49 08 FF 9D 17 A6 00 04 00 20 02 01 01")], ["08:20 02 01 00", "08:20 02 01 01"], "éteint, puis allumé");
        assert_eq!(t("02 27 50 49 01 C0 AC 5D A5 00 03 00 11 AF 18 50 49 01 C0 AD 5D A5 00 03 00 11 B0 17 50 49 11 C9 AD 5D A5 00 03 00 20 00 00 00 00"), "01:11 AF 18 | 01:11 B0 17 | 11:20 00 00");
        assert_eq!(t("02 0D 50 49 11 CA BD 5D A5 00 03 00 20 E9 00 50 49 01 C0 AD 5D A5 00 03 00 11 B0 17"), "11:20 E9 00", "les restes d'un ancien message sont ignorés");
        for abime in ["02 0E 50 49 08", "02 0E 50 49 08 FF 9D 17 A6 00 FF 00 20 02 01 01", "01 0E 50 49 08 FF 9D 17 A6 00 04 00 20 02 01 01", "02"] {
            assert_eq!(t(abime), "");
        }
    }
    #[test]
    fn lecture_complete() {
        let (r, f, journal, duree) = lu(plein());
        assert_eq!((r.as_str(), duree < 700), ("lu 78", true));
        let envois: Vec<String> = f.envois.iter().map(|e| format!("{}{}", &e[6..8], &e[11..])).collect();
        assert_eq!(envois, ["0E 01 E6", "0E 02 E1 01", "08 03 21 00 00", "08 03 2A 00 00", "06 01 00 31", "0E 02 E1 00"]);
        assert!(journal.len() == 13 && &journal[0][10..] == "> 02 80 06 1A 40 50 41 0E 01 01 E6" && journal[1][10..].starts_with("< 02 19 50 49 01"), "{journal:?}");
        for (f, attendu) in [
            (Faux { pourcent: 40, cable: 1, tension: 4100, ..plein() }, "lu 40+"),
            (Faux { pourcent: 100, cable: 2, tension: 4180, ..plein() }, "lu 100+"),
            (Faux { sans_e6: true, ..plein() }, "lu 78"),
            (Faux { bavard: true, ..plein() }, "lu 78"),
            (Faux { eteint: true, sans_e6: true, ..plein() }, "eteint"),
        ] {
            assert_eq!(lu(f).0, attendu);
        }
        let (r, f, ..) = lu(Faux { eteint: true, ..plein() });
        assert_eq!((r.as_str(), f.envois.len()), ("eteint", 1), "une seule question");
        let (r, f, ..) = lu(Faux { refus: true, ..plein() });
        assert!(r == "muet" && !f.envois.iter().any(|e| &e[6..8] != "0E") && f.envois.last().unwrap().ends_with("E1 00"), "relais refusé : rien au casque, et retour demandé");
    }
    // Ceux-ci attendent des réponses qui ne viennent pas : chacun à part, ils passent en même temps.
    #[test]
    fn sans_controle() {
        assert_eq!(lu(Faux { sans_controle: true, ..plein() }).0, "lu 78");
    }
    #[test]
    fn une_question_sur_deux() {
        assert_eq!(lu(Faux { perdu: true, ..plein() }).0, "lu 78");
    }
    #[test]
    fn niveau_seul() {
        assert_eq!(lu(Faux { pourcent: 78, ..Default::default() }).0, "lu 78");
    }
    #[test]
    fn tension_seule() {
        assert_eq!(lu(Faux { tension: 3948, ..Default::default() }).0, "lu environ 70");
    }
    #[test]
    fn recepteur_muet() {
        let (r, f, _, duree) = lu(Faux { muet: true, ..Default::default() });
        assert!(r == "muet" && f.envois.len() == 8 && duree < 4000 && f.envois.iter().all(|e| e.ends_with("01 E6") || e.ends_with("01 E3")), "seule la question au récepteur est partie");
    }
    #[test]
    fn casque_sans_niveau() {
        let (r, _, _, duree) = lu(Faux::default());
        assert!(r == "sans" && duree < 5500, "{duree} ms");
    }
    #[test]
    fn niveaux_impossibles() {
        assert_eq!([3000, 3300, 3680, 3800, 3950, 4150, 4300].map(estimer), [0, 0, 10, 36, 70, 100, 100]);
        let j = |niveau, cable, tension| dire(juger(Lecture { tension, ..Lecture::dire("muet") }, niveau, cable));
        assert_eq!([j(5, 0, 4100), j(100, 0, 3600)], ["lu environ 90", "lu environ 10"], "loin de la tension");
        assert_eq!([j(200, 0, 3950), j(200, 0, 0), j(0, 0, 0)], ["lu environ 70", "sans", "sans"]);
        assert_eq!([j(40, 1, 4180), j(3, 0, 3400), j(-1, 0, 3300)], ["lu 40+", "lu 3", "lu environ 5"]);
    }
    /// La vraie lecture d'un appareil, sur un tuyau de Windows à la place du casque.
    fn par_windows(mut f: Faux, debranche: bool) -> String {
        use crate::base::{large, p};
        use windows::Win32::Foundation::{CloseHandle, HANDLE};
        use windows::Win32::Storage::FileSystem::{ReadFile, WriteFile, PIPE_ACCESS_DUPLEX};
        use windows::Win32::System::Pipes::*;
        static NUMERO: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let nom = format!("\\\\.\\pipe\\OptiMonorRig{}-{}", std::process::id(), NUMERO.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        // Sans attente du côté du casque : une lecture ne bloque pas ses réponses.
        let casque = unsafe { CreateNamedPipeW(p(&large(&nom)), PIPE_ACCESS_DUPLEX, PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_NOWAIT, 1, 4096, 4096, 0, None) }.0 as isize;
        let fiche = hid::Fiche { chemin: nom, entree: 64, sortie: 64, ..Default::default() };
        let mut ligne = fiche.converser(true).unwrap();
        let fil = std::thread::spawn(move || unsafe {
            let casque = HANDLE(casque as _);
            let (mut vus, debut) = (0, Instant::now());
            while debut.elapsed().as_secs() < 8 {
                let (mut m, mut n) = ([0u8; 64], 0);
                if ReadFile(casque, Some(&mut m), Some(&mut n), None).is_err() || n != 64 {
                    std::thread::sleep(Duration::from_millis(5));
                    continue;
                }
                if debranche && vus == 2 {
                    let _ = DisconnectNamedPipe(casque);
                    break;
                }
                vus += 1;
                f.envoyer(&m);
                while let Some(r) = f.arrives.pop_front() {
                    std::thread::sleep(Duration::from_millis(40));
                    let _ = WriteFile(casque, Some(&r), None, None);
                }
                if hexa(&m[9..12]) == "02 E1 00" {
                    std::thread::sleep(Duration::from_millis(200));
                    break;
                }
            }
            let _ = CloseHandle(casque);
        });
        let r = par(&mut ligne, &mut vec![]);
        drop(ligne);
        fil.join().unwrap();
        r
    }
    #[test]
    fn par_un_tuyau() {
        let f = || Faux { pourcent: 64, cable: 0, tension: 3900, ..Default::default() };
        assert_eq!(par_windows(f(), false), "lu 64", "les messages passent, même en retard");
        assert_eq!(par_windows(Faux { bavard: true, ..f() }, false), "lu 64", "pendant qu'on tourne le volume");
    }
    #[test]
    fn debranche_au_milieu() {
        assert_eq!(par_windows(Faux { pourcent: 64, cable: 0, tension: 3900, ..Default::default() }, true), "sans", "aucune erreur");
    }
    #[test]
    fn avec_accord_seulement() {
        let d = std::env::temp_dir().join(format!("opti-logos-rig-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("batteries.json");
        assert!(!permis(&f));
        for (texte, oui) in [(r#"{"Rig":tr"#, false), (r#"{"Actif":true}"#, false), (r#"{"Rig":false}"#, false), (r#"{"Rig":true}"#, true)] {
            std::fs::write(&f, texte).unwrap();
            assert_eq!(permis(&f), oui, "{texte}");
        }
        let ici = maintenant() / 1000;
        let ligne = |(nom, source): (&str, &str)| format!("{nom}\tcasque\t50\t0\t{ici}\t{source}\t.\n");
        std::fs::write(d.join("batteries.tsv"), [("RIG 800 PRO", "Opti Monor"), ("Casque RIG", "Opti Monor"), ("RIG 600", "Windows"), ("HyperX Cloud II", "Opti Monor"), ("Brightwave", "Opti Monor")].map(ligne).concat()).unwrap();
        let gardees = || crate::sources::lire(&d.join("batteries.tsv"), true).into_iter().map(|b| b.nom).collect::<Vec<_>>().join(", ");
        assert_eq!(gardees(), "Brightwave, Casque RIG, HyperX Cloud II, RIG 600, RIG 800 PRO");
        std::fs::write(&f, r#"{"Rig":false}"#).unwrap();
        assert_eq!(gardees(), "Brightwave, HyperX Cloud II, RIG 600", "accord retiré : les siennes disparaissent, pas les autres");
        assert!(batteries(&f, Duration::ZERO).is_empty() && !suivi().en_cours, "sans accord, aucune lecture ne part");
        std::fs::remove_dir_all(d).unwrap();
    }
}
