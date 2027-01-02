//! Les textes sont écrits en français dans le code. L'anglais vient de `en.tsv`, rangé dans le programme.
use std::collections::HashMap;
use std::fmt::Display;
use std::path::Path;
use std::sync::OnceLock;

/// La table de ce programme : « français<tabulation>anglais ».
const ANGLAIS: &str = include_str!("../en.tsv");
static TABLE: OnceLock<Option<HashMap<&'static str, &'static str>>> = OnceLock::new();

/// `voulue` : « fr », « en », ou rien. Sans choix : celui de l'application (`fichier`), puis la langue de Windows.
pub fn charger(fichier: &Path, voulue: Option<&str>) {
    let choix = std::fs::read_to_string(fichier).unwrap_or_default().trim().trim_start_matches('\u{feff}').to_lowercase();
    let code = voulue.filter(|v| ["fr", "en"].contains(v)).map(str::to_string).or_else(|| (choix == "fr" || choix == "en").then_some(choix)).unwrap_or_else(windows);
    let _ = TABLE.set((code != "fr").then(table));
}
fn windows() -> String {
    let l = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    if l & 0x3ff == 0x0c { "fr" } else { "en" }.into()
}
fn table() -> HashMap<&'static str, &'static str> {
    ANGLAIS.trim_start_matches('\u{feff}').lines().filter_map(|l| l.split_once('\t')).filter(|(f, e)| !f.is_empty() && !e.is_empty()).collect()
}
pub fn anglais() -> bool {
    matches!(TABLE.get(), Some(Some(_)))
}
pub fn t(fr: &'static str) -> &'static str {
    match TABLE.get() {
        Some(Some(table)) => table.get(fr).copied().unwrap_or_else(|| {
            #[cfg(test)]
            panic!("sans anglais : {fr}");
            #[cfg(not(test))]
            fr
        }),
        _ => fr,
    }
}
/// Un texte à trous : %1, %2...
pub fn tf(fr: &'static str, trous: &[&dyn Display]) -> String {
    let mut r = t(fr).to_string();
    for (i, x) in trous.iter().enumerate() {
        r = r.replace(&format!("%{}", i + 1), &x.to_string());
    }
    r
}

/// Un texte qui sera traduit plus loin : le marquer ici suffit pour que l'essai le trouve.
pub const fn mot(fr: &'static str) -> &'static str {
    fr
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Tous les textes du code passés à `t` ou `tf` ont leur anglais, et la table ne garde rien d'inutile.
    #[test]
    fn tout_est_traduit() {
        let table = table();
        let mut vus = std::collections::HashSet::new();
        let mut manque = vec![];
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() {
            let s = std::fs::read_to_string(f.path()).unwrap();
            let s = s.split("#[cfg(test)]\nmod ").next().unwrap();
            for (i, _) in ["t(\"", "tf(\"", "l(\"", "mot(\""].iter().flat_map(|m| s.match_indices(m)) {
                if s[..i].ends_with(|c: char| c.is_alphanumeric() || c == '_') {
                    continue;
                }
                let d = i + s[i..].find('"').unwrap() + 1;
                let mut fin = d;
                let o = s.as_bytes();
                while o[fin] != b'"' {
                    fin += if o[fin] == b'\\' { 2 } else { 1 };
                }
                let mot = s[d..fin].replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\");
                if !table.contains_key(mot.as_str()) && !manque.contains(&mot) {
                    manque.push(mot.clone());
                }
                vus.insert(mot);
            }
        }
        let trop: Vec<_> = table.keys().filter(|k| !vus.contains(**k)).collect();
        assert!(manque.is_empty() && trop.is_empty(), "\nà traduire :\n{}\n\nen trop :\n{trop:?}", manque.join("\n"));
    }
}
