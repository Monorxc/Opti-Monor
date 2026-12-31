//! Les motifs des catalogues (`Outils.psd1`, `Demarrage.psd1`), des expressions régulières toutes simples : `^OCCT.*\.exe$`, `( \(\d+\))?`, `[AKS]?`, `[^a-f]`, `(?!...)`. Et les jokers (« *\WindowsApps\Claude_* »). Majuscules et minuscules se valent.
use std::iter::Peekable;
use std::str::Chars;

#[derive(Debug)]
enum Bout {
    Lettre(char),
    Tout,
    Chiffre,
    /// Une lettre parmi ces intervalles ; ou aucun d'eux.
    Parmi(Vec<(char, char)>, bool),
    Debut,
    Fin,
    /// `\b` : le début ou la fin d'un mot.
    Bord,
    Groupe(Vec<Suite>),
    /// Rien de tout cela ne doit suivre.
    Sauf(Vec<Suite>),
}
/// Un bout, et combien de fois il se répète.
type Suite = Vec<(Bout, usize, usize)>;
#[derive(Debug)]
pub struct Motif(Vec<Suite>);

fn petit(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}
impl Motif {
    pub fn nouveau(s: &str) -> Motif {
        Motif(choix(&mut s.chars().peekable()))
    }
    /// Rien si une parenthèse ou un crochet n'a pas son pareil.
    pub fn lire(s: &str) -> Option<Motif> {
        let (mut ouverts, mut crochet, mut suite) = (0i32, false, false);
        for c in s.chars() {
            match c {
                _ if suite => suite = false,
                '\\' => suite = true,
                ']' if crochet => crochet = false,
                _ if crochet => {}
                '[' => crochet = true,
                '(' => ouverts += 1,
                ')' => ouverts -= 1,
                _ => {}
            }
            if ouverts < 0 {
                return None;
            }
        }
        (ouverts == 0 && !crochet && !suite).then(|| Motif::nouveau(s))
    }
    pub fn trouve(&self, s: &str) -> bool {
        let s: Vec<char> = s.chars().map(petit).collect();
        (0..=s.len()).any(|i| un_de(&self.0, &s, i, &mut |_| true))
    }
}
fn choix(c: &mut Peekable<Chars>) -> Vec<Suite> {
    let mut v = vec![vec![]];
    while let Some(x) = c.next() {
        let bout = match x {
            ')' => break,
            '|' => {
                v.push(vec![]);
                continue;
            }
            '(' => {
                let mut sauf = false;
                if c.peek() == Some(&'?') {
                    c.next();
                    sauf = c.next() == Some('!'); // l'autre cas : « (?: »
                }
                let g = choix(c);
                if sauf { Bout::Sauf(g) } else { Bout::Groupe(g) }
            }
            '[' => parmi(c),
            '\\' => match c.next() {
                Some('d') => Bout::Chiffre,
                Some('b') => Bout::Bord,
                x => Bout::Lettre(petit(x.unwrap_or('\\'))),
            },
            '.' => Bout::Tout,
            '^' => Bout::Debut,
            '$' => Bout::Fin,
            x => Bout::Lettre(petit(x)),
        };
        let (mini, maxi) = match c.peek() {
            Some('?') => (0, 1),
            Some('*') => (0, usize::MAX),
            Some('+') => (1, usize::MAX),
            _ => (1, 1),
        };
        if (mini, maxi) != (1, 1) {
            c.next();
        }
        if let Some(s) = v.last_mut() {
            s.push((bout, mini, maxi));
        }
    }
    v
}
/// La suite d'un crochet ouvert, jusqu'à celui qui le ferme.
fn parmi(c: &mut Peekable<Chars>) -> Bout {
    let sauf = c.next_if_eq(&'^').is_some();
    let mut v: Vec<(char, char)> = vec![];
    while let Some(x) = c.next().filter(|x| *x != ']') {
        let x = petit(if x == '\\' { c.next().unwrap_or(x) } else { x });
        // « a-f » ; un tiret juste avant le crochet est un vrai tiret.
        let mut apres = c.clone();
        match (apres.next(), apres.next()) {
            (Some('-'), Some(fin)) if fin != ']' => {
                *c = apres;
                v.push((x, petit(fin)));
            }
            _ => v.push((x, x)),
        }
    }
    Bout::Parmi(v, sauf)
}
fn un_de(v: &[Suite], s: &[char], i: usize, apres: &mut dyn FnMut(usize) -> bool) -> bool {
    v.iter().any(|x| suite(x, 0, s, i, apres))
}
/// `deja` : combien de fois le premier bout a déjà servi.
fn suite(v: &[(Bout, usize, usize)], deja: usize, s: &[char], i: usize, apres: &mut dyn FnMut(usize) -> bool) -> bool {
    let Some((b, mini, maxi)) = v.first() else { return apres(i) };
    // Le plus possible d'abord, puis de moins en moins. Un tour qui n'avance pas ne se refait pas.
    let encore = deja < *maxi && une_fois(b, s, i, &mut |j| (j > i || deja < *mini) && suite(v, deja + 1, s, j, apres));
    encore || (deja >= *mini && suite(&v[1..], 0, s, i, apres))
}
fn une_fois(b: &Bout, s: &[char], i: usize, apres: &mut dyn FnMut(usize) -> bool) -> bool {
    let lettre = |f: &dyn Fn(char) -> bool| s.get(i).is_some_and(|c| f(*c));
    let ici = match b {
        Bout::Debut => return i == 0 && apres(i),
        Bout::Fin => return i == s.len() && apres(i),
        Bout::Bord => {
            let mot = |n: Option<usize>| n.and_then(|n| s.get(n)).is_some_and(|c| c.is_alphanumeric() || *c == '_');
            return mot(i.checked_sub(1)) != mot(Some(i)) && apres(i);
        }
        Bout::Groupe(v) => return un_de(v, s, i, apres),
        Bout::Sauf(v) => return !un_de(v, s, i, &mut |_| true) && apres(i),
        Bout::Lettre(x) => lettre(&|c| c == *x),
        Bout::Chiffre => lettre(&|c| c.is_ascii_digit()),
        Bout::Parmi(v, sauf) => lettre(&|c| v.iter().any(|(a, b)| (*a..=*b).contains(&c)) != *sauf),
        Bout::Tout => i < s.len(),
    };
    ici && apres(i + 1)
}


