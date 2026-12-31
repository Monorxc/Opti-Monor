//! Supprimer ce que la personne a coché, et le remettre.
//!
//! Dans l'ordre : tout est cherché à nouveau, et ce qui n'est plus trouvé n'est pas touché ; le registre et les tâches sont écrits dans la sauvegarde, puis relus ; ensuite seulement, on supprime. Pas de sauvegarde : rien n'est supprimé.
use crate::lieux::sous;
use crate::noms::{sans_version, simple};
use crate::programmes::{self, Origine, Programme};
use crate::refus::{self, Autres, Refus, SERVICES};
use crate::registre::{cles_reg, en_reg, lire_reg, octets_reg, Arbre, Plate, Valeur};
use crate::restes::{chercher, Empreinte, Genre, Reste};
use crate::taches::{self, Tache};
use crate::{coffre, corbeille, dire, processus, Lieux};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
use windows::Win32::Storage::FileSystem::{FILE_SHARE_READ, FILE_SHARE_WRITE};
use windows::Win32::Foundation::ERROR_SERVICE_DOES_NOT_EXIST;
use windows::Win32::System::Services::*;
use windows_core::HSTRING;

#[derive(Clone, Debug, PartialEq)]
pub enum Suite {
    Fait,
    /// Pas supprimé, parce qu'on refuse.
    Refuse(Refus),
    /// Pas supprimé : ce que Windows en dit.
    Rate(String),
}
/// Les noms des fichiers d'une sauvegarde : le registre, les tâches, le programme, et les droits des clés, qu'un fichier .reg ne sait pas dire. La partie de tout le PC, écrite avec l'autorisation de Windows, est dans le coffre, à part de celle du compte.
pub(crate) fn noms(droits: bool) -> [&'static str; 4] {
    if droits { ["registre-pc.reg", "taches-pc.txt", "programme-pc.txt", "droits-pc.txt"] } else { ["registre-compte.reg", "taches-compte.txt", "programme-compte.txt", "droits-compte.txt"] }
}
/// `droits` : ne s'occupe que de ce qui touche tout le PC, ou que de ce qui est au compte. Rend une réponse par élément demandé, dans le même ordre.
/// `sauvegarde` : un dossier à lui, qui existe déjà. Avec `droits`, celui de `coffre::neuf`, et aucun autre.
pub fn supprimer(e: &Empreinte, voulus: &[Reste], forcer: bool, droits: bool, l: &Lieux, sauvegarde: &Path, suite: &mut dyn FnMut(usize)) -> Result<Vec<Suite>, String> {
    let _coffre = droits.then(|| coffre::verifier(sauvegarde, l)).transpose()?;
    let non = AtomicBool::new(false);
    let trouves = chercher(e, l, forcer, &non).map_err(|x| if x == Refus::Illisible { "la liste des programmes ne se lit pas" } else { "refusé" })?.trouves;
    let mut r: Vec<Suite> = voulus
        .iter()
        .map(|v| match trouves.iter().find(|x| x.memes(v)) {
            Some(x) if x.droits != droits => Suite::Refuse(Refus::Inconnu),
            // Il contient maintenant une sauvegarde, un autre programme est arrivé... : la personne n'a pas dit oui à ça, même si elle avait déjà un doute.
            Some(x) if x.niveau > v.niveau || x.plus_douteux(v) => Suite::Refuse(Refus::Change),
            Some(_) => Suite::Fait,
            None => Suite::Refuse(Refus::Absent),
        })
        .collect();
    // La sauvegarde.
    let (mut arbres, mut t): (Vec<Arbre>, Vec<Tache>) = (vec![], vec![]);
    let toutes = if voulus.iter().any(|v| v.genre == Genre::Tache) { taches::lire(l).map_err(|m| format!("la liste des tâches ne se lit pas ({m})"))? } else { vec![] };
    for (v, x) in voulus.iter().zip(r.iter_mut()).filter(|x| *x.1 == Suite::Fait) {
        let a = match v.genre {
            Genre::Cle => l.registre.arbre(&v.chemin),
            Genre::Service => l.registre.arbre(&format!("{SERVICES}\\{}", v.chemin)),
            Genre::Demarrage => l.registre.feuille(&v.chemin, &v.valeur),
            Genre::Tache => {
                match toutes.iter().find(|t| t.chemin == v.chemin) {
                    Some(y) => t.push(y.clone()),
                    None => *x = Suite::Refuse(Refus::Absent),
                }
                continue;
            }
            _ => continue,
        };
        match a {
            Ok(a) => arbres.push(a),
            Err(m) => *x = Suite::Rate(m),
        }
    }
    let [reg, tac, pro, dro] = noms(droits);
    // Gardés ouverts jusqu'au bout : personne n'y écrit pendant qu'on supprime.
    let mut tenus = vec![];
    if !arbres.is_empty() || !t.is_empty() {
        tenus.push(ecrire(&sauvegarde.join(pro), carte(&e.programme, voulus, l)?.as_bytes())?);
    }
    if !arbres.is_empty() {
        let texte = en_reg(&arbres);
        tenus.push(ecrire(&sauvegarde.join(reg), &octets_reg(&texte))?);
        if relire(&sauvegarde.join(reg)).and_then(|o| lire_reg(&o)).filter(|t| cles_reg(t).is_some()) != Some(texte) {
            return Err("la sauvegarde du registre ne se relit pas".into());
        }
        let mut v = vec![];
        arbres.iter().for_each(|a| a.parcourir(&mut |a| if !a.droits.is_empty() { v.push((a.chemin.clone(), a.droits.clone())) }));
        if !v.is_empty() {
            tenus.push(ecrire(&sauvegarde.join(dro), &octets_paires(v.iter().map(|x| (x.0.as_str(), x.1.as_str()))))?);
            if relire(&sauvegarde.join(dro)).and_then(|o| lire_paires(&o)) != Some(v) {
                return Err("la sauvegarde du registre ne se relit pas".into());
            }
        }
    }
    if !t.is_empty() {
        tenus.push(ecrire(&sauvegarde.join(tac), &octets_paires(t.iter().map(|t| (t.chemin.as_str(), t.xml.as_str()))))?);
        if relire(&sauvegarde.join(tac)).and_then(|o| lire_taches(&o)) != Some(t) {
            return Err("la sauvegarde des tâches ne se relit pas".into());
        }
    }
    // Ce qui lance le programme d'abord, ses dossiers ensuite, et sa ligne dans la liste de Windows en dernier : tant qu'il reste un dossier, elle sert encore à le désinstaller.
    let sa_ligne = |v: &Reste| v.genre == Genre::Cle && v.chemin.eq_ignore_ascii_case(&e.programme.cle);
    let rang = |v: &Reste| if sa_ligne(v) { Some(9) } else { [Genre::Tache, Genre::Service, Genre::Demarrage, Genre::Raccourci, Genre::Cle, Genre::Dossier].iter().position(|x| *x == v.genre) };
    let mut ordre: Vec<usize> = (0..voulus.len()).filter(|i| r[*i] == Suite::Fait).collect();
    ordre.sort_by_key(|i| rang(&voulus[*i]));
    for (n, i) in ordre.into_iter().enumerate() {
        suite(n);
        // La taille d'aujourd'hui, pas celle que la personne a vue.
        let octets = trouves.iter().find(|x| x.memes(&voulus[i])).and_then(|x| x.octets);
        r[i] = if sa_ligne(&voulus[i]) && dossier_reste(e, voulus, l) { Suite::Refuse(Refus::DossierReste) } else { un(&voulus[i], octets, &e.programme, l) };
    }
    Ok(r)
}
/// Un dossier qu'il a déclaré, ou qu'on vient d'essayer de supprimer, est-il encore là ? Un dossier qui n'est pas qu'à lui ne compte pas : il restera toujours.
fn dossier_reste(e: &Empreinte, voulus: &[Reste], l: &Lieux) -> bool {
    let Ok(autres) = Autres::sauf(&e.programme, l) else { return true };
    let demande = |d: &Path| voulus.iter().any(|v| v.genre == Genre::Dossier && (sous(d, Path::new(&v.chemin)) || sous(Path::new(&v.chemin), d)));
    e.dossiers.iter().any(|(d, o)| (*o == Origine::Declare || demande(d)) && d.symlink_metadata().is_ok() && refus::preuve(d, l, &autres).is_ok())
}
/// Un seul, revérifié à l'instant.
fn un(v: &Reste, octets: Option<u64>, programme: &Programme, l: &Lieux) -> Suite {
    let p = Path::new(&v.chemin);
    let permis = match v.genre {
        Genre::Dossier => Autres::sauf(programme, l).and_then(|a| refus::dossier(p, l, &a)).and_then(|_| processus::chemins().map_err(|_| Refus::Illisible)).and_then(|v| refus::ouvert(p, &v)).and_then(|_| corbeille::prete(&[(p, octets)], l)),
        Genre::Raccourci => refus::raccourci(p, l).and_then(|_| corbeille::prete(&[(p, Some(0))], l)),
        Genre::Cle => refus::cle(&v.chemin, l),
        Genre::Demarrage => refus::valeur(&v.chemin, &v.valeur, l),
        Genre::Tache => refus::tache(&v.chemin, l),
        // Déjà vérifié par la recherche, qui lit son fichier et son genre.
        Genre::Service => Ok(()),
    };
    if let Err(x) = permis {
        return Suite::Refuse(x);
    }
    let r = match v.genre {
        Genre::Dossier | Genre::Raccourci => corbeille::jeter(p, l),
        Genre::Cle => l.registre.supprimer_cle(&v.chemin),
        Genre::Demarrage => l.registre.supprimer_valeur(&v.chemin, &v.valeur),
        Genre::Tache => taches::supprimer(l, &v.chemin),
        Genre::Service => service(l, &v.chemin),
    };
    r.map_or_else(Suite::Rate, |_| Suite::Fait)
}
fn ecrire(f: &Path, o: &[u8]) -> Result<File, String> {
    // Jamais par-dessus une autre sauvegarde.
    std::fs::OpenOptions::new().write(true).create_new(true).share_mode(FILE_SHARE_READ.0).open(f).and_then(|mut x| x.write_all(o).and_then(|_| x.sync_all()).map(|_| x)).map_err(|e| format!("la sauvegarde ne s'écrit pas ({e})"))
}
/// Relit un fichier que nous tenons encore ouvert en écriture.
fn relire(f: &Path) -> Option<Vec<u8>> {
    let mut o = vec![];
    std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0).open(f).ok()?.read_to_end(&mut o).ok()?;
    Some(o)
}
/// Un nom et son texte, plusieurs fois. Ni l'un ni l'autre n'a ces deux signes.
fn octets_paires<'a>(v: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<u8> {
    v.map(|(a, b)| format!("{a}\u{1}{b}\u{2}")).collect::<String>().into_bytes()
}
/// `None` : le fichier est abîmé, ou coupé.
fn lire_paires(o: &[u8]) -> Option<Vec<(String, String)>> {
    let t = std::str::from_utf8(o).ok()?.strip_suffix('\u{2}')?;
    t.split('\u{2}').map(|t| t.split_once('\u{1}').map(|(a, b)| (a.into(), b.into()))).collect()
}
fn lire_taches(o: &[u8]) -> Option<Vec<Tache>> {
    Some(lire_paires(o)?.into_iter().map(|(chemin, xml)| Tache { chemin, xml }).collect())
}
/// L'arrête s'il tourne, puis demande à Windows de l'oublier.
fn service(l: &Lieux, nom: &str) -> Result<(), String> {
    if l.faux.is_some() {
        return l.registre.supprimer_cle(&format!("{SERVICES}\\{nom}"));
    }
    unsafe {
        let m = OpenSCManagerW(None, None, SC_MANAGER_CONNECT).map_err(dire)?;
        let r = OpenServiceW(m, &HSTRING::from(nom), SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS | DELETE_SERVICE);
        let r = match r {
            Err(e) if e.code() == ERROR_SERVICE_DOES_NOT_EXIST.to_hresult() => Ok(()),
            Err(e) => Err(dire(e)),
            Ok(s) => {
                // Encore en marche, il garderait ses fichiers ouverts, et Windows ne l'oublierait qu'au prochain démarrage.
                let etat = || {
                    let mut e = SERVICE_STATUS::default();
                    QueryServiceStatus(s, &mut e).map(|_| e.dwCurrentState).map_err(dire)
                };
                let tournait = etat().is_ok_and(|e| ![SERVICE_STOPPED, SERVICE_STOP_PENDING].contains(&e));
                let demande = ControlService(s, SERVICE_CONTROL_STOP, &mut SERVICE_STATUS::default());
                let r = arrete(Duration::from_secs(30), &mut || etat());
                let r = match (r, demande) {
                    (Ok(true), _) => DeleteService(s).map_err(|e| relance(dire(e), tournait, || StartServiceW(s, None).map_err(dire))),
                    (Ok(false), Err(e)) => Err(dire(e)),
                    (Ok(false), Ok(())) => Err("il ne s'arrête pas".into()),
                    (Err(m), _) => Err(m),
                };
                let _ = CloseServiceHandle(s);
                r
            }
        };
        let _ = CloseServiceHandle(m);
        r
    }
}
/// Arrêté par nous, mais pas supprimé : il doit tourner comme avant. Rend ce qu'il faut en dire.
fn relance(panne: String, tournait: bool, relancer: impl FnOnce() -> Result<(), String>) -> String {
    match tournait.then(relancer) {
        None => panne,
        Some(Ok(())) => format!("{panne} ; il est relancé"),
        Some(Err(_)) => format!("{panne} ; il est arrêté jusqu'au prochain démarrage"),
    }
}
/// Attend qu'un service soit arrêté, pas plus que `limite`. Un service qui n'a pas commencé à s'arrêter n'est pas attendu longtemps.
fn arrete(limite: Duration, etat: &mut dyn FnMut() -> Result<SERVICE_STATUS_CURRENT_STATE, String>) -> Result<bool, String> {
    let debut = Instant::now();
    loop {
        match etat()? {
            SERVICE_STOPPED => return Ok(true),
            SERVICE_STOP_PENDING if debut.elapsed() < limite => {}
            _ if debut.elapsed() < limite / 10 => {}
            _ => return Ok(false),
        }
        std::thread::sleep((limite / 100).min(Duration::from_millis(100)));
    }
}
/// Le droit DELETE.
const DELETE_SERVICE: u32 = 0x0001_0000;

