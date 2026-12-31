//! La lecture directe de la table d'un disque NTFS (« MFT ») : une fiche par fichier, lues d'un bout à l'autre au lieu d'ouvrir chaque dossier.
//!
//! Windows la réserve à l'administrateur. Elle montre aussi ce que la lecture ordinaire ne voit pas : les dossiers fermés, les flux cachés d'un fichier, et la table elle-même.
//! Rien n'est jamais écrit : le disque est ouvert en lecture seule. Toute fiche abîmée est laissée de côté, comptée et dite, et un résultat qui ne colle pas avec ce que dit Windows est refusé.
//! Une clé USB peut dire n'importe quoi : chaque nombre lu est borné par la taille du disque avant de servir.
//!
//! Écrit d'après la description publique du format ; aucun code repris.
use crate::arbre::{Arbre, Vu, EN_LIGNE, FICHES, LIEN};
use crate::lire::{genre, secondes};
use std::os::windows::fs::FileExt;
use std::os::windows::io::AsRawHandle;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::GetVolumeInformationW;
use windows::Win32::System::Ioctl::IOCTL_DISK_GET_LENGTH_INFO;
use windows::Win32::System::IO::DeviceIoControl;
use windows_core::HSTRING;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erreur {
    /// Windows n'a pas laissé ouvrir le disque : il faut les droits d'administrateur.
    Droits,
    /// Ce disque n'est pas en NTFS.
    PasNtfs,
    /// La table ne se lit pas.
    Illisible,
    /// Elle se lit, mais son total (le premier) ne colle pas avec la place utilisée que donne Windows (le deuxième).
    Total(u64, u64),
    Arretee,
}
type Rendu<T> = Result<T, Erreur>;

fn u16_(o: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes(o.get(i..i + 2)?.try_into().ok()?))
}
fn u32_(o: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(o.get(i..i + 4)?.try_into().ok()?))
}
fn u64_(o: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(o.get(i..i + 8)?.try_into().ok()?))
}
/// Le numéro d'une fiche, dans une référence ; les 16 bits du haut disent combien de fois elle a servi.
fn numero(r: u64) -> (u64, u16) {
    (r & 0xFFFF_FFFF_FFFF, (r >> 48) as u16)
}

/// Ce que dit le tout début du disque.
#[derive(Clone, Copy, Debug)]
struct Volume {
    secteur: usize,
    amas: u64,
    fiche: usize,
    /// Où commence la table, en octets.
    table: u64,
    taille: u64,
}
fn volume(o: &[u8]) -> Rendu<Volume> {
    let lu = || {
        let secteur = u16_(o, 0x0B)? as usize;
        let par_amas = *o.get(0x0D)?;
        let par_amas = if par_amas > 0x80 { 1u64.checked_shl(256 - par_amas as u32)? } else { par_amas as u64 };
        let amas = secteur as u64 * par_amas;
        let f = *o.get(0x40)? as i8;
        let fiche = if f < 0 { 1usize.checked_shl(-(f as i32) as u32)? } else { (amas * f as u64) as usize };
        let taille = u64_(o, 0x28)?.checked_mul(secteur as u64)?;
        let table = u64_(o, 0x30)?.checked_mul(amas)?;
        let bon = secteur.is_power_of_two() && (512..=4096).contains(&secteur) && amas.is_power_of_two() && amas <= 2 << 20 && fiche.is_power_of_two() && (512..=65536).contains(&fiche) && table < taille && taille <= 1 << 60;
        bon.then_some(Volume { secteur, amas, fiche, table, taille })
    };
    if o.get(3..11) != Some(b"NTFS    ") { Err(Erreur::PasNtfs) } else { lu().ok_or(Erreur::Illisible) }
}
/// Remet les deux derniers octets de chaque secteur, que NTFS garde à part pour voir une écriture coupée. Faux : la fiche est abîmée.
fn reparer(f: &mut [u8], secteur: usize) -> bool {
    let (Some(ou), Some(n)) = (u16_(f, 4), u16_(f, 6)) else { return false };
    // Toujours par pas de 512, même sur un disque aux secteurs plus grands.
    let pas = 512.min(secteur);
    let (ou, n) = (ou as usize, n as usize);
    if &f[..4] != b"FILE" || n != f.len() / pas + 1 || ou + n * 2 > pas - 2 {
        return false;
    }
    let signe = [f[ou], f[ou + 1]];
    for i in 1..n {
        let fin = i * pas - 2;
        if f[fin..fin + 2] != signe {
            return false;
        }
        (f[fin], f[fin + 1]) = (f[ou + i * 2], f[ou + i * 2 + 1]);
    }
    true
}
/// Une propriété d'une fiche.
struct Attribut<'a> {
    genre: u32,
    drapeaux: u16,
    nomme: bool,
    /// Rangé dans la fiche elle-même.
    ici: Option<&'a [u8]>,
    tout: &'a [u8],
}
fn attributs(f: &[u8]) -> impl Iterator<Item = Attribut<'_>> {
    let fin = u32_(f, 0x18).map_or(0, |n| n as usize).min(f.len());
    let mut i = u16_(f, 0x14).map_or(usize::MAX, |n| n as usize);
    std::iter::from_fn(move || {
        let genre = u32_(f.get(..fin)?, i)?;
        let long = u32_(f, i + 4)? as usize;
        if genre == u32::MAX || long < 24 || i + long > fin {
            return None;
        }
        let tout = &f[i..i + long];
        i += long;
        let ici = if tout[8] == 0 {
            let (n, ou) = (u32_(tout, 16)? as usize, u16_(tout, 20)? as usize);
            Some(tout.get(ou..ou.checked_add(n)?)?)
        } else {
            None
        };
        Some(Attribut { genre, drapeaux: u16_(tout, 12)?, nomme: tout[9] != 0, ici, tout })
    })
}
/// Où sont les morceaux d'un contenu : (premier amas dans le fichier, amas sur le disque, combien). Un trou n'a pas d'amas.
fn morceaux(a: &Attribut) -> Option<Vec<(u64, Option<u64>, u64)>> {
    let mut ici = u64_(a.tout, 16)?;
    let mut o = a.tout.get(u16_(a.tout, 32)? as usize..)?;
    let (mut v, mut amas) = (vec![], 0i64);
    loop {
        let t = *o.first()?;
        if t == 0 {
            return Some(v);
        }
        let (l, d) = ((t & 15) as usize, (t >> 4) as usize);
        if l == 0 || l > 8 || d > 8 {
            return None;
        }
        let nombre = |s: &[u8], signe: bool| {
            let vide = if signe && s.last().is_some_and(|x| x & 0x80 != 0) { 0xFF } else { 0 };
            let mut b = [vide; 8];
            b[..s.len()].copy_from_slice(s);
            i64::from_le_bytes(b)
        };
        let n = u64::try_from(nombre(o.get(1..1 + l)?, false)).ok()?;
        if d > 0 {
            amas = amas.checked_add(nombre(o.get(1 + l..1 + l + d)?, true))?;
        }
        v.push((ici, if d > 0 { Some(u64::try_from(amas).ok()?) } else { None }, n));
        ici = ici.checked_add(n)?;
        o = &o[1 + l + d..];
    }
}
/// Les mêmes, quand ils tiennent tous dans ce disque : après cela, aucun calcul d'endroit ne peut déborder.
fn dans_le_disque(a: &Attribut, v: &Volume) -> Option<Vec<(u64, Option<u64>, u64)>> {
    let tient = |ou: u64, n: u64| ou.checked_add(n).and_then(|x| x.checked_mul(v.amas)).is_some_and(|x| x <= v.taille + v.amas);
    morceaux(a).filter(|m| m.iter().all(|(d, ou, n)| tient(*d, *n) && ou.is_none_or(|o| tient(o, *n))))
}
/// La fiche se lit jusqu'à sa marque de fin : sinon, une partie de ce qu'elle dit est perdue.
fn entiere(f: &[u8]) -> bool {
    let fin = u32_(f, 0x18).map_or(0, |n| n as usize).min(f.len());
    let mut i = u16_(f, 0x14).map_or(usize::MAX, |n| n as usize);
    loop {
        match (f.get(..fin).and_then(|f| u32_(f, i)), u32_(f, i.saturating_add(4))) {
            (Some(u32::MAX), _) => return true,
            (Some(_), Some(l)) if l >= 24 && i + l as usize <= fin => i += l as usize,
            _ => return false,
        }
    }
}
/// La place prise par un contenu : la somme de ses morceaux, sans les trous. Sa suite, dans une autre fiche, a les siens.
///
/// La taille annoncée ne suffit pas : « $BadClus », la liste des endroits abîmés, annonce le disque entier sans rien prendre, et sans se dire à trous.
fn place(a: &Attribut, amas: u64) -> u64 {
    if a.ici.is_some() {
        return 0;
    }
    if let Some(m) = morceaux(a) {
        return m.iter().filter(|m| m.1.is_some()).fold(0u64, |t, m| t.saturating_add(m.2.saturating_mul(amas)));
    }
    if u64_(a.tout, 16) != Some(0) {
        return 0;
    }
    // Compressé ou à trous : la vraie place est écrite à part.
    let ou = if a.drapeaux & 0x8001 != 0 && u16_(a.tout, 32).is_some_and(|n| n >= 0x48) { 0x40 } else { 0x28 };
    u64_(a.tout, ou).unwrap_or(0)
}