/// « * » vaut n'importe quoi, « ? » une seule lettre ; le reste doit être pareil, du début à la fin.
pub fn joker(motif: &str, texte: &str) -> bool {
    let (m, t): (Vec<char>, Vec<char>) = (motif.to_lowercase().chars().collect(), texte.to_lowercase().chars().collect());
    let (mut i, mut j, mut etoile) = (0, 0, None);
    while j < t.len() {
        match m.get(i) {
            Some('*') => {
                etoile = Some((i, j));
                i += 1;
            }
            Some(c) if *c == '?' || *c == t[j] => (i, j) = (i + 1, j + 1),
            _ => {
                let Some((e, d)) = etoile else { return false };
                etoile = Some((e, d + 1));
                (i, j) = (e + 1, d + 1);
            }
        }
    }
    m[i..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn motifs_du_catalogue() {
        let ok = |m: &str, oui: &[&str], non: &[&str]| {
            let m = Motif::nouveau(m);
            oui.iter().for_each(|s| assert!(m.trouve(s), "{s}"));
            non.iter().for_each(|s| assert!(!m.trouve(s), "{s}"));
        };
        ok("^HWiNFO.*\\.exe$", &["HWiNFO64.exe", "hwinfo.EXE"], &["xHWiNFO.exe", "HWiNFO64.exe.bak", "HWiNFOexe"]);
        ok("^DiskInfo(32|64)[AKS]?\\.exe$", &["DiskInfo64S.exe", "diskinfo32.exe", "DiskInfo64k.exe"], &["DiskInfo.exe", "DiskInfo64Z.exe"]);
        ok("^geek(64)?( \\(\\d+\\))?\\.exe$", &["geek.exe", "geek64.exe", "geek (1).exe", "geek64 (12).exe"], &["geek ().exe", "geeks.exe"]);
        // Les versions en ligne de commande ne s'ouvrent pas.
        ok("^autoruns(?!c(64)?a?\\.exe$|64a\\.exe$).*\\.exe$", &["Autoruns.exe", "autoruns64.exe", "Autorunscopie.exe"], &["autorunsc.exe", "autorunsc64.exe", "autorunsc64a.exe", "Autoruns64a.exe"]);
        ok("^O&O ShutUp10", &["O&O ShutUp10++"], &["ShutUp10"]);
        ok("^DSX$", &["DSX"], &["DSX+"]);
        ok("(?:^a$)|(?:^b+$)", &["a", "bbb"], &["ab", ""]);
        ok("Dedicated Server|\\bSDK\\b|^Proton ", &["Source SDK", "SDK 2", "Proton 9", "Rust Dedicated Server"], &["SDKs", "MonSDK", "Un Proton 9"]);
        ok("^(node_modules|\\.git|obj)$", &["OBJ", ".git"], &["xgit", "objet"]);
    }
    #[test]
    fn motifs() {
        let oui = |m: &str, t: &str| Motif::lire(m).unwrap().trouve(t);
        assert!(oui(r"\\Teams(\\|\.exe)", r"C:\Prog\TEAMS\x") && !oui(r"\\Teams(\\|\.exe)", r"C:\Teamspeak"));
        assert!(oui("nv(?!peak)", "NvContainer") && !oui("^nv(?!peak)", "nvpeak"));
        assert!(oui(r"\bHP\b", "le HP Smart") && !oui(r"\bHP\b", "PHPA"));
        assert!(oui("ge(32|64)?$", "bridge64") && oui("[SM]teams?", "msteam") && !oui("^[^a]", "abc"));
        assert!(oui("a.*c", "xxabbbcd") && oui(r"\(x86\)", "Program Files (x86)") && oui("(?:ab)+c", "ababc"));
        assert!(Motif::lire("(a").is_none() && Motif::lire("a)").is_none() && Motif::lire("[a").is_none() && Motif::lire("\\(a").is_some());
        assert!(oui("^[0-9a-f-]+$", "12ab-CD") && !oui("^[0-9a-f-]+$", "12x") && oui("^(jeu|jeux)$", "jeux"));
    }
    #[test]
    fn jokers() {
        assert!(joker(r"*\WindowsApps\Claude_*", r"C:\Program Files\windowsapps\claude_1.2\app\claude.exe"));
        assert!(joker("a*b?d", "aXbXbcd") && !joker("a*b?d", "aXbd") && joker("*", "") && !joker("", "a"));
    }
}
