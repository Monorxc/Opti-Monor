//! Ce qui se montre et se joue : un titre, une carte (playlist, album, artiste) et une liste. D'où qu'il vienne, un titre a la même forme.
use std::sync::Arc;

pub type Mot = Arc<str>;

/// `uri` dit d'où il vient : « spotify:track:... », « fichier:C:\... » ou « demo:3 ». Un nom vide : on n'a encore que son adresse.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Titre {
    pub uri: Mot,
    pub nom: Mot,
    /// Tous, à la suite : « A, B ».
    pub artistes: Mot,
    pub artiste_uri: Mot,
    pub album: Mot,
    pub album_uri: Mot,
    /// Où prendre sa pochette ; vide : il n'en a pas.
    pub pochette: Mot,
    pub duree: u32,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carte {
    pub uri: Mot,
    pub nom: Mot,
    pub sous: Mot,
    pub pochette: Mot,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Genre {
    #[default]
    Playlist,
    Album,
    Artiste,
    Aimes,
    Recherche,
    Fichiers,
}
#[derive(Clone, Debug, Default)]
pub struct Liste {
    pub uri: Mot,
    pub genre: Genre,
    pub nom: Mot,
    pub sous: Mot,
    pub pochette: Mot,
    pub titres: Vec<Titre>,
    /// Les albums d'un artiste, ou ce qu'une recherche a trouvé en plus des titres.
    pub cartes: Vec<Carte>,
    /// Elle arrive encore.
    pub attend: bool,
    pub souci: String,
}
impl Liste {
    pub fn en_route(uri: &str, nom: &str, genre: Genre) -> Liste {
        Liste { uri: uri.into(), nom: nom.into(), genre, attend: true, ..Default::default() }
    }
    pub fn duree(&self) -> u64 {
        self.titres.iter().map(|t| t.duree as u64).sum()
    }
}
/// « 3:05 », « 1:02:09 ».
pub fn duree(ms: u32) -> String {
    let s = ms / 1000;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}
/// Pour chercher sans accents ni majuscules.
pub fn simple(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' | 'ì' => 'i',
        'ô' | 'ö' | 'ó' | 'ò' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        '’' => '\'',
        c => c,
    }).collect()
}
/// Tous les mots cherchés sont dans le nom, l'artiste ou l'album.
pub fn trouve(t: &Titre, mots: &[String]) -> bool {
    let tout = simple(&format!("{} {} {}", t.nom, t.artistes, t.album));
    mots.iter().all(|m| tout.contains(m.as_str()))
}
pub fn mots(q: &str) -> Vec<String> {
    simple(q).split_whitespace().map(str::to_string).collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn affichage() {
        assert_eq!([0, 59_999, 65_000, 3_729_000].map(duree), ["0:00", "0:59", "1:05", "1:02:09"]);
    }
    #[test]
    fn recherche() {
        let t = Titre { nom: "Été à Nice".into(), artistes: "Zoé".into(), album: "Bleu".into(), ..Default::default() };
        assert!(trouve(&t, &mots("ete ZOE")) && trouve(&t, &mots(" bleu  nice ")) && !trouve(&t, &mots("ete paris")) && trouve(&t, &mots("")));
    }
}
