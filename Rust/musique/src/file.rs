//! Ce qui se joue ensuite : la liste en cours, la file ajoutée à la main, l'ordre au hasard et la répétition. Aucun son ici.
use crate::catalogue::Titre;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Repeter {
    #[default]
    Non,
    Tout,
    Un,
}
impl Repeter {
    pub fn suivant(self) -> Repeter {
        match self {
            Repeter::Non => Repeter::Tout,
            Repeter::Tout => Repeter::Un,
            Repeter::Un => Repeter::Non,
        }
    }
}
#[derive(Default)]
pub struct File {
    /// D'où vient la liste : une playlist, un album...
    pub source: String,
    pub nom_source: String,
    liste: Vec<Titre>,
    /// L'ordre de lecture : des places dans `liste`.
    ordre: Vec<u32>,
    /// Où on en est dans `ordre`.
    rang: usize,
    /// Ajoutés à la main : ils passent avant la suite de la liste.
    ajoutes: VecDeque<Titre>,
    /// Celui qui joue, quand il vient des ajoutés.
    hors_liste: Option<Titre>,
    pub hasard: bool,
    pub repeter: Repeter,
    graine: u64,
}
impl File {
    pub fn nouvelle(graine: u64) -> File {
        File { graine: graine | 1, ..Default::default() }
    }
    /// Un nombre au hasard entre 0 et `n` - 1 (xorshift).
    fn tirer(&mut self, n: usize) -> usize {
        self.graine ^= self.graine << 13;
        self.graine ^= self.graine >> 7;
        self.graine ^= self.graine << 17;
        (self.graine >> 11) as usize % n.max(1)
    }
    fn melanger(&mut self, depuis: usize) {
        for i in (depuis + 1..self.ordre.len()).rev() {
            let j = depuis + self.tirer(i + 1 - depuis);
            self.ordre.swap(i, j);
        }
    }
    /// Une nouvelle liste, en commençant par `n` (ou n'importe lequel, au hasard).
    pub fn poser(&mut self, source: &str, nom: &str, liste: Vec<Titre>, n: Option<usize>) {
        (self.source, self.nom_source) = (source.into(), nom.into());
        self.ordre = (0..liste.len() as u32).collect();
        self.liste = liste;
        self.hors_liste = None;
        self.rang = n.unwrap_or(0).min(self.ordre.len().saturating_sub(1));
        if self.hasard && !self.ordre.is_empty() {
            let premier = n.unwrap_or_else(|| self.tirer(self.ordre.len())).min(self.ordre.len() - 1);
            self.ordre.swap(0, premier);
            self.rang = 0;
            self.melanger(1);
        }
    }
    pub fn actuel(&self) -> Option<&Titre> {
        self.hors_liste.as_ref().or_else(|| self.liste.get(*self.ordre.get(self.rang)? as usize))
    }
    pub fn vide(&self) -> bool {
        self.actuel().is_none()
    }
    /// Celui d'après, sans avancer. `seul` : on ne tient pas compte de « répéter ce titre » (la personne a cliqué sur Suivant).
    pub fn prochain(&self, seul: bool) -> Option<&Titre> {
        if self.repeter == Repeter::Un && !seul {
            return self.actuel();
        }
        self.ajoutes.front().or_else(|| {
            let r = if self.rang + 1 < self.ordre.len() { self.rang + 1 } else if self.repeter == Repeter::Non { return None } else { 0 };
            self.liste.get(*self.ordre.get(r)? as usize)
        })
    }
    /// Avance. Rend faux à la fin de la liste.
    pub fn avancer(&mut self, seul: bool) -> bool {
        if self.repeter == Repeter::Un && !seul {
            return !self.vide();
        }
        if let Some(t) = self.ajoutes.pop_front() {
            self.hors_liste = Some(t);
            return true;
        }
        if self.rang + 1 < self.ordre.len() {
            self.hors_liste = None;
            self.rang += 1;
            return true;
        }
        if self.repeter == Repeter::Non || self.ordre.is_empty() {
            return false;
        }
        (self.hors_liste, self.rang) = (None, 0);
        if self.hasard {
            self.melanger(0);
        }
        true
    }
    /// Revient au précédent. Rend faux s'il n'y en a pas : le titre reprend au début.
    pub fn reculer(&mut self) -> bool {
        // Il avait interrompu la liste : on y revient, s'il y en a une.
        if self.hors_liste.is_some() {
            if self.ordre.is_empty() {
                return false;
            }
            self.hors_liste = None;
            return true;
        }
        if self.rang > 0 {
            self.rang -= 1;
            return true;
        }
        if self.repeter == Repeter::Tout && self.ordre.len() > 1 {
            self.rang = self.ordre.len() - 1;
            return true;
        }
        false
    }
    /// Change l'ordre sans couper le titre en cours.
    pub fn hasard(&mut self, oui: bool) {
        if self.hasard == oui {
            return;
        }
        self.hasard = oui;
        let Some(ici) = self.ordre.get(self.rang).copied() else { return };
        self.ordre = (0..self.liste.len() as u32).collect();
        if oui {
            self.ordre.swap(0, ici as usize);
            self.rang = 0;
            self.melanger(1);
        } else {
            self.rang = ici as usize;
        }
    }
    pub fn ajouter(&mut self, t: Titre) {
        self.ajoutes.push_back(t);
    }
    pub fn retirer(&mut self, n: usize) {
        self.ajoutes.remove(n);
    }
    pub fn vider_ajoutes(&mut self) {
        self.ajoutes.clear();
    }
    /// Retire tout ce qui vient de Spotify, sans toucher au fichier de ce PC qui joue. Une liste vient toujours d'un seul endroit.
    pub fn oublier_spotify(&mut self) {
        let de_spotify = |t: &Titre| t.uri.starts_with("spotify:");
        self.ajoutes.retain(|t| !de_spotify(t));
        self.hors_liste.take_if(|t| de_spotify(t));
        if self.liste.iter().any(de_spotify) {
            (self.liste, self.ordre, self.rang) = (vec![], vec![], 0);
            (self.source, self.nom_source) = (String::new(), String::new());
        }
    }
    pub fn ajoutes(&self) -> &VecDeque<Titre> {
        &self.ajoutes
    }
    /// La suite de la liste, `n` au plus, avec leur place dans l'ordre.
    pub fn suite(&self, n: usize) -> impl Iterator<Item = (usize, &Titre)> {
        self.ordre.iter().enumerate().skip(self.rang + 1).take(n).filter_map(|(r, i)| Some((r, self.liste.get(*i as usize)?)))
    }
    pub fn sauter(&mut self, rang: usize) -> bool {
        let oui = rang < self.ordre.len();
        if oui {
            (self.rang, self.hors_liste) = (rang, None);
        }
        oui
    }
    /// Un titre dont on n'avait que l'adresse est maintenant connu.
    pub fn completer(&mut self, t: &Titre) {
        for x in self.liste.iter_mut().chain(self.ajoutes.iter_mut()).chain(self.hors_liste.iter_mut()).filter(|x| x.nom.is_empty() && x.uri == t.uri) {
            *x = t.clone();
        }
    }
    /// Les adresses des prochains titres pas encore connus.
    pub fn inconnus(&self, n: usize) -> Vec<String> {
        self.actuel().into_iter().chain(self.suite(n).map(|x| x.1)).filter(|t| t.nom.is_empty()).map(|t| t.uri.to_string()).collect()
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn liste(n: usize) -> Vec<Titre> {
        (0..n).map(|i| Titre { uri: format!("x:{i}").into(), nom: format!("T{i}").into(), ..Default::default() }).collect()
    }
    fn ici(f: &File) -> String {
        f.actuel().map_or("-".into(), |t| t.nom.to_string())
    }
    #[test]
    fn dans_l_ordre() {
        let mut f = File::nouvelle(7);
        assert!(f.vide() && !f.avancer(true) && !f.reculer());
        f.poser("s", "S", liste(3), Some(1));
        assert_eq!(ici(&f), "T1");
        assert!(f.avancer(false) && ici(&f) == "T2" && f.prochain(false).is_none() && !f.avancer(false) && ici(&f) == "T2");
        f.repeter = Repeter::Tout;
        assert_eq!(f.prochain(false).unwrap().nom, "T0".into());
        assert!(f.avancer(false) && ici(&f) == "T0" && f.reculer() && ici(&f) == "T2");
        f.repeter = Repeter::Un;
        assert!(f.avancer(false) && ici(&f) == "T2" && f.avancer(true) && ici(&f) == "T0", "« Suivant » avance même en répétant ce titre");
    }
    #[test]
    fn ajoutes_a_la_main() {
        let mut f = File::nouvelle(7);
        f.poser("s", "S", liste(3), Some(0));
        let a = |n: &str| Titre { uri: n.into(), nom: n.into(), ..Default::default() };
        f.ajouter(a("A"));
        f.ajouter(a("B"));
        f.ajouter(a("C"));
        f.retirer(1);
        assert_eq!(f.prochain(false).unwrap().nom, "A".into());
        assert!(f.avancer(false) && ici(&f) == "A" && f.reculer() && ici(&f) == "T0", "on revient à la liste");
        assert!(f.avancer(false) && ici(&f) == "C" && f.avancer(false) && ici(&f) == "T1");
        assert_eq!(f.suite(9).map(|x| x.1.nom.to_string()).collect::<Vec<_>>(), ["T2"]);
        assert!(f.sauter(2) && ici(&f) == "T2" && !f.sauter(3));
    }
    #[test]
    fn au_hasard() {
        let mut f = File::nouvelle(99);
        f.poser("s", "S", liste(50), Some(10));
        f.hasard(true);
        assert_eq!(ici(&f), "T10", "le titre en cours ne change pas");
        let mut vus = vec![ici(&f)];
        while f.avancer(false) {
            vus.push(ici(&f));
        }
        assert_ne!(vus[1..4], ["T11", "T12", "T13"]);
        let mut tri = vus.clone();
        tri.sort();
        tri.dedup();
        assert_eq!((vus.len(), tri.len()), (50, 50), "chacun une seule fois");
        let fin = ici(&f);
        f.hasard(false);
        assert_eq!(ici(&f), fin);
        f.poser("s", "S", vec![], None);
        assert!(f.vide());
        f.hasard = true;
        f.poser("s", "S", liste(1), None);
        assert_eq!(ici(&f), "T0");
    }
    /// Après « Se déconnecter » : il ne reste que les fichiers de ce PC, et celui qui joue continue.
    #[test]
    fn sans_spotify() {
        let v = |de: &str| (0..3).map(|n| Titre { uri: format!("{de}:{n}").into(), nom: format!("{de}:{n}").as_str().into(), ..Default::default() }).collect::<Vec<_>>();
        let (s, f) = (v("spotify:track"), v("fichier"));
        // Un fichier de sa liste, avec des titres de Spotify ajoutés.
        let mut a = File::nouvelle(5);
        a.poser("s", "S", f.clone(), Some(1));
        a.ajouter(s[0].clone());
        a.ajouter(f[0].clone());
        a.oublier_spotify();
        assert_eq!((ici(&a), a.ajoutes().len()), ("fichier:1".into(), 1));
        assert!(a.avancer(false) && ici(&a) == "fichier:0" && a.avancer(false) && ici(&a) == "fichier:2");
        // Un fichier ajouté au milieu d'une liste de Spotify.
        let mut a = File::nouvelle(5);
        a.poser("s", "S", s, Some(0));
        a.ajouter(f[0].clone());
        assert!(a.avancer(false));
        a.oublier_spotify();
        assert_eq!((ici(&a), a.suite(9).count()), ("fichier:0".into(), 0));
        assert!(!a.reculer() && ici(&a) == "fichier:0", "rien avant lui : il reste là");
        assert!(!a.avancer(false));
    }
    #[test]
    fn completer() {
        let mut f = File::nouvelle(3);
        f.poser("s", "S", vec![Titre { uri: "x:1".into(), ..Default::default() }], None);
        assert_eq!(f.inconnus(5), ["x:1"]);
        f.completer(&liste(2)[1]);
        assert_eq!((ici(&f), f.inconnus(5).len()), ("T1".into(), 0));
    }
}