// ---------------------------------------------------------------- Remettre ------

/// Y a-t-il quelque chose à remettre, pour le compte et pour tout le PC ? `sauvegarde` : le dossier du compte ; son nom est aussi celui de l'autre moitié, dans le coffre.
pub fn a_remettre(sauvegarde: &Path, l: &Lieux) -> [bool; 2] {
    [noms(false)[..2].iter().any(|n| sauvegarde.join(n).is_file()), coffre::existe(&sauvegarde.file_name().unwrap_or_default().to_string_lossy(), l)]
}
/// Ce qui s'est passé en remettant. Une chose ratée n'arrête pas les autres, et tout peut être recommencé.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Retour {
    /// Remis, ou déjà là à l'identique.
    pub remis: usize,
    /// Déjà là, et différent : laissé tel quel.
    pub laisses: Vec<String>,
    /// Pas remis, et ce que Windows en dit.
    pub rates: Vec<(String, String)>,
    /// Le programme a été réinstallé depuis : rien n'a été remis, pour ne pas abîmer la nouvelle version.
    pub reinstalle: bool,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum Etat {
    Absent,
    /// Une partie seulement, et rien d'autre : une remise interrompue.
    Moitie,
    Pareil,
    /// Quelque chose que la sauvegarde n'a pas.
    Autre,
    /// Un service que Windows n'a pas fini d'enlever : il l'effacerait encore.
    EnTrain,
}
/// Remet les clés du registre, le démarrage automatique, les services et les tâches, seulement ce qui n'existe plus. Les dossiers et les raccourcis sont dans la Corbeille : c'est là qu'ils se restaurent. Un service ne repart qu'au prochain démarrage de Windows.
pub fn remettre(sauvegarde: &Path, droits: bool, l: &Lieux) -> Result<Retour, String> {
    let _coffre = droits.then(|| coffre::verifier(sauvegarde, l)).transpose()?;
    let [reg, tac, pro, dro] = noms(droits);
    // Chaque fichier est lu une seule fois, sans que personne puisse y écrire pendant ce temps.
    let lire = |n: &str| -> Result<Option<Vec<u8>>, String> {
        let mut f = match std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ.0).open(sauvegarde.join(n)) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("la sauvegarde ne se lit pas ({e})")),
        };
        let mut o = vec![];
        f.read_to_end(&mut o).map_err(|e| format!("la sauvegarde ne se lit pas ({e})"))?;
        Ok(Some(o))
    };
    let mut r = Retour::default();
    let (mut lots, mut t) = (vec![], vec![]);
    match lire(reg).and_then(|o| o.map_or(Ok(vec![]), |o| lots_de(&o, droits, l))) {
        Ok(v) => lots = v,
        Err(m) => r.rates.push((String::new(), m)),
    }
    match lire(tac).and_then(|o| o.map_or(Ok(vec![]), |o| lire_taches(&o).ok_or("la sauvegarde des tâches est abîmée".into()))) {
        Ok(v) => t = v,
        Err(m) => r.rates.push((String::new(), m)),
    }
    // Les droits de ces clés, et d'aucune autre.
    let lu = lire(dro).and_then(|o| o.map_or(Ok(vec![]), |o| lire_paires(&o).ok_or("la sauvegarde du registre est abîmée".into()))).and_then(|v| {
        let connues: HashSet<&str> = lots.iter().flatten().map(|x| x.0.as_str()).collect();
        v.into_iter().map(|(c, d)| Some((l.registre.logique(&c).filter(|c| connues.contains(c.as_str()))?, d))).collect::<Option<HashMap<_, _>>>().ok_or("la sauvegarde du registre a été changée".to_string())
    });
    let mut dro = HashMap::new();
    match lu {
        Ok(v) => dro = v,
        // Sans registre à remettre, c'est déjà dit.
        Err(m) if !lots.is_empty() => r.rates.push((String::new(), m)),
        Err(_) => {}
    }
    if let Some(o) = lire(pro)? {
        r.reinstalle = reinstalle(&String::from_utf8(o).map_err(|_| "la sauvegarde est abîmée")?, &lots, l)?;
        if r.reinstalle {
            return Ok(r);
        }
    }
    for lot in &lots {
        let nom = || if refus::RUN.iter().any(|x| x.eq_ignore_ascii_case(&lot[0].0)) { lot[0].1.first().map_or(String::new(), |v| v.nom.clone()) } else { lot[0].0.clone() };
        let fait = etat(lot, l).and_then(|e| match e {
            Etat::Pareil => Ok(true),
            Etat::Autre => Ok(false),
            Etat::EnTrain => Err("Windows n'a pas fini de l'enlever : redémarre le PC, puis recommence".into()),
            Etat::Absent | Etat::Moitie => {
                for (c, v) in lot {
                    let v: Vec<Valeur> = v.iter().filter(|v| !marque(c, v)).cloned().collect();
                    l.registre.ecrire(c, &v)?;
                }
                if etat(lot, l)? == Etat::Pareil { Ok(true) } else { Err("il n'est pas revenu en entier".into()) }
            }
        });
        // Comme elle était, droits compris, une fois tout écrit : certains interdisent d'écrire.
        let fait = fait.and_then(|oui| {
            for (c, d) in lot.iter().filter(|_| oui).filter_map(|x| dro.get_key_value(&x.0)) {
                l.registre.mettre_droits(c, d).map_err(|m| format!("il est revenu, mais pas ses droits d'avant ({m})"))?;
            }
            Ok(oui)
        });
        noter(&mut r, nom(), fait);
    }
    for x in &t {
        let fait = refus::tache(&x.chemin, l).map_err(|_| "la sauvegarde des tâches a été changée".to_string()).and_then(|_| match taches::une(l, &x.chemin)? {
            // Windows réécrit le texte d'une tâche à sa façon : ce sont ses programmes qui comptent.
            Some(y) => Ok(y.xml == x.xml || (y.programmes() == x.programmes() && !y.autre_chose())),
            None => taches::remettre(l, x).map(|_| true),
        });
        noter(&mut r, x.chemin.clone(), fait);
    }
    Ok(r)
}
fn noter(r: &mut Retour, nom: String, fait: Result<bool, String>) {
    match fait {
        Ok(true) => r.remis += 1,
        Ok(false) => r.laisses.push(nom),
        Err(m) => r.rates.push((nom, m)),
    }
}
/// La marque d'un service que Windows doit enlever au prochain démarrage : la remettre l'effacerait.
fn marque(cle: &str, v: &Valeur) -> bool {
    v.nom.eq_ignore_ascii_case("DeleteFlag") && cle.strip_prefix(SERVICES).is_some_and(|s| s.starts_with('\\') && !s[1..].contains('\\'))
}
/// Où en est-on ? En comparant ce qui existe à ce qu'il y avait.
fn etat(lot: &[Plate], l: &Lieux) -> Result<Etat, String> {
    let (c, valeurs) = &lot[0];
    let Some(k) = l.registre.essayer(c)? else { return Ok(Etat::Absent) };
    if refus::RUN.iter().any(|r| r.eq_ignore_ascii_case(c)) {
        let ici = k.valeurs()?;
        return Ok(match valeurs.iter().map(|v| ici.iter().find(|x| x.nom.eq_ignore_ascii_case(&v.nom)).map(|x| x == v)).collect::<Option<Vec<bool>>>() {
            None => Etat::Absent,
            Some(v) if v.iter().all(|x| *x) => Etat::Pareil,
            Some(_) => Etat::Autre,
        });
    }
    let (mut vues, mut autre, mut en_train) = (0, false, false);
    l.registre.arbre(c)?.parcourir(&mut |a| {
        let chemin = l.registre.logique(&a.chemin).unwrap_or_default();
        en_train |= a.valeurs.iter().any(|v| marque(&chemin, v));
        match lot.iter().find(|x| x.0.eq_ignore_ascii_case(&chemin)) {
            Some((_, v)) => {
                let mut ici = a.valeurs.iter().filter(|x| !marque(&chemin, x));
                autre |= !ici.all(|x| v.iter().any(|y| y.nom.eq_ignore_ascii_case(&x.nom) && y.genre == x.genre && y.octets == x.octets));
                vues += 1 + a.valeurs.iter().filter(|x| !marque(&chemin, x)).count();
            }
            None => autre = true,
        }
    });
    let en_tout: usize = lot.iter().map(|(c, v)| 1 + v.iter().filter(|v| !marque(c, v)).count()).sum();
    Ok(if en_train { Etat::EnTrain } else if autre { Etat::Autre } else if vues == en_tout { Etat::Pareil } else { Etat::Moitie })
}
/// Une clé supprimée, avec tout ce qu'elle contenait : un lot. Relu strictement, et seulement ce que nous savons supprimer.
fn lots_de(o: &[u8], droits: bool, l: &Lieux) -> Result<Vec<Vec<Plate>>, String> {
    let texte = lire_reg(o).ok_or("la sauvegarde du registre est abîmée")?;
    let non = "la sauvegarde du registre a été changée";
    let mut r: Vec<Vec<Plate>> = vec![];
    for (c, v) in cles_reg(&texte).ok_or(non)? {
        let c = l.registre.logique(&c).filter(|c| remettable(c, droits, l)).ok_or(non)?;
        let run = refus::RUN.iter().any(|r| r.eq_ignore_ascii_case(&c));
        match r.last_mut().filter(|x| !run && c.len() > x[0].0.len() && sous(Path::new(&c), Path::new(&x[0].0))) {
            Some(x) => x.push((c, v)),
            None => r.push(vec![(c, v)]),
        }
    }
    Ok(r)
}
fn remettable(c: &str, droits: bool, l: &Lieux) -> bool {
    if c.starts_with("HKLM\\") != droits {
        return false;
    }
    if refus::RUN.iter().any(|r| r.eq_ignore_ascii_case(c)) {
        return true;
    }
    if let Some(s) = c.strip_prefix(SERVICES).and_then(|s| s.strip_prefix('\\')) {
        return !s.is_empty();
    }
    // Une clé que nous savons supprimer, ou une clé dedans.
    let m: Vec<&str> = c.split('\\').collect();
    (1..=m.len()).any(|n| refus::cle(&m[..n].join("\\"), l).is_ok())
}
/// Qui était ce programme, et quelles lignes de la liste de Windows portaient déjà son nom : pour savoir, plus tard, s'il a été réinstallé.
fn carte(p: &Programme, voulus: &[Reste], l: &Lieux) -> Result<String, String> {
    let (nom, editeur) = signature(p);
    let avant = programmes::lire_tous(l)?.into_iter().filter(|x| (x.cle.eq_ignore_ascii_case(&p.cle) || signature(x) == (nom.clone(), editeur.clone())) && !voulus.iter().any(|v| v.genre == Genre::Cle && v.chemin.eq_ignore_ascii_case(&x.cle)));
    Ok([p.cle.clone(), nom.clone(), editeur.clone()].into_iter().chain(avant.map(|x| x.cle)).collect::<Vec<_>>().join("\n"))
}
fn signature(p: &Programme) -> (String, String) {
    (simple(&sans_version(&p.nom)), simple(&p.editeur))
}
fn reinstalle(carte: &str, lots: &[Vec<Plate>], l: &Lieux) -> Result<bool, String> {
    let m: Vec<&str> = carte.split('\n').collect();
    let [cle, nom, editeur, avant @ ..] = m.as_slice() else { return Err("la sauvegarde est abîmée".into()) };
    for p in programmes::lire_tous(l)? {
        let lui = p.cle.eq_ignore_ascii_case(cle) || signature(&p) == (nom.to_string(), editeur.to_string());
        if !lui || avant.iter().any(|c| c.eq_ignore_ascii_case(&p.cle)) {
            continue;
        }
        // Sa ligne est là parce qu'une remise d'avant l'a déjà remise.
        let remise = lots.iter().find(|x| x[0].0.eq_ignore_ascii_case(&p.cle)).map(|x| etat(x, l)).transpose()?;
        if !matches!(remise, Some(Etat::Pareil | Etat::Moitie)) {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Le vrai gestionnaire de services n'est jamais touché ici : seulement ce qu'on décide de ses réponses.
    #[test]
    fn service_arrete_pour_rien() {
        assert_eq!(relance("Accès refusé".into(), true, || Ok(())), "Accès refusé ; il est relancé");
        assert_eq!(relance("Accès refusé".into(), true, || Err("non".into())), "Accès refusé ; il est arrêté jusqu'au prochain démarrage");
        assert_eq!(relance("Accès refusé".into(), false, || panic!("il ne tournait pas")), "Accès refusé");
        let mut etats = [SERVICE_RUNNING, SERVICE_STOP_PENDING, SERVICE_STOPPED].into_iter();
        assert_eq!(arrete(Duration::from_millis(500), &mut || Ok(etats.next().unwrap())), Ok(true));
        assert_eq!(arrete(Duration::from_millis(50), &mut || Ok(SERVICE_RUNNING)), Ok(false));
    }
    #[test]
    fn paires() {
        let v = [("a".to_string(), "b\r\nc".to_string()), ("d".into(), String::new())];
        let o = octets_paires(v.iter().map(|x| (x.0.as_str(), x.1.as_str())));
        assert_eq!(lire_paires(&o).unwrap(), v);
        assert!(lire_paires(&o[..o.len() - 1]).is_none() && lire_paires(b"").is_none());
    }
}