/// Un endroit d'où lire : un disque, ou l'image d'un disque.
pub trait Source: Sync {
    fn lire(&self, ou: u64, o: &mut [u8]) -> std::io::Result<()>;
    /// Sa vraie taille, en octets, d'après celui qui le tient et pas d'après ce qui est écrit dessus.
    fn taille(&self) -> Option<u64>;
}
impl Source for std::fs::File {
    fn lire(&self, mut ou: u64, mut o: &mut [u8]) -> std::io::Result<()> {
        while !o.is_empty() {
            match self.seek_read(o, ou)? {
                0 => return Err(std::io::ErrorKind::UnexpectedEof.into()),
                n => (ou, o) = (ou + n as u64, &mut o[n..]),
            }
        }
        Ok(())
    }
    fn taille(&self) -> Option<u64> {
        let (mut n, mut lus) = (0u64, 0);
        let disque = unsafe { DeviceIoControl(HANDLE(self.as_raw_handle()), IOCTL_DISK_GET_LENGTH_INFO, None, 0, Some((&raw mut n).cast()), 8, Some(&mut lus), None) };
        // L'image d'un disque est un fichier ordinaire.
        if disque.is_ok() && lus == 8 { Some(n) } else { self.metadata().ok().map(|m| m.len()) }.filter(|n| *n > 0)
    }
}
impl Source for Vec<u8> {
    fn lire(&self, ou: u64, o: &mut [u8]) -> std::io::Result<()> {
        let ou = ou as usize;
        o.copy_from_slice(self.get(ou..ou + o.len()).ok_or(std::io::ErrorKind::UnexpectedEof)?);
        Ok(())
    }
    fn taille(&self) -> Option<u64> {
        Some(self.len() as u64)
    }
}
/// De la mémoire alignée sur 4 Ko : un disque ouvert directement l'exige parfois.
struct Aligne(Vec<u8>, usize, usize);
impl Aligne {
    fn new(n: usize) -> Aligne {
        let v = vec![0u8; n + 4096];
        let ou = v.as_ptr().align_offset(4096).min(4096);
        Aligne(v, ou, n)
    }
    fn o(&mut self) -> &mut [u8] {
        &mut self.0[self.1..self.1 + self.2]
    }
}

