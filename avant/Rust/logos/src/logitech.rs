//! Une souris Logitech, sans G HUB : ses Hz et ses DPI, demandés à la souris elle-même (HID++ 2.0, comme le fait G HUB).
//! Rien n'est écrit dans sa mémoire : éteinte puis rallumée, elle retrouve ses propres réglages, et `tenir` lui redonne les nôtres.
use crate::base::{self, ecoute, lire_json, nombre};
use crate::hid::{self, Fiche, Parler};
use crate::souris::EtatSouris;
use crate::systeme::Reveil;
use crate::verrou;
use serde_json::json;
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::{Duration, Instant};

/// Le numéro qui dit que la question vient de nous : les réponses destinées à G HUB portent le sien.
const NOUS: u8 = 0x0D;
const LONG: u8 = 0x11;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Souci {
    /// Rien n'est revenu.
    Muette,
    /// Le récepteur répond à sa place : elle est éteinte, ou elle dort.
    Absente,
    Refus(u8),
    /// Elle ne connaît pas cette fonction.
    Inconnue,
}
type Rendu<T> = Result<T, Souci>;

/// Une conversation avec un appareil Logitech.
pub struct Dialogue<'a> {
    ligne: &'a mut dyn Parler,
    /// 1 : à travers un récepteur. FF : branché par son câble.
    index: u8,
    places: HashMap<u16, u8>,
    attente: Duration,
}
impl Dialogue<'_> {
    pub fn neuf(ligne: &mut dyn Parler, index: u8) -> Dialogue<'_> {
        Dialogue { ligne, index, places: HashMap::new(), attente: Duration::from_millis(400) }
    }
    fn demander(&mut self, place: u8, fonction: u8, mots: &[u8]) -> Rendu<[u8; 16]> {
        let suite = fonction << 4 | NOUS;
        let mut m = vec![LONG, self.index, place, suite];
        m.extend(mots);
        m.resize(20, 0);
        if !self.ligne.envoyer(&m) {
            return Err(Souci::Muette);
        }
        let fin = Instant::now() + self.attente;
        while let Some(r) = Some(fin.saturating_duration_since(Instant::now())).filter(|d| !d.is_zero()).and_then(|d| self.ligne.recevoir(d)) {
            if r.len() < 7 || r[1] != self.index {
                continue;
            }
            match r[2] {
                p if p == place && r[3] == suite => {
                    let mut lu = [0u8; 16];
                    let n = (r.len() - 4).min(16);
                    lu[..n].copy_from_slice(&r[4..4 + n]);
                    return Ok(lu);
                }
                // Un refus : par la souris (FF), ou par le récepteur (8F), qui ne la trouve pas.
                0xFF if r[3] == place && r[4] == suite => return Err(Souci::Refus(r[5])),
                0x8F if r[3] == place && r[4] == suite => return Err(Souci::Absente),
                _ => {}
            }
        }
        Err(Souci::Muette)
    }
    /// La place d'une fonction dans cette souris.
    fn place(&mut self, nom: u16) -> Rendu<u8> {
        if let Some(p) = self.places.get(&nom) {
            return if *p == 0 { Err(Souci::Inconnue) } else { Ok(*p) };
        }
        let p = self.demander(0, 0, &nom.to_be_bytes())?[0];
        self.places.insert(nom, p);
        if p == 0 { Err(Souci::Inconnue) } else { Ok(p) }
    }
    fn appeler(&mut self, nom: u16, fonction: u8, mots: &[u8]) -> Rendu<[u8; 16]> {
        let p = self.place(nom)?;
        self.demander(p, fonction, mots)
    }
    /// La version de son langage : elle est là, et réveillée.
    pub fn saluer(&mut self) -> Rendu<(u8, u8)> {
        let r = self.demander(0, 1, &[0, 0, 0x5A])?;
        Ok((r[0], r[1]))
    }
    pub fn nom(&mut self) -> Rendu<String> {
        let n = self.appeler(NOM, 0, &[])?[0] as usize;
        let mut nom = vec![];
        while nom.len() < n {
            let r = self.appeler(NOM, 1, &[nom.len() as u8])?;
            nom.extend(r.iter().take(n - nom.len()));
        }
        Ok(String::from_utf8_lossy(&nom).trim_end_matches('\0').to_string())
    }
}
const FONCTIONS: u16 = 0x0001;
const NOM: u16 = 0x0005;
/// « Je viens de me réveiller » : la souris le dit d'elle-même.
const REVEIL: u16 = 0x1D4B;
const DPI: u16 = 0x2201;
const DPI_LARGES: u16 = 0x2202;
const HZ: u16 = 0x8060;
const HZ_LARGES: u16 = 0x8061;
const PROFILS: u16 = 0x8100;
/// Les déclencheurs de la PRO X2 SUPERSTRIKE : profondeur du clic, clic rapide, vibration.
const DECLENCHEURS: u16 = 0x1B0C;
const PAR_SA_MEMOIRE: u8 = 1;
const PAR_LE_PC: u8 = 2;
const CABLE: u8 = 0xFF;

