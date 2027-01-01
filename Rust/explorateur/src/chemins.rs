//! Les chemins : tels que la personne les écrit, tels que Windows les veut, et ce qui se voit dans la barre d'adresse. Rien ici ne regarde le disque.
use std::ffi::{OsStr, OsString};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Component, Path, PathBuf, Prefix};

/// Tel que Windows accepte de l'ouvrir même au-delà de 260 caractères, avec le zéro final.
pub fn long(p: &Path) -> Vec<u16> {
    let u: Vec<u16> = p.as_os_str().encode_wide().collect();
    let commence = |d: &str| u.len() >= d.len() && d.encode_utf16().zip(&u).all(|(a, b)| a == *b);
    let mut v: Vec<u16> = Vec::with_capacity(u.len() + 9);
    if commence("\\\\?\\") || commence("\\\\.\\") {
        v.extend(&u);
    } else if commence("\\\\") {
        v.extend("\\\\?\\UNC".encode_utf16());
        v.extend(&u[1..]);
    } else {
        v.extend("\\\\?\\".encode_utf16());
        v.extend(&u);
    }
    v.push(0);
    v
}
/// Le même, pour les fonctions de Rust qui ouvrent un fichier : même au-delà de 260 caractères, et « a. » n'y devient pas « a ».
pub fn pour_ouvrir(p: &Path) -> PathBuf {
    let c = long(p);
    OsString::from_wide(&c[..c.len() - 1]).into()
}
/// Avec le zéro final, sans rien d'autre.
pub fn large(p: impl AsRef<OsStr>) -> Vec<u16> {
    p.as_ref().encode_wide().chain([0]).collect()
}
fn variables(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    let mut o = vec![0u16; 4096];
    let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&windows::core::HSTRING::from(s), Some(&mut o)) } as usize;
    if n == 0 || n > o.len() { s.into() } else { String::from_utf16_lossy(&o[..n - 1]) }
}
/// Ce que la personne a écrit ou collé dans la barre d'adresse : guillemets, %VARIABLES%, « / », « file:/// », « c: ».
pub fn compris(texte: &str) -> Option<PathBuf> {
    let s = texte.trim().trim_matches('"').trim();
    let s = match s.get(..8) {
        Some(d) if d.eq_ignore_ascii_case("file:///") => sans_pourcents(&s[8..]),
        _ => variables(s),
    };
    net(Path::new(&s.replace('/', "\\")))
}
/// Ce que Windows nous passe à ouvrir. Un disque arrive en « "D:\" » : la barre mange le guillemet, et il reste « D:" ».
pub fn de_windows(a: &OsStr) -> Option<PathBuf> {
    let u: Vec<u16> = a.encode_wide().collect();
    let n = u.iter().rposition(|c| *c != b'"' as u16).map_or(0, |n| n + 1);
    net(Path::new(&OsString::from_wide(&u[..n])))
}
fn sans_pourcents(s: &str) -> String {
    let (o, mut r, mut i) = (s.as_bytes(), vec![], 0);
    while i < o.len() {
        let x = (o[i] == b'%').then(|| s.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())).flatten();
        r.push(x.unwrap_or(o[i]));
        i += if x.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&r).into_owned()
}
/// Un chemin entier, sans « .. » ni barre à la fin. `None` : il ne commence ni par un disque, ni par un nom de serveur.
pub fn net(p: &Path) -> Option<PathBuf> {
    let mut u: OsString = p.as_os_str().into();
    // Le même, sans sa forme longue : c'est nous qui la remettons.
    if let Some(s) = p.to_str() {
        if let Some(r) = s.strip_prefix("\\\\?\\UNC\\") {
            u = format!("\\\\{r}").into();
        } else if let Some(r) = s.strip_prefix("\\\\?\\") {
            u = r.into();
        }
    }
    if u.len() == 2 && u.as_encoded_bytes()[1] == b':' {
        u.push("\\");
    }
    let p = PathBuf::from(u);
    let mut c = p.components();
    let ok = match c.next() {
        Some(Component::Prefix(x)) => match x.kind() {
            Prefix::Disk(_) => c.next() == Some(Component::RootDir),
            Prefix::UNC(s, d) => !s.is_empty() && !d.is_empty(),
            _ => false,
        },
        _ => false,
    };
    if !ok || p.as_os_str().encode_wide().any(|c| c < 32) {
        return None;
    }
    let e = std::path::absolute(&p).ok()?;
    let mut r: PathBuf = e.components().collect();
    // « c:\ » s'écrit « C:\ ».
    if let Some(s) = r.to_str().filter(|s| s.as_bytes()[1] == b':' && s.as_bytes()[0].is_ascii_lowercase()) {
        r = format!("{}{}", s[..1].to_uppercase(), &s[1..]).into();
    }
    Some(r)
}
/// Le message qui dit à la fenêtre quels fichiers choisir ; 1 est celui qui ouvre un dossier.
pub const CHOISIR: usize = 3;
/// Où ce programme range ses données, et où est écrite la langue choisie dans Opti Monor.
/// Livré dans `Application\Lanceur` : `Application\Donnees\dossiers`. Ailleurs : un dossier `dossiers` à côté du programme.
pub fn places(exe: &Path) -> (PathBuf, PathBuf) {
    let d = exe.parent().unwrap_or(exe);
    match d.parent().filter(|_| d.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Lanceur"))) {
        Some(p) => (p.join(r"Donnees\dossiers"), p.join(r"Donnees\langue.txt")),
        None => (d.join("dossiers"), d.join(r"dossiers\langue.txt")),
    }
}
pub fn meme(a: &Path, b: &Path) -> bool {
    a == b || a.as_os_str().to_string_lossy().to_lowercase().trim_end_matches('\\') == b.as_os_str().to_string_lossy().to_lowercase().trim_end_matches('\\')
}
/// `a` est-il `b`, ou quelque part dedans ?
pub fn dedans(a: &Path, b: &Path) -> bool {
    let (a, b) = (cle(a), cle(b));
    a == b || a.len() > b.len() && a.starts_with(&b) && a.as_bytes()[b.len()] == b'\\'
}
/// Un chemin tel qu'on le compare : Windows ne distingue pas les majuscules.
pub fn cle(p: &Path) -> String {
    p.as_os_str().to_string_lossy().to_lowercase().trim_end_matches('\\').to_string()
}
/// « C: » ou « \\serveur\partage » : deux chemins de la même racine sont sur le même disque.
pub fn racine(p: &Path) -> PathBuf {
    p.ancestors().last().unwrap_or(p).into()
}
pub fn est_racine(p: &Path) -> bool {
    p.parent().is_none()
}
/// Le nom à montrer : celui du dossier, ou « C: » pour un disque.
pub fn nom(p: &Path) -> String {
    match p.file_name() {
        Some(n) => n.to_string_lossy().into_owned(),
        None => p.to_string_lossy().trim_end_matches('\\').to_string(),
    }
}
/// Chaque morceau de la barre d'adresse, avec l'endroit où il mène.
pub fn miettes(p: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = p.ancestors().map(|a| (nom(a), a.to_path_buf())).collect();
    v.reverse();
    v
}
/// Ce nom peut-il être donné ? Sinon, pourquoi, en une phrase.
pub fn nom_refuse(n: &str) -> Option<&'static str> {
    use crate::langue::t;
    const RESERVES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];
    let base = n.split('.').next().unwrap_or("").trim_end().to_lowercase();
    if n.trim().is_empty() {
        Some(t("Écris un nom."))
    } else if n.chars().any(|c| "\\/:*?\"<>|".contains(c) || (c as u32) < 32) {
        Some(t("Un nom ne peut pas contenir \\ / : * ? \" < > |"))
    } else if n.ends_with(['.', ' ']) {
        Some(t("Un nom ne peut pas finir par un point ou une espace."))
    } else if RESERVES[..4].contains(&base.as_str()) || (base.len() == 4 && RESERVES[4..].contains(&&base[..3]) && base.as_bytes()[3].is_ascii_digit()) {
        Some(t("Windows garde ce nom pour lui."))
    } else if n.encode_utf16().count() > 255 {
        Some(t("Ce nom est trop long."))
    } else {
        None
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn ou_sont_les_donnees() {
        let p = |s: &str| { let (a, b) = places(Path::new(s)); (a.to_string_lossy().into_owned(), b.to_string_lossy().into_owned()) };
        assert_eq!(p(r"D:\Opti\Application\Lanceur\Dossiers.exe"), (r"D:\Opti\Application\Donnees\dossiers".into(), r"D:\Opti\Application\Donnees\langue.txt".into()));
        assert_eq!(p(r"D:\Essai\Dossiers.exe").0, r"D:\Essai\dossiers");
    }
    #[test]
    fn ce_que_windows_passe() {
        let p = |s: &str| de_windows(OsStr::new(s)).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(p("D:\""), Some("D:\\".into()));
        assert_eq!(p("C:\\Un dossier 100%"), Some("C:\\Un dossier 100%".into()));
        assert_eq!(p("C:\\%TEMP%\\é"), Some("C:\\%TEMP%\\é".into()), "un nom, pas une variable");
        assert_eq!((p(""), p("\""), p("::{645FF040-5081-101B-9F08-00AA002F954E}")), (None, None, None));
    }
    #[test]
    fn ce_qui_est_ecrit() {
        let c = |s: &str| compris(s).map(|p| p.to_string_lossy().into_owned());
        for (s, r) in [("c:", "C:\\"), (" \"D:\\Jeux\\\" ", "D:\\Jeux"), ("d:/a/../b/", "D:\\b"), ("\\\\serveur\\partage\\x", "\\\\serveur\\partage\\x"), ("file:///C:/Mes%20photos/%C3%A9t%C3%A9", "C:\\Mes photos\\été"), ("\\\\?\\C:\\long", "C:\\long")] {
            assert_eq!(c(s).as_deref(), Some(r), "{s}");
        }
        for s in ["", "bonjour", "\\\\serveur", "C:truc", "\\a", "file:///%"] {
            assert_eq!(c(s), None, "{s}");
        }
        assert!(c("%SystemRoot%").is_some_and(|x| x.to_lowercase().contains("windows")));
    }
    #[test]
    fn miettes_et_racines() {
        let m = |p: &str| miettes(Path::new(p)).into_iter().map(|x| x.0).collect::<Vec<_>>();
        assert_eq!(m("C:\\a\\b"), ["C:", "a", "b"]);
        assert_eq!(m("\\\\s\\p\\x"), ["\\\\s\\p", "x"]);
        assert_eq!(racine(Path::new("C:\\a\\b")), Path::new("C:\\"));
        assert!(est_racine(Path::new("C:\\")) && !est_racine(Path::new("C:\\a")));
        assert!(dedans(Path::new("C:\\A\\b"), Path::new("c:\\a")) && !dedans(Path::new("C:\\ab"), Path::new("C:\\a")) && dedans(Path::new("C:\\x"), Path::new("C:\\")));
        let l = |p: &str| String::from_utf16_lossy(&long(Path::new(p))).trim_end_matches('\0').to_string();
        assert_eq!((l("C:\\a"), l("\\\\s\\p")), ("\\\\?\\C:\\a".into(), "\\\\?\\UNC\\s\\p".into()));
    }
    #[test]
    fn noms_refuses() {
        for n in ["", "  ", "a/b", "a:b", "fin.", "fin ", "CON", "nul.txt", "com1", "a\u{7}"] {
            assert!(nom_refuse(n).is_some(), "{n}");
        }
        for n in ["Vacances", ".gitignore", "console", "com", "été 2026.jpg", "a..b"] {
            assert!(nom_refuse(n).is_none(), "{n}");
        }
    }
}