/// Ce que dit la fiche d'un fichier.
#[derive(Clone, Copy, Default)]
struct Fiche {
    place: u64,
    date: u32,
    attributs: u32,
    marque: u32,
    servi: u16,
    /// 1 : utilisée. 2 : un dossier.
    etat: u16,
}
/// Un nom, et le dossier où il est.
#[derive(Clone, Copy)]
struct Nom {
    parent: u32,
    servi: u16,
    long: u16,
    fiche: u32,
    ou: u64,
}
#[derive(Default)]
struct Morceau {
    fiches: Vec<(u32, Fiche)>,
    /// Une fiche trop pleine continue dans d'autres : (la première, la place en plus, la marque).
    suites: Vec<(u32, u64, u32)>,
    noms: Vec<Nom>,
    lettres: Vec<u8>,
    /// Celles qui servent, mais ne se lisent pas.
    abimees: u32,
}
/// Lit une fiche telle qu'elle est sur le disque. Une qui ne sert pas, ou n'a jamais servi, n'a rien à dire.
fn ranger(n: u32, f: &mut [u8], v: &Volume, m: &mut Morceau) {
    let marque = [f[0], f[1], f[2], f[3]];
    if marque == [0; 4] || marque == *b"FILE" && u16_(f, 0x16).is_some_and(|d| d & 1 == 0) {
        return;
    }
    if !reparer(f, v.secteur) || !entiere(f) || une_fiche(n, f, v.amas, m).is_none() {
        m.abimees += 1;
    }
}
fn une_fiche(n: u32, f: &[u8], amas: u64, m: &mut Morceau) -> Option<()> {
    let drapeaux = u16_(f, 0x16)?;
    // La référence entière : la table elle-même est la fiche 0, et ses suites y renvoient.
    let base = u64_(f, 0x20)?;
    let de = if base == 0 { n } else { u32::try_from(numero(base).0).ok()? };
    let mut x = Fiche { servi: u16_(f, 0x10)?, etat: 1 | (drapeaux & 2), ..Default::default() };
    for a in attributs(f) {
        match (a.genre, a.ici) {
            (0x10, Some(o)) => (x.date, x.attributs) = (secondes(u64_(o, 8)? as i64), u32_(o, 0x20)?),
            // Un nom court (« PROGRA~1 ») n'est pas un nom de plus.
            (0x30, Some(o)) if *o.get(0x41)? != 2 => {
                let (parent, servi) = numero(u64_(o, 0)?);
                let long = o[0x40] as usize;
                let nom: Vec<u16> = o.get(0x42..0x42 + long * 2)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                // Windows n'écrit jamais un tel nom : il ferait mentir le chemin.
                if nom.is_empty() || nom.iter().any(|c| [0, 47, 92].contains(c)) || nom == [46, 46] {
                    return None;
                }
                let ou = m.lettres.len();
                if nom.iter().all(|c| *c < 128) {
                    m.lettres.extend(nom.iter().map(|c| *c as u8));
                } else {
                    m.lettres.extend_from_slice(String::from_utf16_lossy(&nom).as_bytes());
                }
                m.noms.push(Nom { parent: u32::try_from(parent).ok()?, servi, long: (m.lettres.len() - ou) as u16, fiche: de, ou: ou as u64 });
            }
            // Le contenu, et les flux cachés à côté : tout prend de la place.
            (0x80, _) => x.place = x.place.saturating_add(place(&a, amas)),
            (0xC0, Some(o)) => x.marque = u32_(o, 0)?,
            _ => {}
        }
    }
    if base == 0 {
        m.fiches.push((n, x));
    } else if x.place != 0 || x.marque != 0 {
        m.suites.push((de, x.place, x.marque));
    }
    Some(())
}
/// La plus grande lecture d'un coup.
const BLOC: u64 = 1 << 20;
/// Des endroits, en octets : dans la table, sur le disque, et combien.
type Morceaux = Vec<(u64, u64, u64)>;
/// Où est la table elle-même : sa première fiche le dit, et parfois d'autres après elle. Avec, combien d'octets en ont déjà servi : la suite n'est que du hasard.
fn table(s: &dyn Source, v: &Volume) -> Rendu<(Morceaux, u64)> {
    let abime = Erreur::Illisible;
    let lire_un = |ou: u64| {
        let debut = ou / 4096 * 4096;
        let mut o = Aligne::new((v.fiche + (ou - debut) as usize).next_multiple_of(4096));
        s.lire(debut, o.o()).ok()?;
        let mut f = o.o()[(ou - debut) as usize..][..v.fiche].to_vec();
        (reparer(&mut f, v.secteur) && entiere(&f)).then_some(f)
    };
    let premiere = lire_un(v.table).ok_or(abime.clone())?;
    let data = |a: &Attribut| a.genre == 0x80 && !a.nomme && a.ici.is_none();
    let servi = attributs(&premiere).find(|a| data(a) && u64_(a.tout, 16) == Some(0)).and_then(|a| u64_(a.tout, 0x38)).filter(|n| *n > 0 && *n <= v.taille && n / v.fiche as u64 <= FICHES).ok_or(abime.clone())?;
    let mut m = vec![];
    for a in attributs(&premiere).filter(data) {
        m.extend(dans_le_disque(&a, v).ok_or(abime.clone())?);
    }
    // Une table en beaucoup de morceaux : la liste de ses autres fiches.
    let mut liste = vec![];
    if let Some(a) = attributs(&premiere).find(|a| a.genre == 0x20) {
        match a.ici {
            Some(o) => liste = o.to_vec(),
            None => {
                let long = u64_(a.tout, 0x30).filter(|n| *n <= BLOC).ok_or(abime.clone())? as usize;
                for (_, ou, n) in dans_le_disque(&a, v).ok_or(abime.clone())? {
                    // Seulement ce qui sert, même si la place annoncée est immense.
                    let combien = (n * v.amas).min((long - liste.len()).next_multiple_of(4096) as u64);
                    if combien == 0 {
                        break;
                    }
                    let mut o = Aligne::new(combien as usize);
                    s.lire(ou.ok_or(abime.clone())? * v.amas, o.o()).map_err(|_| abime.clone())?;
                    liste.extend_from_slice(o.o());
                    liste.truncate(long);
                }
            }
        }
    }
    let (mut i, mut autres) = (0, std::collections::BTreeSet::new());
    while let (Some(g), Some(l), Some(r)) = (u32_(&liste, i), u16_(&liste, i + 4), u64_(&liste, i + 16)) {
        let n = numero(r).0;
        if g == 0x80 && liste[i + 6] == 0 && n != 0 {
            autres.insert(n);
        }
        if l < 24 {
            break;
        }
        i += l as usize;
    }
    for n in autres {
        // Ces fiches-là sont toujours dans la partie déjà connue.
        let dans = n.checked_mul(v.fiche as u64).filter(|x| *x < servi).ok_or(abime.clone())?;
        let ou = m.iter().find(|(d, _, c)| (d * v.amas..(d + c) * v.amas).contains(&dans)).and_then(|(d, o, _)| o.map(|o| o * v.amas + (dans - d * v.amas))).ok_or(abime.clone())?;
        let f = lire_un(ou).ok_or(abime.clone())?;
        for a in attributs(&f).filter(data) {
            m.extend(dans_le_disque(&a, v).ok_or(abime.clone())?);
        }
        // Un million de morceaux : aucune table n'en est là.
        if m.len() > 1 << 20 {
            return Err(abime);
        }
    }
    m.sort_unstable();
    m.dedup();
    // Sans trou ni oubli : une table à moitié lue donnerait une carte fausse. Et jamais plus grande que le disque.
    let (mut attendu, mut bons) = (0u64, vec![]);
    for (d, ou, n) in m {
        let Some(ou) = ou.filter(|_| d == attendu) else { return Err(abime) };
        attendu = d + n;
        if attendu.saturating_mul(v.amas) > v.taille {
            return Err(abime);
        }
        bons.push((d * v.amas, ou * v.amas, n * v.amas));
    }
    // Deux morceaux au même endroit : les mêmes fiches seraient lues deux fois, sous deux numéros.
    let mut ou: Vec<(u64, u64)> = bons.iter().map(|b| (b.1, b.2)).collect();
    ou.sort_unstable();
    if ou.windows(2).any(|x| x[0].0 + x[0].1 > x[1].0) {
        return Err(abime);
    }
    if attendu * v.amas < servi { Err(abime) } else { Ok((bons, servi)) }
}
/// Lit la table et en fait un arbre. `dire` reçoit ce qui est lu et ce qu'il y a à lire, en octets.
pub fn lire(s: &dyn Source, racine: &str, arret: &AtomicBool, dire: &(dyn Fn(u64, u64) + Sync)) -> Rendu<Arbre> {
    let mut debut = Aligne::new(4096);
    s.lire(0, debut.o()).map_err(|_| Erreur::Illisible)?;
    let v = volume(debut.o())?;
    // Tout ce qui suit est borné par cette taille : elle doit être vraie.
    if s.taille().is_none_or(|t| v.taille > t) {
        return Err(Erreur::Illisible);
    }
    let (table, servi) = table(s, &v)?;
    let fiche = v.fiche as u64;
    let mut blocs = vec![];
    for (dans, ou, n) in table {
        // Un morceau commence toujours au début d'une fiche, sauf si un amas est plus petit qu'elle.
        if dans % fiche != 0 || n % fiche != 0 {
            return Err(Erreur::Illisible);
        }
        // Un amas entier au bout : un disque ne se lit pas par morceaux plus petits que les siens.
        let n = n.min(servi.saturating_sub(dans).next_multiple_of(v.amas.max(fiche)));
        blocs.extend((0..n.div_ceil(BLOC)).map(|i| (dans + i * BLOC, ou + i * BLOC, BLOC.min(n - i * BLOC))));
    }
    let total: u64 = blocs.iter().map(|b| b.2).sum();
    let (suivant, lus, rate) = (AtomicU64::new(0), AtomicU64::new(0), AtomicBool::new(false));
    let finis = Mutex::new(Vec::with_capacity(blocs.len()));
    std::thread::scope(|t| {
        // Un disque lit mieux d'un seul trait ; quatre lecteurs suffisent à occuper le plus rapide.
        for _ in 0..4 {
            t.spawn(|| {
                let mut o = Aligne::new(BLOC as usize);
                while let Some(b) = blocs.get(suivant.fetch_add(1, Ordering::Relaxed) as usize) {
                    if arret.load(Ordering::Relaxed) || rate.load(Ordering::Relaxed) {
                        return;
                    }
                    let o = &mut o.o()[..b.2 as usize];
                    if s.lire(b.1, o).is_err() {
                        return rate.store(true, Ordering::Relaxed);
                    }
                    let mut m = Morceau::default();
                    for (i, f) in o.chunks_exact_mut(v.fiche).enumerate() {
                        let ou = b.0 + i as u64 * fiche;
                        if ou < servi {
                            ranger((ou / fiche) as u32, f, &v, &mut m);
                        }
                    }
                    dire(lus.fetch_add(b.2, Ordering::Relaxed) + b.2, total);
                    finis.lock().unwrap_or_else(PoisonError::into_inner).push(m);
                }
            });
        }
    });
    if arret.load(Ordering::Relaxed) {
        return Err(Erreur::Arretee);
    }
    if rate.load(Ordering::Relaxed) {
        return Err(Erreur::Illisible);
    }
    assembler(finis.into_inner().unwrap_or_else(PoisonError::into_inner), racine)
}
fn assembler(finis: Vec<Morceau>, racine: &str) -> Rendu<Arbre> {
    // De la place pour les fiches qui existent, pas pour celles que la table annonce.
    let nombre = finis.iter().flat_map(|m| &m.fiches).map(|f| f.0 as usize + 1).max().unwrap_or(0);
    let abimes = finis.iter().fold(0u32, |n, m| n.saturating_add(m.abimees));
    let mut fiches = vec![Fiche::default(); nombre];
    let mut noms: Vec<Nom> = Vec::with_capacity(finis.iter().map(|m| m.noms.len()).sum());
    let mut lettres: Vec<u8> = Vec::with_capacity(finis.iter().map(|m| m.lettres.len()).sum());
    for m in &finis {
        for (n, f) in &m.fiches {
            fiches[*n as usize] = *f;
        }
    }
    for m in finis {
        for (n, place, marque) in m.suites {
            if let Some(f) = fiches.get_mut(n as usize).filter(|f| f.etat != 0) {
                (f.place, f.marque) = (f.place.saturating_add(place), f.marque | marque);
            }
        }
        let base = lettres.len() as u64;
        lettres.extend_from_slice(&m.lettres);
        // Le disque est rangé dans lui-même, sous le nom « . ».
        noms.extend(m.noms.into_iter().filter(|n| n.fiche != RACINE && fiches.get(n.fiche as usize).is_some_and(|f| f.etat != 0) && fiches.get(n.parent as usize).is_some_and(|p| p.etat & 2 != 0 && p.servi == n.servi)).map(|n| Nom { ou: n.ou + base, ..n }));
    }
    if fiches.get(RACINE as usize).is_none_or(|f| f.etat & 2 == 0) {
        return Err(Erreur::Illisible);
    }
    noms.sort_unstable_by_key(|n| (n.parent, n.ou));
    let mut a = Arbre::vide(racine);
    let mut ids = vec![0i64];
    // Un dossier n'est ouvert qu'une fois, même si la table est abîmée au point de le ranger dans lui-même.
    let mut pris = vec![false; nombre];
    pris[RACINE as usize] = true;
    let mut pile = vec![(0u32, RACINE)];
    let (mut v, mut o, mut neufs) = (vec![], vec![], vec![]);
    while let Some((d, fiche)) = pile.pop() {
        (v.clear(), o.clear(), neufs.clear());
        let premier = noms.partition_point(|n| n.parent < fiche);
        let dedans = &noms[premier..premier + noms[premier..].partition_point(|n| n.parent == fiche)];
        for n in dedans {
            let f = &fiches[n.fiche as usize];
            let dossier = f.etat & 2 != 0;
            let (_, marques) = genre(f.attributs | if dossier { 0x10 } else { 0 }, f.marque);
            let suivre = dossier && marques & LIEN == 0 && !std::mem::replace(&mut pris[n.fiche as usize], true);
            let marques = if dossier && marques == EN_LIGNE { 0 } else { marques };
            v.push(Vu { taille: if dossier { 0 } else { f.place }, nom: o.len() as u32, long: n.long, marques, date: f.date, dossier: suivre, id: n.fiche as i64 | (f.servi as i64) << 48, contenu: 0 });
            o.extend_from_slice(&lettres[n.ou as usize..n.ou as usize + n.long as usize]);
            ids.push(if dossier { 0 } else { n.fiche as i64 + 1 });
        }
        a.remplir(d, &v, &o, &mut neufs);
        pile.extend(neufs.iter().map(|(x, i)| (*x, dedans[*i as usize].fiche)));
    }
    let magasin = std::env::var("SystemRoot").ok().and_then(|w| a.exact(&format!("{w}\\WinSxS"))).filter(|m| *m != 0);
    a.dedoubler(&ids, magasin);
    a.finir();
    (a.complet, a.table, a.abimes) = (abimes == 0, true, abimes);
    Ok(a)
}
/// La fiche du disque lui-même.
const RACINE: u32 = 5;

