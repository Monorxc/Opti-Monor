//! Les paroles au format LRC : « [01:23.45]Une phrase ». Le module demande à lrclib.net, et seulement s'il est allumé et qu'on regarde les paroles. Il y envoie le titre, l'artiste, l'album et la durée, rien d'autre.
use crate::langue::t;
use crate::web;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ligne {
    pub ms: u32,
    pub texte: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Paroles {
    /// Une phrase après l'autre, chacune à son moment.
    Calees(Vec<Ligne>),
    Simples(Vec<String>),
    Instrumental,
}
/// « 01:23.45 » en millisecondes.
fn moment(s: &str) -> Option<u32> {
    let (m, r) = s.trim().split_once(':')?;
    let (s, f) = r.split_once(['.', ':']).unwrap_or((r, ""));
    let (m, s): (u32, u32) = (m.parse().ok()?, s.parse().ok()?);
    let f = match f.len() {
        0 => 0,
        n if f.bytes().all(|c| c.is_ascii_digit()) => f[..n.min(3)].parse::<u32>().ok()? * [100, 10, 1][n.min(3) - 1],
        _ => return None,
    };
    (s < 60).then(|| m * 60_000 + s * 1000 + f)
}
pub fn lire(lrc: &str) -> Vec<Ligne> {
    let mut decalage = 0i64;
    let mut v = vec![];
    for l in lrc.trim_start_matches('\u{feff}').lines() {
        let (mut reste, mut moments) = (l.trim(), vec![]);
        while let Some((dans, suite)) = reste.strip_prefix('[').and_then(|r| r.split_once(']')) {
            match moment(dans) {
                Some(ms) => moments.push(ms),
                None => {
                    if let Some(d) = dans.strip_prefix("offset:") {
                        decalage = d.trim().trim_start_matches('+').parse().unwrap_or(0);
                    }
                }
            }
            reste = suite.trim_start();
        }
        // Certains fichiers donnent aussi l'heure de chaque mot, « <01:02.03> » : on ne garde que le texte.
        let mut texte = String::with_capacity(reste.len());
        let mut r = reste;
        while let Some((avant, x)) = r.split_once('<') {
            texte += avant;
            r = match x.split_once('>').filter(|(d, _)| moment(d).is_some()) {
                Some((_, apres)) => apres,
                None => {
                    texte.push('<');
                    x
                }
            };
        }
        texte += r;
        v.extend(moments.into_iter().map(|ms| Ligne { ms, texte: texte.trim().into() }));
    }
    // « offset » positif : les paroles arrivent plus tôt.
    for l in &mut v {
        l.ms = (l.ms as i64 - decalage).max(0) as u32;
    }
    v.sort_by_key(|l| l.ms);
    v
}
/// La phrase en cours. `None` : la première n'a pas commencé.
pub fn en_cours(v: &[Ligne], ms: u32) -> Option<usize> {
    v.partition_point(|l| l.ms <= ms).checked_sub(1)
}
/// Quand la phrase change : c'est le seul moment où il faut redessiner.
pub fn prochain(v: &[Ligne], ms: u32) -> Option<u32> {
    v.get(v.partition_point(|l| l.ms <= ms)).map(|l| l.ms - ms)
}

/// Demande à lrclib.net. Sans compte, sans clé.
pub fn demander(nom: &str, artiste: &str, album: &str, duree_ms: u32) -> Result<Paroles, String> {
    let q = |s: &str| web::pour_adresse(s);
    let u = format!("https://lrclib.net/api/get?track_name={}&artist_name={}&album_name={}&duration={}", q(nom), q(artiste), q(album), (duree_ms + 500) / 1000);
    let r = web::prendre(&u, "", 12, 1 << 20).map_err(|e| if e.0 == 404 { t("Pas de paroles pour ce titre.").to_string() } else { e.1 })?;
    choisir(&r)
}
fn choisir(json: &[u8]) -> Result<Paroles, String> {
    let v: serde_json::Value = serde_json::from_slice(json).map_err(|_| t("Pas de paroles pour ce titre.").to_string())?;
    if v["instrumental"].as_bool() == Some(true) {
        return Ok(Paroles::Instrumental);
    }
    let calees = lire(v["syncedLyrics"].as_str().unwrap_or(""));
    if !calees.is_empty() {
        return Ok(Paroles::Calees(calees));
    }
    let simples: Vec<String> = v["plainLyrics"].as_str().unwrap_or("").lines().map(|l| l.trim().to_string()).collect();
    if simples.iter().any(|l| !l.is_empty()) { Ok(Paroles::Simples(simples)) } else { Err(t("Pas de paroles pour ce titre.").into()) }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lecture() {
        let v = lire("[ar:Quelqu'un]\n[00:01.5]Un\r\n[00:10.25][00:20.250]Refrain\n[01:02]<01:02.00>Mot <01:02.50>à mot\n[00:05.00]\nSans heure\n[1:99.0]faux\n[00:30.00]a < b");
        let dit: Vec<String> = v.iter().map(|l| format!("{} {}", l.ms, l.texte)).collect();
        assert_eq!(dit, ["1500 Un", "5000 ", "10250 Refrain", "20250 Refrain", "30000 a < b", "62000 Mot à mot"]);
        assert_eq!(lire("[offset:500]\n[00:01.00]A\n[00:00.10]B").iter().map(|l| l.ms).collect::<Vec<_>>(), [0, 500]);
        assert!(lire("").is_empty() && lire("[]\n[x").is_empty());
    }
    #[test]
    fn au_bon_moment() {
        let v = lire("[00:01.00]A\n[00:03.00]B");
        assert_eq!([0, 999, 1000, 2999, 3000, 99999].map(|ms| en_cours(&v, ms)), [None, None, Some(0), Some(0), Some(1), Some(1)]);
        assert_eq!([0, 1000, 2500, 3000].map(|ms| prochain(&v, ms)), [Some(1000), Some(2000), Some(500), None]);
        assert_eq!((en_cours(&[], 5), prochain(&[], 5)), (None, None));
    }
    #[test]
    fn reponse_du_site() {
        assert_eq!(choisir(br#"{"instrumental":true}"#), Ok(Paroles::Instrumental));
        assert!(matches!(choisir(br#"{"syncedLyrics":"[00:01.00] A","plainLyrics":"A"}"#), Ok(Paroles::Calees(v)) if v[0].texte == "A"));
        assert_eq!(choisir(br#"{"syncedLyrics":null,"plainLyrics":"A\nB"}"#), Ok(Paroles::Simples(vec!["A".into(), "B".into()])));
        assert!(choisir(br#"{"syncedLyrics":null,"plainLyrics":null}"#).is_err() && choisir(b"<html>").is_err());
    }
}