// ------------------------------------------------------------------- Ses réglages ------

/// 125 Hz, puis le double à chaque cran, jusqu'à 8000.
fn hz_du_cran(cran: u8) -> i32 {
    125 << cran.min(6)
}
/// Des nombres sur deux octets, puis zéro. Entre deux valeurs, E0 et plus : le pas qui va de l'une à l'autre. Sans pas, chaque valeur est seule.
fn zones(octets: &[u8]) -> Vec<[i32; 3]> {
    let (mut v, mut avant, mut pas): (Vec<[i32; 3]>, i32, i32) = (vec![], 0, 0);
    for n in octets.chunks_exact(2).map(|c| i32::from(u16::from_be_bytes([c[0], c[1]]))).take_while(|n| *n > 0) {
        if n > 0xE000 {
            pas = n - 0xE000;
            continue;
        }
        match std::mem::take(&mut pas) {
            0 => v.push([n, n, 1]),
            pas => {
                if v.last() == Some(&[avant, avant, 1]) {
                    v.pop();
                }
                v.push([avant, n, pas]);
            }
        }
        avant = n;
    }
    v
}
/// Ce qu'une souris dit d'elle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Etat {
    pub nom: String,
    pub sans_fil: bool,
    pub hz: i32,
    pub frequences: Vec<i32>,
    /// 0 : elle ne les donne pas.
    pub dpi: i32,
    pub zones: Vec<[i32; 3]>,
    pub par_sa_memoire: bool,
}
impl Dialogue<'_> {
    fn est_une_souris(&mut self) -> Rendu<bool> {
        Ok(self.appeler(NOM, 2, &[])?[0] == 3)
    }
    pub fn etat(&mut self) -> Rendu<Etat> {
        let par_sa_memoire = self.par_sa_memoire()?;
        let (frequences, hz) = self.lire_hz()?;
        let (zones, dpi) = match self.lire_dpi() {
            Err(Souci::Inconnue) => Default::default(), // elle garde sa fréquence réglable
            r => r?,
        };
        Ok(Etat { nom: self.nom()?, sans_fil: self.index != CABLE, hz, frequences, dpi, zones, par_sa_memoire })
    }
    /// Un nombre par bouton, gauche puis droit, tel que la souris le donne. Vide : elle n'en a pas.
    fn declencheurs(&mut self) -> Rendu<Vec<u32>> {
        match self.place(DECLENCHEURS) {
            Ok(_) => (0..2).map(|b| self.appeler(DECLENCHEURS, 2, &[b]).map(|r| u32::from_be_bytes([0, r[1], r[2], r[3]]))).collect(),
            Err(Souci::Inconnue) => Ok(vec![]),
            Err(e) => Err(e),
        }
    }
    fn poser_declencheur(&mut self, bouton: u8, v: u32) -> Rendu<()> {
        let [_, a, b, c] = v.to_be_bytes();
        self.appeler(DECLENCHEURS, 1, &[bouton, a, b, c]).map(|_| ())
    }
    /// Tout ce qui avait été gardé. Ce qui est déjà bon n'est pas renvoyé.
    fn redonner(&mut self, g: &Gardes) -> Rendu<()> {
        // Une autre souris n'a pas toujours les mêmes valeurs : ce qu'elle refuse n'empêche pas le reste.
        for (hz, dpi) in [(g.hz, None), (None, g.dpi)] {
            match self.poser(hz, dpi) {
                Err(Souci::Refus(_)) | Ok(_) => {}
                Err(e) => return Err(e),
            }
        }
        for (i, (la, voulu)) in self.declencheurs()?.into_iter().zip(&g.declencheurs).enumerate() {
            if la != *voulu {
                self.poser_declencheur(i as u8, *voulu)?;
            }
        }
        Ok(())
    }
    /// Rend ce qu'elle a vraiment pris. `None` : ne pas y toucher.
    pub fn poser(&mut self, hz: Option<i32>, dpi: Option<i32>) -> Rendu<(i32, i32)> {
        self.suivre_le_pc()?;
        let (mut a, mut b) = (self.lire_hz()?.1, self.lire_dpi().map_or(0, |d| d.1));
        if let Some(hz) = hz.filter(|x| *x != a) {
            self.poser_hz(hz)?;
            a = self.lire_hz()?.1;
        }
        if let Some(dpi) = dpi.filter(|x| b > 0 && *x != b) {
            self.poser_dpi(dpi)?;
            b = self.lire_dpi()?.1;
        }
        Ok((a, b))
    }
    /// Les Hz possibles, et ceux du moment.
    fn lire_hz(&mut self) -> Rendu<(Vec<i32>, i32)> {
        match self.appeler(HZ_LARGES, 1, &[]) {
            Ok(r) => {
                let possibles = u16::from_be_bytes([r[0], r[1]]);
                let cran = self.appeler(HZ_LARGES, 2, &[(self.index != CABLE) as u8])?[0]; // par le câble, ou sans fil
                Ok(((0..7).filter(|i| possibles >> i & 1 == 1).map(hz_du_cran).collect(), hz_du_cran(cran)))
            }
            Err(Souci::Inconnue) => {
                // En millisecondes entre deux messages : 1 pour 1000 Hz, 8 pour 125.
                let possibles = self.appeler(HZ, 0, &[])?[0];
                let ms = self.appeler(HZ, 1, &[])?[0].max(1);
                Ok(((0..8).rev().filter(|i| possibles >> i & 1 == 1).map(|i| 1000 / (i + 1)).collect(), 1000 / i32::from(ms)))
            }
            Err(e) => Err(e),
        }
    }
    fn poser_hz(&mut self, hz: i32) -> Rendu<()> {
        match self.place(HZ_LARGES) {
            Ok(_) => {
                let cran = (0..7).find(|c| hz_du_cran(*c) == hz).ok_or(Souci::Refus(2))?;
                self.appeler(HZ_LARGES, 3, &[cran])
            }
            Err(Souci::Inconnue) if hz > 0 && 1000 % hz == 0 => self.appeler(HZ, 2, &[(1000 / hz) as u8]),
            Err(Souci::Inconnue) => Err(Souci::Refus(2)),
            Err(e) => Err(e),
        }
        .map(|_| ())
    }
    /// Les DPI possibles, et ceux du moment.
    fn lire_dpi(&mut self) -> Rendu<(Vec<[i32; 3]>, i32)> {
        let deux = |r: &[u8], i: usize| i32::from(u16::from_be_bytes([r[i], r[i + 1]]));
        match self.place(DPI_LARGES) {
            Ok(_) => {
                let mut octets = vec![];
                for page in 0..16 {
                    octets.extend_from_slice(&self.appeler(DPI_LARGES, 2, &[0, 0, page])?[3..]);
                    if octets.chunks_exact(2).any(|c| c == [0, 0]) {
                        break;
                    }
                }
                Ok((zones(&octets), deux(&self.appeler(DPI_LARGES, 5, &[0])?, 1)))
            }
            Err(Souci::Inconnue) => {
                let possibles = zones(&self.appeler(DPI, 1, &[0])?[1..]);
                let r = self.appeler(DPI, 2, &[0])?;
                Ok((possibles, if deux(&r, 1) > 0 { deux(&r, 1) } else { deux(&r, 3) })) // 0 : ceux de départ
            }
            Err(e) => Err(e),
        }
    }
    fn poser_dpi(&mut self, dpi: i32) -> Rendu<()> {
        let [h, b] = u16::try_from(dpi).map_err(|_| Souci::Refus(2))?.to_be_bytes();
        match self.place(DPI_LARGES) {
            Ok(_) => {
                // La hauteur à laquelle elle ne suit plus le tapis reste la même.
                let avant = self.appeler(DPI_LARGES, 5, &[0])?;
                self.appeler(DPI_LARGES, 6, &[0, h, b, h, b, avant[9]])
            }
            Err(Souci::Inconnue) => self.appeler(DPI, 3, &[0, h, b]),
            Err(e) => Err(e),
        }
        .map(|_| ())
    }
    /// Elle suit le profil gardé dans sa mémoire : les réglages du PC ne comptent pas.
    fn par_sa_memoire(&mut self) -> Rendu<bool> {
        match self.appeler(PROFILS, 2, &[]) {
            Ok(r) => Ok(r[0] == PAR_SA_MEMOIRE),
            Err(Souci::Inconnue) => Ok(false),
            Err(e) => Err(e),
        }
    }
    fn suivre_le_pc(&mut self) -> Rendu<()> {
        if self.par_sa_memoire()? {
            self.appeler(PROFILS, 1, &[PAR_LE_PC])?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- La vraie souris ------

/// Le canal long de chaque récepteur et de chaque souris Logitech branchée.
pub fn canaux() -> Vec<Fiche> {
    hid::chercher(|v, _| v == 0x046D).into_iter().filter(|f| f.page == 0xFF00 && f.usage == 2 && f.sortie == 20).collect()
}
/// À travers un récepteur, la souris a le numéro 1. Par son câble, elle répond elle-même.
fn numeros(f: &Fiche) -> &'static [u8] {
    match f.nom.to_lowercase() {
        n if n.contains("receiver") => &[1],
        n if n.is_empty() => &[1, CABLE],
        _ => &[CABLE],
    }
}
/// La première souris réveillée, et son canal. `None` : aucune. L'application et les logos ne lui parlent pas en même temps.
fn avec<T>(f: impl Fn(&mut Dialogue) -> Rendu<T>) -> Option<(Rendu<T>, Fiche)> {
    let chercher = || {
        for c in canaux() {
            let Some(mut l) = c.converser(true) else { continue };
            for index in numeros(&c) {
                let mut d = Dialogue::neuf(&mut l, *index);
                if d.saluer().is_ok() && d.est_une_souris() == Ok(true) {
                    return Some((f(&mut d), c));
                }
            }
        }
        None
    };
    verrou::tour("OptiMonor.Souris", 3000, chercher).flatten()
}
/// Le programme de Logitech la règle lui-même : on n'y touche pas en même temps que lui.
pub fn ghub_ouvert() -> bool {
    ecoute(9010)
}
pub fn lire() -> Option<Etat> {
    avec(|d| d.etat())?.0.ok()
}
/// Pour le menu de l'icône.
pub fn pour_le_menu() -> EtatSouris {
    let Some(e) = lire() else { return EtatSouris { souci: "aucune, ou en veille", ..Default::default() } };
    EtatSouris { directe: true, sans_fil: e.sans_fil, hz: e.hz, dpi: e.dpi, frequences: e.frequences, zones: e.zones, ..Default::default() }
}
/// Change ses Hz ou ses DPI, et rend ceux qu'elle a pris. Ils sont gardés, pour les lui redonner si elle s'éteint.
pub fn regler(donnees: &Path, hz: Option<i32>, dpi: Option<i32>) -> Option<(i32, i32)> {
    let (a, b) = avec(|d| d.poser(hz, dpi))?.0.ok()?;
    let mut g = Gardes::lire(donnees);
    // Un réglage qu'elle n'a pas pris ne serait jamais juste.
    g.hz = hz.filter(|x| *x == a).or(g.hz);
    g.dpi = dpi.filter(|x| *x == b).or(g.dpi);
    g.ecrire(donnees);
    Some((a, b))
}
/// Avant de fermer G HUB : garde les réglages qu'il a donnés à la souris.
pub fn retenir(donnees: &Path) -> bool {
    let Some((Ok(g), _)) = avec(|d| {
        let e = d.etat()?;
        Ok(Gardes { hz: Some(e.hz), dpi: Some(e.dpi).filter(|n| *n > 0), declencheurs: d.declencheurs()? })
    }) else {
        return false;
    };
    g.ecrire(donnees)
}
/// Ce que l'application lit : un mot, ou « prete » et ce que la souris sait faire.
pub fn dire(e: Option<Etat>) -> String {
    let Some(e) = e else { return if canaux().is_empty() { "aucune" } else { "absente" }.into() };
    let liste = |v: Vec<String>| v.join(",");
    format!(
        "prete\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
        e.nom.replace('\t', " "),
        e.sans_fil as u8,
        e.par_sa_memoire as u8,
        e.hz,
        liste(e.frequences.iter().map(i32::to_string).collect()),
        e.dpi,
        liste(e.zones.iter().map(|z| format!("{}-{}-{}", z[0], z[1], z[2])).collect())
    )
}

// ------------------------------------------------------------------ Quand elle revient ------

/// Les réglages à lui redonner.
#[derive(Clone, Debug, Default, PartialEq)]
struct Gardes {
    hz: Option<i32>,
    dpi: Option<i32>,
    declencheurs: Vec<u32>,
}
impl Gardes {
    const FICHIER: &str = "souris.json";
    fn lire(donnees: &Path) -> Gardes {
        let v = lire_json(&donnees.join(Self::FICHIER)).unwrap_or_default();
        let un = |nom: &str| Some(nombre(&v[nom]) as i32).filter(|n| *n > 0);
        Gardes { hz: un("Hz"), dpi: un("Dpi"), declencheurs: v["Declencheurs"].as_array().into_iter().flatten().filter_map(|x| u32::try_from(x.as_u64()?).ok()).filter(|n| *n < 1 << 24).collect() }
    }
    fn ecrire(&self, donnees: &Path) -> bool {
        let mut v = json!({});
        for (nom, n) in [("Hz", self.hz), ("Dpi", self.dpi)] {
            if let Some(n) = n {
                v[nom] = n.into();
            }
        }
        if !self.declencheurs.is_empty() {
            v["Declencheurs"] = json!(self.declencheurs);
        }
        base::poser(&donnees.join(Self::FICHIER), v.to_string().as_bytes()).is_ok()
    }
}
/// La personne se passe de G HUB : ses réglages sont redonnés à la souris chaque fois qu'elle se rallume.
pub static VOULU: AtomicBool = AtomicBool::new(false);
pub static CHANGE: Reveil = Reveil::neuf();
/// Un fil à part, ouvert avec les logos.
pub fn tenir(donnees: &Path) {
    loop {
        if !VOULU.load(Relaxed) || ghub_ouvert() {
            CHANGE.attendre(Duration::from_secs(20));
            continue;
        }
        let g = Gardes::lire(donnees);
        let canal = if g == Gardes::default() { None } else { avec(|d| d.redonner(&g)).map(|r| r.1) };
        // Elle dit d'elle-même qu'elle se réveille ; sans elle, on la cherche de temps en temps.
        match canal {
            Some(c) => ecouter(&c),
            None => _ = CHANGE.attendre(Duration::from_secs(5)),
        }
    }
}
/// Attend que la souris annonce quelque chose, ou une minute.
fn ecouter(c: &Fiche) {
    let fin = Instant::now() + Duration::from_secs(60);
    let Some(mut l) = c.converser(false) else { return std::thread::sleep(Duration::from_secs(5)) };
    while Instant::now() < fin && VOULU.load(Relaxed) {
        match l.recevoir(Duration::from_secs(5)) {
            // Personne n'a posé de question : c'est elle qui parle. Un instant, elle finit de se réveiller.
            Some(m) if spontane(&m) => return std::thread::sleep(Duration::from_millis(150)),
            _ if CHANGE.attendre(Duration::ZERO) => return,
            _ => {}
        }
    }
}
fn spontane(m: &[u8]) -> bool {
    m.len() >= 4 && m[0] == LONG && m[2] != 0 && m[2] < 0x80 && m[3] & 0x0F == 0
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::collections::VecDeque;
    /// Une fausse souris, derrière son récepteur.
    struct Fausse {
        fonctions: Vec<u16>,
        nom: &'static str,
        endormie: bool,
        par_sa_memoire: bool,
        cran: u8,
        /// Réglée par sa mémoire, elle ignore le PC.
        dpi: u16,
        declencheurs: [[u8; 3]; 2],
        /// Les morceaux de la liste des DPI.
        liste: Vec<u8>,
        /// G HUB ou un autre logiciel lui parle en même temps.
        bavarde: bool,
        recus: Vec<String>,
        arrives: VecDeque<Vec<u8>>,
    }
    impl Fausse {
        fn neuve(fonctions: &[u16]) -> Fausse {
            let liste = [0x64u16, 0xE001, 0xC8, 0xE002, 0x1F4, 0xE005, 0x3E8, 0xE00A, 0x7D0, 0xE014, 0x1388, 0].iter().flat_map(|n| n.to_be_bytes()).collect();
            Fausse { fonctions: fonctions.to_vec(), nom: "PRO X2 SUPERSTRIKE", endormie: false, par_sa_memoire: false, cran: 3, dpi: 1200, declencheurs: [[16, 5, 12], [24, 5, 12]], liste, bavarde: false, recus: vec![], arrives: VecDeque::new() }
        }
        fn moderne() -> Fausse {
            Self::neuve(&[NOM, REVEIL, DPI_LARGES, HZ_LARGES, PROFILS, DECLENCHEURS])
        }
        fn ancienne() -> Fausse {
            Fausse { nom: "G502", cran: 1, liste: [0x64u16, 0xE032, 0x2EE0, 0].iter().flat_map(|n| n.to_be_bytes()).collect(), ..Self::neuve(&[NOM, DPI, HZ]) }
        }
        fn faire(&mut self, nom: u16, f: u8, p: &[u8]) -> Result<Vec<u8>, u8> {
            let deux = |n: u16| n.to_be_bytes();
            let dpi = u16::from_be_bytes([p[1], p[2]]);
            let ecrit = !self.par_sa_memoire;
            Ok(match (nom, f) {
                (NOM, 0) => vec![self.nom.len() as u8],
                (NOM, 1) => self.nom.bytes().skip(p[0] as usize).take(16).collect(),
                (NOM, 2) => vec![3],
                (PROFILS, 1) => {
                    self.par_sa_memoire = p[0] == 1;
                    vec![]
                }
                (PROFILS, 2) => vec![if self.par_sa_memoire { 1 } else { 2 }],
                (HZ_LARGES, 1) => vec![0, 0x7F],
                (HZ, 0) => vec![0x8B],
                (HZ_LARGES, 2) => vec![if p[0] == 1 { self.cran } else { 0 }],
                (HZ, 1) => vec![self.cran],
                (DECLENCHEURS, 2) => [&[p[0]][..], &self.declencheurs[p[0] as usize]].concat(),
                (DECLENCHEURS, 1) => {
                    self.declencheurs[p[0] as usize].copy_from_slice(&p[1..4]);
                    vec![]
                }
                (HZ_LARGES, 3) if p[0] > 6 => return Err(2),
                (HZ_LARGES, 3) | (HZ, 2) => {
                    if ecrit {
                        self.cran = p[0];
                    }
                    vec![]
                }
                (DPI_LARGES, 2) => [vec![0, 0, p[2]], self.liste.iter().copied().skip(13 * p[2] as usize).take(13).collect()].concat(),
                (DPI_LARGES, 5) => [&[0][..], &deux(self.dpi), &deux(800), &deux(self.dpi), &deux(800), &[2]].concat(),
                (DPI_LARGES, 6) => {
                    assert_eq!((&p[1..3], p[5]), (&p[3..5], 2), "les deux sens, et la même hauteur");
                    if ecrit {
                        self.dpi = dpi;
                    }
                    vec![]
                }
                (DPI, 1) => [&[0][..], &self.liste].concat(),
                (DPI, 2) => [&[0][..], &deux(self.dpi), &deux(800)].concat(),
                (DPI, 3) => {
                    self.dpi = dpi;
                    vec![]
                }
                _ => return Err(7),
            })
        }
    }
    impl Parler for Fausse {
        fn envoyer(&mut self, m: &[u8]) -> bool {
            assert_eq!((m.len(), m[0], m[3] & 15), (20, LONG, NOUS));
            let (place, suite, p) = (m[2], m[3], &m[4..]);
            let long = |mut r: Vec<u8>| {
                r.resize(20, 0);
                r
            };
            if self.bavarde {
                // La même question, posée par un autre, et une annonce de la souris.
                self.arrives.push_back(long(vec![LONG, 1, place, suite & 0xF0 | 7, 0xEE, 0xEE, 0xEE]));
                self.arrives.push_back(long(vec![LONG, 1, 2, 0, 1, 1]));
            }
            if self.endormie {
                self.arrives.push_back(long(vec![LONG, 1, 0x8F, place, suite, 9]));
                return true;
            }
            let r = match (place, suite >> 4) {
                (0, 0) => Ok(vec![self.fonctions.iter().position(|f| f.to_be_bytes() == p[..2]).map_or(0, |i| i as u8 + 1)]),
                (0, 1) => Ok(vec![4, 2, p[2]]),
                (n, f) => {
                    let nom = self.fonctions[n as usize - 1];
                    if ![(NOM, 0), (NOM, 1), (NOM, 2)].contains(&(nom, f)) {
                        self.recus.push(format!("{nom:04X}.{f} {}", p.iter().take(6).map(|o| format!("{o:02X}")).collect::<String>()));
                    }
                    self.faire(nom, f, p)
                }
            };
            self.arrives.push_back(long(match r {
                Ok(r) => [vec![LONG, 1, place, suite], r].concat(),
                Err(e) => vec![LONG, 1, 0xFF, place, suite, e],
            }));
            true
        }
        fn recevoir(&mut self, _: Duration) -> Option<Vec<u8>> {
            self.arrives.pop_front()
        }
    }
    #[test]
    fn listes_de_dpi() {
        let z = |n: &[u16]| zones(&n.iter().flat_map(|x| x.to_be_bytes()).collect::<Vec<_>>());
        assert_eq!(z(&[100, 0xE001, 200, 0xE002, 500, 0, 7]), [[100, 200, 1], [200, 500, 2]], "comme G HUB les donne");
        assert_eq!(z(&[400, 800, 1600, 0]), [[400, 400, 1], [800, 800, 1], [1600, 1600, 1]]);
        assert_eq!(z(&[100, 0xE032, 12000]), [[100, 12000, 50]]);
        assert!(z(&[]).is_empty());
    }
    #[test]
    fn lue() {
        let mut f = Fausse { bavarde: true, ..Fausse::moderne() };
        let e = Dialogue::neuf(&mut f, 1).etat().unwrap();
        assert_eq!((e.nom.as_str(), e.hz, e.dpi, e.sans_fil, e.par_sa_memoire), ("PRO X2 SUPERSTRIKE", 1000, 1200, true, false));
        assert_eq!((e.frequences.clone(), e.zones.clone()), (vec![125, 250, 500, 1000, 2000, 4000, 8000], vec![[100, 200, 1], [200, 500, 2], [500, 1000, 5], [1000, 2000, 10], [2000, 5000, 20]]));
        assert_eq!(dire(Some(e)), "prete\tPRO X2 SUPERSTRIKE\t1\t0\t1000\t125,250,500,1000,2000,4000,8000\t1200\t100-200-1,200-500-2,500-1000-5,1000-2000-10,2000-5000-20");
        assert!(f.recus.iter().all(|r| ["8100.2", "8061.1", "8061.2", "2202.2", "2202.5"].contains(&&r[..6])), "la lire ne change rien : {:?}", f.recus);
        let e = Dialogue::neuf(&mut Fausse::ancienne(), 1).etat().unwrap();
        assert_eq!((e.nom.as_str(), e.hz, e.frequences, e.dpi, e.zones), ("G502", 1000, vec![125, 250, 500, 1000], 1200, vec![[100, 12000, 50]]));
        let mut nue = Fausse::neuve(&[NOM, HZ]);
        nue.cran = 8;
        let e = Dialogue::neuf(&mut nue, 1).etat().unwrap();
        assert_eq!((e.hz, e.dpi, e.zones.len()), (125, 0, 0), "elle ne donne pas ses DPI");
    }
    #[test]
    fn reglee() {
        let mut f = Fausse::moderne();
        assert_eq!(Dialogue::neuf(&mut f, 1).poser(Some(4000), Some(1600)), Ok((4000, 1600)));
        assert_eq!((f.cran, f.dpi), (5, 1600));
        f.recus.clear();
        assert_eq!(Dialogue::neuf(&mut f, 1).poser(Some(4000), None), Ok((4000, 1600)));
        assert!(!f.recus.iter().any(|r| r.starts_with("8061.3") || r.starts_with("2202.6") || r.starts_with("8100.1")), "déjà comme il faut : rien n'est envoyé");
        // Rallumée, elle suit sa mémoire : le PC reprend la main, puis règle.
        let mut f = Fausse { par_sa_memoire: true, ..Fausse::moderne() };
        assert_eq!(Dialogue::neuf(&mut f, 1).poser(Some(8000), Some(800)), Ok((8000, 800)));
        assert!(!f.par_sa_memoire);
        assert_eq!(Dialogue::neuf(&mut f, 1).poser(Some(3000), None), Err(Souci::Refus(2)), "une fréquence qui n'existe pas");
        // Avec ses déclencheurs, chacun à sa valeur.
        let g = Gardes { hz: Some(2000), dpi: Some(1200), declencheurs: vec![0x10050C, 0x18050C] };
        let mut f = Fausse { par_sa_memoire: true, declencheurs: [[20, 4, 8], [24, 5, 12]], ..Fausse::moderne() };
        Dialogue::neuf(&mut f, 1).redonner(&g).unwrap();
        assert_eq!((f.cran, f.declencheurs), (4, [[16, 5, 12], [24, 5, 12]]));
        assert_eq!(f.recus.iter().filter(|r| r.starts_with("1B0C.1")).collect::<Vec<_>>(), ["1B0C.1 0010050C0000"], "seulement celui qui avait changé");
        f.recus.clear();
        Dialogue::neuf(&mut f, 1).redonner(&g).unwrap();
        assert!(!f.recus.iter().any(|r| ["8061.3", "2202.6", "8100.1", "1B0C.1"].contains(&&r[..6])), "{:?}", f.recus);
        let mut f = Fausse::ancienne();
        Dialogue::neuf(&mut f, 1).redonner(&g).unwrap();
        assert_eq!(f.dpi, 1200, "elle n'a pas de déclencheurs, et 2000 Hz n'existe pas pour elle");
        let mut f = Fausse::ancienne();
        assert_eq!(Dialogue::neuf(&mut f, 1).poser(Some(500), Some(400)), Ok((500, 400)));
        assert_eq!(f.cran, 2, "2 ms entre deux messages");
    }
    #[test]
    fn endormie() {
        let mut f = Fausse { endormie: true, ..Fausse::moderne() };
        assert_eq!(Dialogue::neuf(&mut f, 1).saluer(), Err(Souci::Absente));
        // Selon que ce PC a un récepteur Logitech ou non.
        assert_eq!(dire(None), if canaux().is_empty() { "aucune" } else { "absente" });
        assert!(spontane(&[LONG, 1, 4, 0, 1, 1]) && !spontane(&[LONG, 1, 4, 0x2D, 1]) && !spontane(&[LONG, 1, 0xFF, 4, 0x2D]) && !spontane(&[LONG, 1, 0x8F, 0, 0x10]));
    }
    #[test]
    fn reglages_gardes() {
        let d = std::env::temp_dir().join(format!("opti-logos-souris-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(Gardes::lire(&d), Gardes::default());
        let g = Gardes { hz: Some(4000), dpi: Some(1600), declencheurs: vec![0x10050C, 0x18050C] };
        assert!(g.ecrire(&d) && Gardes::lire(&d) == g);
        std::fs::write(d.join(Gardes::FICHIER), r#"{"Hz":-5,"Dpi":"x","Declencheurs":[1,-2,99999999999,"a"]}"#).unwrap();
        assert_eq!(Gardes::lire(&d), Gardes { declencheurs: vec![1], ..Default::default() });
        std::fs::write(d.join(Gardes::FICHIER), "abîmé").unwrap();
        assert_eq!(Gardes::lire(&d), Gardes::default());
        std::fs::remove_dir_all(d).unwrap();
    }
    /// Change vraiment la souris un instant, puis lui rend ses réglages. À lancer seulement avec l'accord de la personne.
    #[test]
    #[ignore]
    fn la_vraie_souris_reglee() {
        let r = avec(|d| {
            let (avant, hits) = (d.etat()?, d.declencheurs()?);
            println!("avant : {} Hz, {} DPI, déclencheurs {hits:06X?}, par sa mémoire : {}", avant.hz, avant.dpi, avant.par_sa_memoire);
            let mut dire = |quoi: &str, f: &mut dyn FnMut(&mut Dialogue) -> Rendu<(i32, i32)>| {
                let debut = Instant::now();
                println!("{quoi} : {:?} en {} ms", f(d), debut.elapsed().as_millis());
            };
            if !avant.par_sa_memoire {
                dire("2000 Hz", &mut |d| d.poser(Some(2000), None));
                dire("1000 Hz", &mut |d| d.poser(Some(1000), None));
                dire("1210 DPI", &mut |d| d.poser(None, Some(1210)));
                dire("retour", &mut |d| d.poser(Some(avant.hz), Some(avant.dpi)));
                for (i, h) in hits.iter().enumerate() {
                    println!("déclencheur {i}, la même valeur : {:?}", d.poser_declencheur(i as u8, *h));
                }
            }
            println!("après : {} Hz, {} DPI, déclencheurs {:06X?}", d.lire_hz()?.1, d.lire_dpi()?.1, d.declencheurs()?);
            Ok(())
        });
        println!("{:?}", r.map(|r| r.0));
    }
    /// Lecture seule : ce que la vraie souris sait faire. Rien n'est changé.
    #[test]
    #[ignore]
    fn la_vraie_souris() {
        for f in hid::chercher(|v, _| v == 0x046D) {
            println!("{:04X} page {:04X} usage {:02X} entrée {} sortie {} : {}", f.produit, f.page, f.usage, f.entree, f.sortie, f.nom);
        }
        for f in canaux() {
            let Some(mut l) = f.converser(true) else { println!("{:04X} : pris", f.produit); continue };
            for index in [1, 0xFF] {
                let mut d = Dialogue::neuf(&mut l, index);
                let debut = Instant::now();
                let v = d.saluer();
                println!("{:04X} index {index:02X} : {v:?} en {} ms", f.produit, debut.elapsed().as_millis());
                if v.is_err() || index == 0xFF {
                    continue;
                }
                println!("nom {:?}", d.nom());
                let n = d.appeler(FONCTIONS, 0, &[]).map_or(0, |r| r[0]);
                let mut v = vec![];
                for i in 1..=n {
                    if let Ok(r) = d.appeler(FONCTIONS, 1, &[i]) {
                        v.push(format!("{i}:{:02X}{:02X}/{:02X}v{}", r[0], r[1], r[2], r[3]));
                    }
                }
                println!("{} fonctions en {} ms\n{}", v.len(), debut.elapsed().as_millis(), v.join(" "));
                for (nom, f, mots) in [(0x8100, 0, vec![]), (0x8100, 2, vec![]), (0x8100, 4, vec![]), (0x8100, 11, vec![]), (0x8061, 0, vec![]), (0x8061, 1, vec![0]), (0x8061, 1, vec![1]), (0x8061, 2, vec![0]), (0x8061, 2, vec![1]), (0x2202, 0, vec![]), (0x2202, 1, vec![0]), (0x2202, 2, vec![0, 0, 0]), (0x2202, 2, vec![0, 0, 1]), (0x2202, 5, vec![0]), (0x1B0C, 0, vec![]), (0x1B0C, 2, vec![0]), (0x1B0C, 2, vec![1])] {
                    println!("{nom:04X} f{f} {mots:?} : {:02X?}", d.appeler(nom, f, &mots));
                }
            }
        }
    }
}
