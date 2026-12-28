//! Voit quand un jeu s'ouvre et quand il se ferme, et demande à Opti Monor d'appliquer son profil.
//! Ne regarde que le chemin du programme au premier plan, comme le Gestionnaire des tâches : rien n'est lu ni changé dans le jeu.
//! Dans ..\Donnees :
//!   automatique.json   écrit par l'application : { Jeux : [{ Nom, Motif, Profil }] }, dans l'ordre où les essayer
//!   demande.json       écrit ici : { Sens : "Jeu" ou "Fin", Nom, Profil }. L'application s'en charge si elle est ouverte, sinon elle est lancée sans fenêtre
//!   partie.json        écrit par l'application : le profil appliqué tout seul, à défaire quand le jeu se ferme
//!   annonce.json       écrit par l'application : la notification à montrer
use crate::base::{lire_json, lire_texte, mot};
use crate::registre::Cle;
use crate::systeme::{chemin_de, demarrer, fiche_fichier, tous_les_programmes};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

/// « dossier\* » : tout ce qu'il contient. Une étoile au milieu : un seul dossier, quel que soit son nom.
#[derive(Clone, Debug, PartialEq)]
pub struct Motif {
    morceaux: Vec<Vec<char>>,
    tout: bool,
}
fn bas(s: &str) -> Vec<char> {
    s.chars().map(|c| c.to_lowercase().next().unwrap_or(c)).collect()
}
impl Motif {
    pub fn lire(motif: &str) -> Motif {
        let debut = motif.strip_suffix("\\*");
        let m = bas(debut.map_or(motif.into(), |d| format!("{d}\\")).as_str());
        Motif { morceaux: m.split(|c| *c == '*').map(<[char]>::to_vec).collect(), tout: debut.is_some() }
    }
    /// Jusqu'où le chemin suit le motif, en lettres.
    fn suivre(&self, chemin: &[char]) -> Option<usize> {
        fn suite(m: &[Vec<char>], c: &[char], ici: usize, tout: bool) -> Option<usize> {
            let (premier, reste) = m.split_first()?;
            if !c[ici..].starts_with(premier) {
                return None;
            }
            let apres = ici + premier.len();
            if reste.is_empty() {
                return (tout || apres == c.len()).then_some(apres);
            }
            // Le plus long d'abord, au moins une lettre, jamais au-delà du dossier.
            let n = c[apres..].iter().take_while(|x| **x != '\\').count();
            (1..=n).rev().find_map(|i| suite(reste, c, apres + i, tout))
        }
        suite(&self.morceaux, chemin, 0, self.tout)
    }
    pub fn accorde(&self, chemin: &str) -> bool {
        self.suivre(&bas(chemin)).is_some()
    }
    /// Le même, un dossier plus loin.
    fn dedans(&self, nom: &str) -> Motif {
        let mut m = self.clone();
        if let Some(d) = m.morceaux.last_mut() {
            d.extend(bas(nom));
            d.push('\\');
        }
        m
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jeu {
    pub nom: String,
    /// Son Id, vide : celui choisi pour le mode Jeu, « aucun » : ne rien faire.
    pub profil: String,
    pub motifs: Vec<Motif>,
}
impl Jeu {
    fn accorde(&self, chemin: &str) -> bool {
        self.motifs.iter().any(|m| m.accorde(chemin))
    }
}
#[derive(Debug, PartialEq)]
pub enum Sens {
    Jeu,
    Fin,
}
/// Sans aucun programme du jeu pendant ce temps, il est fermé : l'anti-triche ou un lanceur laisse souvent la place au vrai jeu.
const REPIT: Duration = Duration::from_secs(10);
/// La décision seule, sans rien demander à Windows.
#[derive(Default)]
struct Veille {
    jeux: Vec<Jeu>,
    en_cours: Option<Jeu>,
    vu: Option<Instant>,
}
impl Veille {
    /// Un jeu dont on ne connaît que le nom, après un redémarrage de ce programme : son motif, cherché aussi dans les bibliothèques entières.
    fn retrouver(&self, nom: &str) -> Jeu {
        if let Some(j) = self.jeux.iter().find(|j| j.nom == nom && nom != "*") {
            return j.clone();
        }
        Jeu { nom: nom.into(), profil: String::new(), motifs: self.jeux.iter().filter(|j| j.nom == "*").flat_map(|j| j.motifs.iter().map(|m| m.dedans(nom))).collect() }
    }
    /// Nom « * » : une bibliothèque entière, où le jeu porte le nom de son dossier. Un jeu installé depuis la dernière ouverture de l'application est donc reconnu.
    fn reconnaitre(&self, chemin: &str) -> Option<Jeu> {
        let c = bas(chemin);
        let (j, m, n) = self.jeux.iter().find_map(|j| j.motifs.iter().find_map(|m| m.suivre(&c).map(|n| (j, m, n))))?;
        if j.nom != "*" {
            return Some(j.clone());
        }
        let suite: String = chemin.chars().skip(n).take_while(|c| *c != '\\').collect();
        // Le chemin exact de sa bibliothèque : une étoile y vaut maintenant un seul dossier.
        let debut = Motif { morceaux: vec![c[..n].to_vec()], tout: m.tout };
        Some(Jeu { profil: j.profil.clone(), motifs: vec![debut.dedans(&suite)], nom: suite })
    }
    /// Quand il faut agir. `ouvert` : un programme de ce jeu tourne-t-il encore ?
    fn etape(&mut self, devant: Option<&str>, ouvert: impl FnOnce(&Jeu) -> bool, maintenant: Instant) -> Option<(Sens, Jeu)> {
        if let Some(j) = devant.and_then(|d| self.reconnaitre(d)).filter(|j| j.profil != "aucun") {
            self.vu = Some(maintenant);
            let meme = self.en_cours.as_ref().is_some_and(|e| e.nom == j.nom);
            self.en_cours = Some(j.clone());
            return (!meme).then_some((Sens::Jeu, j));
        }
        let j = self.en_cours.as_ref()?;
        if !j.motifs.is_empty() && ouvert(j) {
            self.vu = Some(maintenant);
            return None;
        }
        if self.vu.is_some_and(|v| maintenant.saturating_duration_since(v) < REPIT) {
            return None;
        }
        self.en_cours.take().map(|j| (Sens::Fin, j))
    }
}
/// Minutes avant de redemander un retour qui n'a pas abouti : 1, 2, 4... et une heure au plus.
fn attente(retours: u32) -> u64 {
    60.min(1 << retours.min(6))
}
fn lire_liste(texte: &str) -> Vec<Jeu> {
    let v: Value = serde_json::from_str(texte).unwrap_or_default();
    let un = |x: &Value| {
        let motif = x["Motif"].as_str().filter(|m| m.encode_utf16().count() > 4)?;
        Some(Jeu { nom: x["Nom"].as_str()?.into(), profil: x["Profil"].as_str().unwrap_or("").into(), motifs: vec![Motif::lire(motif)] })
    };
    // Un seul jeu : PowerShell écrit parfois l'élément à la place de la liste.
    match &v["Jeux"] {
        Value::Array(a) => a.iter().filter_map(un).collect(),
        x => un(x).into_iter().collect(),
    }
}

struct Guetteur {
    donnees: PathBuf,
    exe: PathBuf,
    veille: Veille,
    /// Les programmes jamais vus, et depuis quand.
    inconnus: HashMap<String, Instant>,
    date_liste: Option<SystemTime>,
    /// Quand la dernière demande a été laissée, si personne ne l'a encore prise.
    depot: Option<Instant>,
    /// Quand regarder à nouveau si un profil appliqué tout seul est resté en place.
    reprise: Instant,
    /// Retours demandés depuis le dernier jeu : de plus en plus espacés.
    retours: u32,
    /// Le programme du jeu vu en dernier.
    dernier: u32,
}
/// `application` : vide pour un essai. `actif` : faux tant que l'option est coupée dans l'application.
pub fn surveiller(donnees: PathBuf, application: PathBuf, actif: impl Fn() -> bool) {
    let mut g = Guetteur { donnees, exe: application, veille: Veille::default(), inconnus: HashMap::new(), date_liste: None, depot: None, reprise: Instant::now(), retours: 0, dernier: 0 };
    loop {
        if actif() {
            g.relire();
            // Le PC a redémarré, ou tout n'a pas pu être remis (G HUB pas encore prêt) : partie.json est toujours là.
            if g.veille.en_cours.is_none() && Instant::now() >= g.reprise {
                g.reprise = Instant::now() + Duration::from_secs(60);
                g.reprendre();
            }
            g.tour();
        } else {
            g.veille.en_cours = None; // remise en marche avec le jeu encore ouvert : son profil doit revenir
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}
impl Guetteur {
    fn fichier(&self, nom: &str) -> PathBuf {
        self.donnees.join(nom)
    }
    fn relire(&mut self) {
        let f = self.fichier("automatique.json");
        let date = std::fs::metadata(&f).and_then(|m| m.modified()).ok();
        if date == self.date_liste {
            return;
        }
        let Some(texte) = date.map_or(Some(String::new()), |_| lire_texte(&f, 0)) else { return }; // occupé : au prochain tour
        self.veille.jeux = lire_liste(&texte);
        self.inconnus.clear();
        self.date_liste = date;
    }
    fn tour(&mut self) {
        let mut p = 0;
        unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut p)) };
        let devant = chemin_de(p);
        if let Some(d) = &devant {
            if self.veille.reconnaitre(d).is_none() && self.reconnu_par_windows(d) {
                self.veille.jeux.push(Jeu { nom: nom_de(d), profil: String::new(), motifs: vec![Motif::lire(d)] });
            }
            if self.veille.reconnaitre(d).is_some() {
                self.dernier = p;
            }
        }
        let dernier = &mut self.dernier;
        let etape = self.veille.etape(devant.as_deref(), |j| est_ouvert(j, dernier), Instant::now());
        if let Some((sens, jeu)) = etape {
            match sens {
                Sens::Jeu => self.retours = 0,
                Sens::Fin => {
                    self.reprise = Instant::now() + Duration::from_secs(60 * attente(self.retours));
                    self.retours += 1;
                }
            }
            self.demander(sens, &jeu);
        } else if self.depot.is_some_and(|d| d.elapsed() > Duration::from_secs(15)) {
            // Personne ne l'a prise. Fenêtre ouverte : elle est occupée et la prendra après. À deux, elles se contrediraient. Fermée entre-temps : à nous de la lancer.
            let (attend, ouverte) = (self.fichier("demande.json").is_file(), fenetre_ouverte());
            self.depot = (attend && ouverte).then(Instant::now);
            if attend && !ouverte {
                self.lancer();
            }
        }
    }
    /// Un profil appliqué tout seul est encore en place, et son jeu n'est plus suivi : il l'est à nouveau, et sa fermeture sera donc vue.
    fn reprendre(&mut self) {
        let f = self.fichier("partie.json");
        if !f.is_file() {
            return;
        }
        let Some(texte) = lire_texte(&f, 0) else { return }; // occupé : au prochain tour
        let nom = serde_json::from_str::<Value>(&texte).ok().and_then(|v| Some(v["Nom"].as_str()?.to_string())).filter(|n| !n.is_empty());
        // Abîmé par un arrêt brusque du PC : il reste à remettre la Bureautique.
        self.veille.en_cours = Some(self.veille.retrouver(&nom.unwrap_or("Le jeu".into())));
        self.veille.vu = Some(Instant::now());
    }
    fn demander(&mut self, sens: Sens, jeu: &Jeu) {
        let v = json!({ "Sens": if sens == Sens::Jeu { "Jeu" } else { "Fin" }, "Nom": jeu.nom, "Profil": jeu.profil });
        if crate::base::poser(&self.fichier("demande.json"), v.to_string().as_bytes()).is_err() {
            return;
        }
        self.depot = Some(Instant::now());
        if !fenetre_ouverte() {
            self.lancer();
        }
    }
    fn lancer(&self) {
        if self.exe.is_file() {
            demarrer(&self.exe, &["automatique"]);
        }
    }
    /// Un jeu qu'aucune liste ne connaît encore : Windows l'ajoute à la sienne dans la minute qui suit son ouverture.
    fn reconnu_par_windows(&mut self, chemin: &str) -> bool {
        let vu = *self.inconnus.entry(chemin.to_lowercase()).or_insert_with(Instant::now);
        if vu.elapsed() > Duration::from_secs(90) {
            return false;
        }
        const LISTE: &str = "System\\GameConfigStore\\Children";
        let Some(liste) = Cle::moi(LISTE, false) else { return false };
        liste.dedans().iter().any(|n| Cle::moi(&format!("{LISTE}\\{n}"), false).and_then(|c| c.texte("MatchedExeFullPath")).is_some_and(|c| c.eq_ignore_ascii_case(chemin)))
    }
}
/// Ouverte en administrateur, elle compte aussi.
fn fenetre_ouverte() -> bool {
    crate::verrou::pris("OptiMonor.Application")
}
fn est_ouvert(jeu: &Jeu, dernier: &mut u32) -> bool {
    let sien = |p: u32| chemin_de(p).is_some_and(|c| jeu.accorde(&c));
    if sien(*dernier) {
        return true;
    }
    let Some(tous) = tous_les_programmes() else { return true }; // dans le doute, il est encore là
    match tous.into_iter().find(|p| sien(*p)) {
        Some(p) => {
            *dernier = p;
            true
        }
        None => false,
    }
}
fn nom_de(chemin: &str) -> String {
    let nom = fiche_fichier(chemin, "ProductName").map(|n| n.trim().to_string()).filter(|n| !n.is_empty());
    nom.unwrap_or_else(|| Path::new(chemin).file_stem().unwrap_or_default().to_string_lossy().into())
}
/// Titre et texte de la notification laissée par l'application.
pub fn annonce(donnees: &Path) -> Option<(String, String)> {
    let f = donnees.join("annonce.json");
    if !f.is_file() {
        return None;
    }
    let v = lire_json(&f);
    // Illisible parce qu'elle est en train d'être écrite : à la seconde suivante. Vraiment abîmée : jetée.
    if v.is_none() && std::fs::metadata(&f).and_then(|m| m.modified()).ok().and_then(|d| d.elapsed().ok()).is_some_and(|d| d < Duration::from_secs(5)) {
        return None;
    }
    let _ = std::fs::remove_file(&f);
    let v = v?;
    (v["Titre"].is_string() && v["Texte"].is_string()).then(|| (mot(&v["Titre"]), mot(&v["Texte"])))
}

#[cfg(test)]
mod essais {
    use super::*;
    fn jeu(nom: &str, motif: &str, profil: &str) -> Jeu {
        Jeu { nom: nom.into(), profil: profil.into(), motifs: vec![Motif::lire(motif)] }
    }
    #[test]
    fn motifs() {
        let m = Motif::lire(r"D:\Jeux\Élan\*");
        assert!(m.accorde(r"d:\jeux\élan\bin\a.exe") && !m.accorde(r"D:\Jeux\Élan2\a.exe") && !m.accorde(r"C:\D:\Jeux\Élan\a.exe"));
        let m = Motif::lire(r"C:\Riot\*\live\jeu.exe");
        assert!(m.accorde(r"C:\Riot\VALORANT\live\jeu.exe") && !m.accorde(r"C:\Riot\a\b\live\jeu.exe") && !m.accorde(r"C:\Riot\\live\jeu.exe") && !m.accorde(r"C:\Riot\a\live\jeu.exe.bak"));
        assert!(Motif::lire(r"C:\a*b\*").accorde(r"C:\axbxb\c") && !Motif::lire(r"C:\a*b\*").accorde(r"C:\ab\c"));
        assert!(Motif::lire(r"C:\(jeu) [1]+.exe").accorde(r"c:\(JEU) [1]+.exe"));
    }
    #[test]
    fn bibliotheques() {
        let v = Veille { jeux: vec![jeu("Rocket League", r"C:\Steam\common\rocketleague\*", "7"), jeu("*", r"C:\Steam\common\*", "")], ..Default::default() };
        assert_eq!(v.reconnaitre(r"C:\Steam\common\rocketleague\Binaries\RL.exe").unwrap().nom, "Rocket League");
        let j = v.reconnaitre(r"C:\Steam\common\Neuf Jeu\bin\n.exe").unwrap();
        assert_eq!(j.nom, "Neuf Jeu");
        assert!(j.accorde(r"c:\steam\COMMON\neuf jeu\x.exe") && !j.accorde(r"C:\Steam\common\Neuf Jeu 2\x.exe"));
        assert!(v.reconnaitre(r"C:\Windows\explorer.exe").is_none());
        assert_eq!(v.retrouver("Rocket League").profil, "7");
        assert!(v.retrouver("Neuf Jeu").accorde(r"C:\Steam\common\Neuf Jeu\x.exe"));
        assert!(Veille::default().retrouver("Perdu").motifs.is_empty());
    }
    #[test]
    fn etapes() {
        let mut v = Veille { jeux: vec![jeu("A", r"C:\A\*", "1"), jeu("B", r"C:\B\*", "aucun")], ..Default::default() };
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        assert!(v.etape(Some(r"C:\x.exe"), |_| false, s(0)).is_none());
        assert_eq!(v.etape(Some(r"C:\A\a.exe"), |_| true, s(1)).unwrap().0, Sens::Jeu);
        assert!(v.etape(Some(r"C:\A\autre.exe"), |_| true, s(2)).is_none(), "le même jeu");
        assert!(v.etape(Some(r"C:\x.exe"), |_| true, s(30)).is_none(), "derrière une autre fenêtre");
        assert!(v.etape(None, |_| false, s(35)).is_none(), "peut-être un lanceur qui laisse la place");
        let (sens, j) = v.etape(None, |_| false, s(41)).unwrap();
        assert_eq!((sens, j.nom.as_str(), j.profil.as_str()), (Sens::Fin, "A", "1"));
        assert!(v.etape(None, |_| false, s(60)).is_none());
        assert!(v.etape(Some(r"C:\B\b.exe"), |_| true, s(61)).is_none(), "profil : ne rien faire");
        assert_eq!([0, 1, 5, 6, 40].map(attente), [1, 2, 32, 60, 60]);
    }
    #[test]
    fn listes() {
        let l = lire_liste(r#"{"Jeux":[{"Nom":"A","Motif":"C:\\A\\*","Profil":"3"},{"Nom":"B","Motif":"C:\\"},{"Motif":"C:\\C\\*"},{"Nom":"D","Motif":"C:\\D\\*"}]}"#);
        assert_eq!(l.iter().map(|j| (j.nom.as_str(), j.profil.as_str())).collect::<Vec<_>>(), [("A", "3"), ("D", "")]);
        assert_eq!(lire_liste(r#"{"Jeux":{"Nom":"A","Motif":"C:\\A\\*"}}"#).len(), 1);
        assert!(lire_liste("").is_empty() && lire_liste("[1").is_empty());
    }
    #[test]
    fn annonces() {
        let d = std::env::temp_dir().join(format!("opti-logos-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        assert!(annonce(&d).is_none());
        std::fs::write(d.join("annonce.json"), "\u{feff}{\"Titre\":\"Jeu\",\"Texte\":\"Prêt\"}").unwrap();
        assert_eq!(annonce(&d), Some(("Jeu".into(), "Prêt".into())));
        assert!(annonce(&d).is_none(), "une seule fois");
        std::fs::remove_dir_all(d).unwrap();
    }
}