/// Ce disque a-t-il une table à lire ? Sans aucun droit particulier.
pub fn possible(racine: &str) -> bool {
    let mut o = [0u16; 32];
    unsafe { GetVolumeInformationW(&HSTRING::from(racine), None, None, None, None, Some(&mut o)).is_ok() && String::from_utf16_lossy(&o).trim_end_matches('\0') == "NTFS" }
}
/// Lit la table d'un vrai disque. Demande les droits d'administrateur. Le total est comparé à ce que dit Windows : trop loin, il est refusé.
pub fn disque(racine: &str, arret: &AtomicBool, dire: &(dyn Fn(u64, u64) + Sync)) -> Rendu<Arbre> {
    let f = std::fs::File::open(format!("\\\\.\\{}", racine.trim_end_matches('\\'))).map_err(|_| Erreur::Droits)?;
    let mut a = lire(&f, racine, arret, dire)?;
    let (utilise, _, _) = crate::lire::place(racine).ok_or(Erreur::Illisible)?;
    let lu = a.compte().0;
    if !plausible(lu, utilise) {
        return Err(Erreur::Total(lu, utilise));
    }
    a.complet &= crate::lire::ecart_normal(utilise.saturating_sub(lu), utilise);
    Ok(a)
}
/// Le disque change pendant qu'il est lu, et un peu de place reste hors de la table des fichiers. S'il en manque plus d'un dixième, la lecture ordinaire vaut mieux.
fn plausible(lu: u64, utilise: u64) -> bool {
    lu <= utilise + utilise / 50 + (1 << 30) && lu + utilise / 10 + (1 << 30) >= utilise
}

#[cfg(test)]
mod essais {
    use super::*;
    const F: usize = 1024;
    const A: usize = 4096;
    fn aligner(v: &mut Vec<u8>) {
        v.resize(v.len().next_multiple_of(8), 0);
    }
    fn ici(genre: u32, nom: &str, contenu: &[u8]) -> Vec<u8> {
        let mut v = vec![0u8; 24];
        v[..4].copy_from_slice(&genre.to_le_bytes());
        let n: Vec<u8> = nom.encode_utf16().flat_map(u16::to_le_bytes).collect();
        (v[9], v[10]) = ((n.len() / 2) as u8, 24);
        v.extend(n);
        aligner(&mut v);
        let ou = v.len() as u16;
        v[16..20].copy_from_slice(&(contenu.len() as u32).to_le_bytes());
        v[20..22].copy_from_slice(&ou.to_le_bytes());
        v.extend_from_slice(contenu);
        aligner(&mut v);
        let long = v.len() as u32;
        v[4..8].copy_from_slice(&long.to_le_bytes());
        v
    }
    /// Un contenu rangé ailleurs. `morceaux` : (amas, combien) ; `None` : un trou.
    fn loin(genre: u32, nom: &str, drapeaux: u16, premier: u64, morceaux: &[(Option<i64>, u64)], tailles: (u64, u64), vraie: Option<u64>) -> Vec<u8> {
        let mut v = vec![0u8; if vraie.is_some() { 72 } else { 64 }];
        v[..4].copy_from_slice(&genre.to_le_bytes());
        v[8] = 1;
        let n: Vec<u8> = nom.encode_utf16().flat_map(u16::to_le_bytes).collect();
        (v[9], v[10]) = ((n.len() / 2) as u8, v.len() as u8);
        v[12..14].copy_from_slice(&drapeaux.to_le_bytes());
        v[16..24].copy_from_slice(&premier.to_le_bytes());
        let amas: u64 = morceaux.iter().map(|m| m.1).sum();
        v[24..32].copy_from_slice(&(premier + amas).wrapping_sub(1).to_le_bytes());
        if premier == 0 {
            v[40..48].copy_from_slice(&tailles.0.to_le_bytes());
            v[48..56].copy_from_slice(&tailles.1.to_le_bytes());
            v[56..64].copy_from_slice(&tailles.1.to_le_bytes());
        }
        if let Some(t) = vraie {
            // Seize amas par bloc compressé, comme Windows.
            v[34] = 4;
            v[64..72].copy_from_slice(&t.to_le_bytes());
        }
        v.extend(n);
        aligner(&mut v);
        let ou = v.len() as u16;
        v[32..34].copy_from_slice(&ou.to_le_bytes());
        let mut avant = 0;
        for (o, n) in morceaux {
            match o {
                Some(o) => {
                    v.push(0x44);
                    v.extend_from_slice(&(*n as u32).to_le_bytes());
                    v.extend_from_slice(&((o - avant) as i32).to_le_bytes());
                    avant = *o;
                }
                None => {
                    v.push(0x04);
                    v.extend_from_slice(&(*n as u32).to_le_bytes());
                }
            }
        }
        v.push(0);
        aligner(&mut v);
        let long = v.len() as u32;
        v[4..8].copy_from_slice(&long.to_le_bytes());
        v
    }
    const DATE: i64 = 133_000_000_000_000_000;
    fn base(attributs: u32) -> Vec<u8> {
        let mut o = [0u8; 48];
        for i in 0..4 {
            o[i * 8..i * 8 + 8].copy_from_slice(&DATE.to_le_bytes());
        }
        o[32..36].copy_from_slice(&attributs.to_le_bytes());
        ici(0x10, "", &o)
    }
    fn nom(parent: u64, servi: u16, nom: &str, espace: u8, dossier: bool) -> Vec<u8> {
        let mut o = vec![0u8; 0x42];
        o[..8].copy_from_slice(&(parent | (servi as u64) << 48).to_le_bytes());
        for i in 1..5 {
            o[i * 8..i * 8 + 8].copy_from_slice(&DATE.to_le_bytes());
        }
        o[0x38..0x3C].copy_from_slice(&(if dossier { 0x1000_0000u32 } else { 0x20 }).to_le_bytes());
        let n: Vec<u8> = nom.encode_utf16().flat_map(u16::to_le_bytes).collect();
        (o[0x40], o[0x41]) = ((n.len() / 2) as u8, espace);
        o.extend(n);
        ici(0x30, "", &o)
    }
    fn fiche(n: u32, servi: u16, drapeaux: u16, de: u64, v: &[Vec<u8>]) -> Vec<u8> {
        let mut f = vec![0u8; 56];
        f[..4].copy_from_slice(b"FILE");
        (f[4], f[6]) = (48, 3);
        f[16..18].copy_from_slice(&servi.to_le_bytes());
        (f[18], f[20]) = (1, 56);
        f[22..24].copy_from_slice(&drapeaux.to_le_bytes());
        f[28..32].copy_from_slice(&(F as u32).to_le_bytes());
        f[32..40].copy_from_slice(&de.to_le_bytes());
        f[44..48].copy_from_slice(&n.to_le_bytes());
        for (i, a) in v.iter().enumerate() {
            let ou = f.len();
            f.extend_from_slice(a);
            f[ou + 14..ou + 16].copy_from_slice(&(i as u16).to_le_bytes());
        }
        f.extend_from_slice(&[0xFF, 0xFF, 0xFF, 0xFF, 0, 0, 0, 0]);
        let fin = f.len() as u32;
        assert!(f.len() <= F, "fiche {n} trop pleine");
        f[24..28].copy_from_slice(&fin.to_le_bytes());
        f.resize(F, 0);
        f[48..50].copy_from_slice(&[7, 0]);
        for i in 1..3 {
            let bout = i * 512 - 2;
            (f[48 + i * 2], f[49 + i * 2]) = (f[bout], f[bout + 1]);
            (f[bout], f[bout + 1]) = (7, 0);
        }
        f
    }
    fn dossier(n: u32, parent: u64, s: &str) -> Vec<u8> {
        fiche(n, 1, 3, 0, &[base(0), nom(parent, if parent == 5 { 5 } else { 1 }, s, 1, true), ici(0x90, "$I30", &racine_index())])
    }
    fn racine_index() -> Vec<u8> {
        let mut o = vec![0u8; 48];
        o[0] = 0x30;
        o[4] = 1;
        o[8..12].copy_from_slice(&4096u32.to_le_bytes());
        o[12] = 1;
        (o[16], o[20], o[24]) = (16, 32, 32);
        (o[40], o[44]) = (16, 2);
        o
    }
    fn debut(amas: u64, table: u64) -> Vec<u8> {
        let mut o = vec![0u8; 512];
        o[..3].copy_from_slice(&[0xEB, 0x52, 0x90]);
        o[3..11].copy_from_slice(b"NTFS    ");
        o[11..13].copy_from_slice(&512u16.to_le_bytes());
        o[13] = 8;
        o[0x15] = 0xF8;
        o[0x24..0x28].copy_from_slice(&[0x80, 0, 0x80, 0]);
        o[0x28..0x30].copy_from_slice(&(amas * 8 - 1).to_le_bytes());
        o[0x30..0x38].copy_from_slice(&table.to_le_bytes());
        o[0x38..0x40].copy_from_slice(&2u64.to_le_bytes());
        o[0x40] = -10i8 as u8;
        o[0x44] = 1;
        o[0x48..0x50].copy_from_slice(&0x1234_5678u64.to_le_bytes());
        o[510..].copy_from_slice(&[0x55, 0xAA]);
        o
    }
    /// L'image d'un petit disque, avec tous les pièges. La table est en trois morceaux, le dernier annoncé par une autre fiche et rangé avant les autres.
    fn image() -> Vec<u8> {
        faire_image(true)
    }
    /// `dur` : avec une table annoncée par deux fiches, et une fiche coupée au milieu d'une écriture.
    fn faire_image(dur: bool) -> Vec<u8> {
        let amas = 512u64;
        let mut o = vec![0u8; amas as usize * A];
        o[..512].copy_from_slice(&debut(amas, 20));
        let fin = o.len() - 512;
        let copie = o[..512].to_vec();
        o[fin..].copy_from_slice(&copie);
        // Fiches 0 à 15 en 20, 16 à 23 en 40, 24 à 31 en 10.
        let ou = |n: usize| if n < 16 { 20 * A + n * F } else if n < 24 { 40 * A + (n - 16) * F } else { 10 * A + (n - 24) * F };
        let mut liste = vec![0u8; 32];
        liste[..4].copy_from_slice(&0x80u32.to_le_bytes());
        (liste[4], liste[7]) = (32, 26);
        liste[16..24].copy_from_slice(&(1u64 << 48).to_le_bytes());
        let mut suite = liste.clone();
        suite[8] = 6;
        suite[16..24].copy_from_slice(&(15u64 | 1 << 48).to_le_bytes());
        liste.extend(suite);
        let taille = 32 * F as u64;
        let systeme = |n: u32, s: &str, prend: u64| fiche(n, n.max(1) as u16, 1, 0, &[base(6), nom(5, 5, s, 3, false), loin(0x80, "", 0, 0, &[(Some(100 + n as i64 * 4), prend / A as u64)], (prend, prend), None)]);
        let mut poser = |n: usize, f: Vec<u8>| o[ou(n)..ou(n) + F].copy_from_slice(&f);
        poser(0, if dur {
            fiche(0, 1, 1, 0, &[base(6), ici(0x20, "", &liste), nom(5, 5, "$MFT", 3, false), loin(0x80, "", 0, 0, &[(Some(20), 4), (Some(40), 2)], (taille, taille), None)])
        } else {
            fiche(0, 1, 1, 0, &[base(6), nom(5, 5, "$MFT", 3, false), loin(0x80, "", 0, 0, &[(Some(20), 4), (Some(40), 2), (Some(10), 2)], (taille, taille), None)])
        });
        poser(1, systeme(1, "$MFTMirr", 4096));
        poser(2, systeme(2, "$LogFile", 8192));
        // Les endroits abîmés : le disque entier annoncé, rien de pris, et aucune marque pour le dire.
        poser(8, fiche(8, 8, 1, 0, &[base(6), nom(5, 5, "$BadClus", 3, false), ici(0x80, "", b""), loin(0x80, "$Bad", 0, 0, &[(None, amas)], (amas * A as u64, amas * A as u64), None)]));
        poser(5, fiche(5, 5, 3, 0, &[base(6), nom(5, 5, ".", 3, true), ici(0x90, "$I30", &racine_index())]));
        if dur {
            poser(15, fiche(15, 1, 1, 1 << 48, &[loin(0x80, "", 0, 6, &[(Some(10), 2)], (0, 0), None)]));
        }
        poser(16, dossier(16, 5, "Vidéos"));
        // Deux noms, dont un court qui ne compte pas ; et un flux caché.
        poser(17, fiche(17, 1, 1, 0, &[base(0x20), nom(16, 1, "Un long nom de film.mkv", 1, false), nom(16, 1, "UNLONG~1.MKV", 2, false), loin(0x80, "", 0, 0, &[(Some(200), 25)], (102_400, 100_000), None), loin(0x80, "note", 0, 0, &[(Some(230), 1)], (4096, 10), None)]));
        // Le même fichier, à deux endroits : le deuxième nom est dans une autre fiche.
        poser(18, fiche(18, 1, 1, 0, &[base(0x20), nom(24, 1, "partagé.bin", 1, false), loin(0x80, "", 0, 0, &[(Some(240), 10)], (40_960, 40_960), None)]));
        poser(19, fiche(19, 1, 1, 18 | 1 << 48, &[nom(5, 5, "partagé.bin", 1, false)]));
        // À trous : un gigaoctet annoncé, huit kilooctets pris.
        poser(20, fiche(20, 1, 1, 0, &[base(0x220), nom(5, 5, "trous.bin", 3, false), loin(0x80, "", 0x8000, 0, &[(Some(260), 2), (None, 262_142)], (1 << 30, 1 << 30), Some(8192))]));
        // Effacé : sa fiche reste, mais il n'est plus là.
        poser(21, fiche(21, 2, 0, 0, &[base(0x20), nom(5, 5, "efface.bin", 3, false), loin(0x80, "", 0, 0, &[(Some(270), 5)], (20_480, 20_480), None)]));
        // Tout petit : il tient dans la fiche.
        poser(22, fiche(22, 1, 1, 0, &[base(0x20), nom(16, 1, "petit.txt", 3, false), ici(0x80, "", b"bonjour")]));
        let mut coupee = fiche(23, 1, 1, 0, &[base(0x20), nom(5, 5, "coupee.bin", 3, false), loin(0x80, "", 0, 0, &[(Some(280), 5)], (20_480, 20_480), None)]);
        coupee[1023] = 9;
        if dur {
            poser(23, coupee);
        }
        poser(24, dossier(24, 16, "dedans"));
        // Une jonction : un dossier où il n'y a rien à lire.
        poser(25, fiche(25, 1, 3, 0, &[base(0x400), nom(5, 5, "Raccourci", 3, true), ici(0x90, "$I30", &racine_index()), ici(0xC0, "", &[3, 0, 0, 0xA0, 0, 0, 0, 0])]));
        // Son dossier a été effacé, et sa fiche resservie à un autre.
        poser(26, fiche(26, 1, 1, 0, &[base(0x20), nom(24, 9, "orphelin.bin", 3, false), loin(0x80, "", 0, 0, &[(Some(290), 5)], (20_480, 20_480), None)]));
        // Deux dossiers rangés l'un dans l'autre : jamais atteints, et la lecture se finit.
        poser(27, dossier(27, 28, "rond"));
        poser(28, dossier(28, 27, "carré"));
        // Un gros fichier en ligne seulement.
        poser(29, fiche(29, 1, 1, 0, &[base(0x40_0620), nom(5, 5, "en ligne.mov", 3, false), loin(0x80, "", 0x8000, 0, &[(None, 100)], (409_600, 409_600), Some(0)), ici(0xC0, "", &[0x1A, 0x90, 0, 0x90, 0, 0, 0, 0])]));
        o
    }
    fn sans(_: u64, _: u64) {}
    #[test]
    fn une_image() {
        let o = image();
        let a = lire(&o, "Z:\\", &AtomicBool::new(false), &sans).unwrap();
        let taille = |c: &str| {
            let (d, n) = c.rsplit_once('\\').unwrap();
            let (v, _, _) = a.dedans(a.exact(&format!("Z:\\{d}")).unwrap(), 99);
            v.into_iter().find(|x| x.nom == n).unwrap_or_else(|| panic!("{c}"))
        };
        assert_eq!(taille("Vidéos\\Un long nom de film.mkv").taille, 102_400 + 4096);
        assert_eq!((taille("Vidéos\\petit.txt").taille, taille("\\trous.bin").taille, taille("\\$MFT").taille), (0, 8192, 32 * 1024));
        // Le nom le moins profond garde la place.
        assert!(taille("\\partagé.bin").taille == 40_960 && taille("Vidéos\\dedans\\partagé.bin").double);
        assert!(taille("\\Raccourci").lien && taille("\\Raccourci").dossier.is_none());
        assert!(taille("\\en ligne.mov").en_ligne && taille("\\en ligne.mov").taille == 0);
        assert_eq!(a.compte(), (106_496 + 8192 + 32_768 + 40_960 + 4096 + 8192, 11));
        assert_eq!(taille("\\$BadClus").taille, 0, "la liste des endroits abîmés annonce tout le disque, et ne prend rien");
        for n in ["efface.bin", "coupee.bin", "orphelin.bin", "rond", "UNLONG~1.MKV"] {
            assert_eq!(a.chercher(&crate::chercher::mots(n), Default::default(), 9).1, 0, "{n}");
        }
        assert!((a.complet, a.abimes) == (false, 1) && a.objet(1).date == secondes(DATE) as i64, "une fiche coupée : comptée, et la carte n'est pas dite complète");
        assert_eq!(lire(&o, "Z:\\", &AtomicBool::new(true), &sans).err(), Some(Erreur::Arretee));
        // La même, plus simple : 7-Zip la lit aussi, et y voit les mêmes fichiers.
        let simple = lire(&faire_image(false), "Z:\\", &AtomicBool::new(false), &sans).unwrap();
        assert_eq!((simple.compte(), simple.complet, simple.abimes), (a.compte(), true, 0));
    }
    /// Un vrai disque, celui de Windows : la seule preuve que la lecture tient hors des images faites ici. Demande les droits d'administrateur.
    #[test]
    #[ignore = "lit le disque de Windows, en administrateur"]
    fn vrai_disque() {
        let racine = format!("{}\\", std::env::var("SystemDrive").unwrap());
        let t = std::time::Instant::now();
        let a = disque(&racine, &AtomicBool::new(false), &sans).unwrap();
        let (utilise, _, _) = crate::lire::place(&racine).unwrap();
        println!("{racine} : {} octets et {} fichiers dans la table, {utilise} octets d'après Windows, {} fiches abîmées, complet : {}, {} ms", a.compte().0, a.compte().1, a.abimes, a.complet, t.elapsed().as_millis());
        assert!(a.exact(&format!("{racine}Windows\\System32")).is_some());
    }
    /// Une table abîmée est refusée, ou lue en partie ; elle ne fait jamais tomber le programme.
    #[test]
    fn abimee() {
        let bonne = image();
        assert_eq!(lire(&vec![0u8; 8192], "Z:\\", &AtomicBool::new(false), &sans).err(), Some(Erreur::PasNtfs));
        assert_eq!(lire(&bonne[..100 * 1024].to_vec(), "Z:\\", &AtomicBool::new(false), &sans).err(), Some(Erreur::Illisible));
        // Des octets changés au hasard, toujours les mêmes : dans le début du disque et dans les fiches.
        let mut n = 12345u64;
        let mut hasard = |m: usize| {
            n ^= n << 13;
            n ^= n >> 7;
            n ^= n << 17;
            n as usize % m
        };
        for _ in 0..3000 {
            let mut o = bonne.clone();
            for _ in 0..1 + hasard(6) {
                let ou = match hasard(4) { 0 => hasard(512), 1 => 20 * A + hasard(4 * A), 2 => 40 * A + hasard(2 * A), _ => 10 * A + hasard(2 * A) };
                o[ou] = hasard(256) as u8;
            }
            if let Ok(a) = lire(&o, "Z:\\", &AtomicBool::new(false), &sans) {
                let _ = (a.plus_gros(0, 9), a.dedans(0, 9), crate::carte::Carte::new(&a, 0, crate::carte::Cadre::de(500.0, 300.0), None));
            }
        }
        assert!(plausible(95, 100) && plausible(2 << 40, (2 << 40) + (60 << 30)) && !plausible(1 << 40, 2 << 40) && !plausible(3 << 40, 2 << 40));
        // Trois téraoctets lus sur quatre : ce n'est plus « ce qui sert à ranger le disque ».
        assert!(!plausible(3010 << 30, 4000 << 30));
        use crate::lire::ecart_normal;
        assert!(ecart_normal(2 << 30, 500 << 30) && !ecart_normal(20 << 30, 500 << 30) && !ecart_normal(40 << 30, 4000 << 30) && ecart_normal(0, 0));
    }
    /// Un nom impossible, une fiche sans fin, une marque inconnue : chacune est comptée ; une fiche vide ou effacée ne l'est pas.
    #[test]
    fn fiches_abimees() {
        let essai = |f: &dyn Fn(&mut [u8])| {
            let mut o = faire_image(false);
            f(&mut o);
            lire(&o, "Z:\\", &AtomicBool::new(false), &sans).map(|a| (a.complet, a.abimes))
        };
        let ou = 40 * A + 6 * F;
        assert_eq!(essai(&|_| ()), Ok((true, 0)));
        assert_eq!(essai(&|o| o[ou..ou + 4].copy_from_slice(b"BAAD")), Ok((false, 1)));
        assert_eq!(essai(&|o| o[ou + 0x18..ou + 0x1A].copy_from_slice(&[60, 0])), Ok((false, 1)), "coupée avant sa fin");
        assert_eq!(essai(&|o| o[ou..ou + F].copy_from_slice(&fiche(22, 1, 1, 0, &[base(0x20), nom(5, 5, "..\\..\\Windows", 3, false)]))), Ok((false, 1)));
        assert_eq!(essai(&|o| o[ou..ou + F].fill(0)), Ok((true, 0)));
    }
    /// Une clé USB fabriquée exprès : rien de ce qu'elle annonce ne fait prendre plus qu'un mégaoctet d'un coup, ni lire plus que le disque.
    #[test]
    fn memoire_bornee() {
        struct Compte(Vec<u8>, AtomicU64);
        impl Source for Compte {
            fn lire(&self, ou: u64, o: &mut [u8]) -> std::io::Result<()> {
                self.1.fetch_max(o.len() as u64, Ordering::Relaxed);
                self.0.lire(ou, o)
            }
            // Autant qu'il l'annonce : ici, seules les autres bornes le retiennent.
            fn taille(&self) -> Option<u64> {
                Some(u64_(&self.0, 0x28)? * 512)
            }
        }
        let t = 32 * F as u64;
        let essai = |f: Vec<u8>, total: Option<u64>| {
            let mut o = faire_image(false);
            if let Some(n) = total {
                o[0x28..0x30].copy_from_slice(&n.to_le_bytes());
            }
            o[20 * A..20 * A + F].copy_from_slice(&f);
            let s = Compte(o, 0.into());
            let r = lire(&s, "Z:\\", &AtomicBool::new(false), &sans);
            assert!(s.1.load(Ordering::Relaxed) <= BLOC, "{} octets d'un coup", s.1.load(Ordering::Relaxed));
            r.map(|a| a.compte().1)
        };
        let trois = [(Some(20), 4), (Some(40), 2), (Some(10), 2)];
        let premiere = |v: &[Vec<u8>]| fiche(0, 1, 1, 0, &[vec![base(6)], v.to_vec()].concat());
        let table = |m: &[(Option<i64>, u64)], n: u64| loin(0x80, "", 0, 0, m, (n, n), None);
        // La liste des autres fiches, annoncée sur 700 000 amas pour 64 octets utiles : sur ce petit disque, puis sur un qui se dit immense.
        let liste = loin(0x20, "", 0, 0, &[(Some(20), 700_000)], (4096, 64), None);
        assert_eq!(essai(premiere(&[liste.clone(), table(&trois, t)]), None), Err(Erreur::Illisible));
        assert!(essai(premiere(&[liste, table(&trois, t)]), Some(1 << 40)).is_ok());
        // Une table plus grande que le disque, puis une de cent millions de fiches sur un disque qui se dit immense.
        assert_eq!(essai(premiere(&[table(&[(Some(20), 4_000_000)], 4_000_000 * A as u64)]), None), Err(Erreur::Illisible));
        assert_eq!(essai(premiere(&[table(&[(Some(20), 40_000_000)], 40_000_000 * A as u64)]), Some(1 << 40)), Err(Erreur::Illisible));
        // Annoncée plus longue que ses morceaux.
        assert_eq!(essai(premiere(&[table(&trois, t * 2)]), None), Err(Erreur::Illisible));
        assert_eq!(essai(premiere(&[table(&trois, t)]), None), Ok(10));
    }
    /// Un disque qui se dit plus grand qu'il n'est, et une table dont deux morceaux sont au même endroit.
    #[test]
    fn la_vraie_taille() {
        let lu = |o: &Vec<u8>| lire(o, "Z:\\", &AtomicBool::new(false), &sans).map(|a| a.compte().1);
        let bonne = faire_image(false);
        let mut o = bonne.clone();
        o[0x28..0x30].copy_from_slice(&(512 * 8u64 + 1).to_le_bytes());
        assert_eq!((lu(&bonne), lu(&o)), (Ok(11), Err(Erreur::Illisible)));
        let t = 32 * F as u64;
        let table = |m: &[(Option<i64>, u64)]| {
            let mut o = bonne.clone();
            o[20 * A..20 * A + F].copy_from_slice(&fiche(0, 1, 1, 0, &[base(6), nom(5, 5, "$MFT", 3, false), loin(0x80, "", 0, 0, m, (t, t), None)]));
            lu(&o)
        };
        assert_eq!(table(&[(Some(20), 4), (Some(40), 2), (Some(10), 2)]), Ok(11));
        for m in [[(Some(20), 4), (Some(40), 2), (Some(40), 2)], [(Some(20), 4), (Some(23), 2), (Some(10), 2)], [(Some(20), 4), (Some(40), 2), (Some(39), 2)]] {
            assert_eq!(table(&m), Err(Erreur::Illisible), "{m:?}");
        }
        // Une image rangée dans un fichier : sa taille est celle du fichier.
        let b = crate::lire::Bac::new("taille");
        b.ecrire("image.bin", 70_000);
        assert_eq!(std::fs::File::open(b.0.join("image.bin")).unwrap().taille(), Some(70_000));
    }
    /// Écrit l'image dans un fichier, pour qu'un autre programme (7-Zip) la lise aussi.
    #[test]
    #[ignore = "écrit OPTI_IMAGE"]
    fn montrer_image() {
        std::fs::write(std::env::var("OPTI_IMAGE").unwrap(), faire_image(false)).unwrap();
    }
    /// Une table aussi grande que celle d'un vrai disque, relue sans la mémoire de Windows : `OPTI_IMAGE` dit où l'écrire, `OPTI_FICHES` combien.
    #[test]
    #[ignore = "écrit plus d'un gigaoctet"]
    fn mesure() {
        use std::io::Write;
        use std::os::windows::fs::OpenOptionsExt;
        let ou = std::env::var("OPTI_IMAGE").unwrap();
        let n: u32 = std::env::var("OPTI_FICHES").unwrap().parse().unwrap();
        let n = n.next_multiple_of(4);
        let taille = n as u64 * F as u64;
        let mut f = std::io::BufWriter::with_capacity(8 << 20, std::fs::File::create(&ou).unwrap());
        let mut tete = vec![0u8; 16 * A];
        tete[..512].copy_from_slice(&debut(16 + taille / A as u64 + 8, 16));
        f.write_all(&tete).unwrap();
        for i in 0..n {
            f.write_all(&match i {
                0 => fiche(0, 1, 1, 0, &[base(6), nom(5, 5, "$MFT", 3, false), loin(0x80, "", 0, 0, &[(Some(16), taille / A as u64)], (taille, taille), None)]),
                5 => fiche(5, 5, 3, 0, &[base(6), nom(5, 5, ".", 3, true)]),
                1..16 => fiche(i, 1, 0, 0, &[]),
                // Un dossier pour sept fichiers, comme sur ce PC, chacun dans un dossier d'avant.
                _ if i % 8 == 0 => dossier(i, if i < 80 { 5 } else { (i / 8 / 3 * 8).max(16) as u64 }, &format!("dossier {i}")),
                _ => fiche(i, 1, 1, 0, &[base(0x20), nom((i / 8 * 8) as u64, if i < 16 { 5 } else { 1 }, &format!("un fichier au nom ordinaire {i}.bin"), 1, false), nom((i / 8 * 8) as u64, 1, "UNFICH~1.BIN", 2, false), loin(0x80, "", 0, 0, &[(Some(16), 3)], (12_288, 12_000), None)]),
            }).unwrap();
        }
        f.write_all(&vec![0u8; 8 * A]).unwrap();
        f.into_inner().unwrap().sync_all().unwrap();
        for _ in 0..4 {
            // FILE_FLAG_NO_BUFFERING : ce que donne le disque, pas ce que Windows a gardé.
            let f = std::fs::File::options().read(true).custom_flags(0x2000_0000).open(&ou).unwrap();
            let t = std::time::Instant::now();
            let a = lire(&f, "Z:\\", &AtomicBool::new(false), &sans).unwrap();
            println!("{} Mo de table : {:.2} s, {} fichiers", taille >> 20, t.elapsed().as_secs_f32(), a.compte().1);
        }
        std::fs::remove_file(&ou).unwrap();
    }
}
