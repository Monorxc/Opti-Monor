//! Les deux langues. Le français est dans le code ; `anglais.tsv` donne l'anglais : une ligne par texte, une tabulation entre les deux.
//! La langue est celle d'Opti Monor, sinon celle de Windows. Un texte sans traduction reste en français.
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use windows::Win32::Globalization::GetUserDefaultUILanguage;

static ANGLAIS: AtomicBool = AtomicBool::new(false);
const TABLE: &str = include_str!("anglais.tsv");

/// Les textes montrés sans traduction pendant un essai en anglais.
#[cfg(feature = "scenario")]
pub static MANQUES: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

fn table() -> &'static HashMap<&'static str, &'static str> {
    static T: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    T.get_or_init(|| TABLE.lines().filter_map(|l| l.split_once('\t')).collect())
}
/// `voulue` : « fr » ou « en », demandé en ouvrant la barre.
pub fn choisir(voulue: Option<&str>, opti: Option<&Path>) {
    let gardee = opti.and_then(|d| std::fs::read_to_string(d.join("Application\\Donnees\\langue.txt")).ok()).unwrap_or_default();
    let l = voulue.map(str::to_string).unwrap_or(gardee).trim().trim_start_matches('\u{feff}').to_lowercase();
    let anglais = match l.as_str() {
        "fr" => false,
        "en" => true,
        // Le français de n'importe quel pays.
        _ => (unsafe { GetUserDefaultUILanguage() } & 0x3ff) != 0x0c,
    };
    ANGLAIS.store(anglais, Ordering::Relaxed);
}
pub fn anglais() -> bool {
    ANGLAIS.load(Ordering::Relaxed)
}
/// Ce texte dans la langue choisie.
pub fn t(fr: &str) -> &str {
    if !anglais() {
        return fr;
    }
    let en = table().get(fr).copied();
    #[cfg(feature = "scenario")]
    if en.is_none() && fr.chars().any(char::is_alphabetic) {
        MANQUES.lock().unwrap_or_else(|e| e.into_inner()).insert(fr.to_string());
    }
    en.unwrap_or(fr)
}
/// Le même, avec des morceaux à placer : `%1`, `%2`…
pub fn tf(fr: &str, morceaux: &[&str]) -> String {
    let mut s = t(fr).to_string();
    for (n, m) in morceaux.iter().enumerate() {
        s = s.replace(&format!("%{}", n + 1), m);
    }
    s
}
/// Un nombre à virgule, comme on l'écrit dans cette langue.
pub fn virgule(n: String) -> String {
    if anglais() { n } else { n.replace('.', ",") }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn table_en_ordre() {
        let mut vus = std::collections::HashSet::new();
        for l in TABLE.lines() {
            let Some((fr, en)) = l.split_once('\t') else { panic!("pas de tabulation : {l}") };
            assert!(vus.insert(fr), "deux fois : {fr}");
            assert!(!en.is_empty() && !en.contains('\t'), "{l}");
            assert!(!en.contains(['«', '»']) && !en.contains(" :") && !en.contains(" ?"), "typographie anglaise : {en}");
            for m in ["%1", "%2", "%3"] {
                assert_eq!(fr.contains(m), en.contains(m), "{l}");
            }
        }
    }
    /// Les textes entre guillemets depuis `debut` jusqu'à la fin de sa parenthèse, ou de l'instruction.
    fn textes_de(code: &str, debut: &str) -> Vec<String> {
        let mut v = vec![];
        for (n, _) in code.match_indices(debut) {
            let (mut fond, mut texte) = (debut.contains('(') && !debut.contains(')'), None::<String>);
            let mut niveau = fond as i32;
            fond = niveau > 0;
            for c in code[n + debut.len()..].chars() {
                match (&mut texte, c) {
                    (Some(t), '"') => {
                        if t.chars().any(char::is_alphabetic) {
                            v.push(std::mem::take(t));
                        }
                        texte = None;
                    }
                    (Some(t), c) => t.push(c),
                    (None, '"') => texte = Some(String::new()),
                    (None, '(' | '{' | '[') => niveau += 1,
                    (None, ')' | '}' | ']') => niveau -= 1,
                    (None, ';') if !fond && niveau == 0 => break,
                    _ => {}
                }
                if fond && niveau == 0 {
                    break;
                }
            }
        }
        v
    }
    #[test]
    fn textes_trouves() {
        assert_eq!(textes_de(r#"a(seul(if x { "un" } else { f("deux") }), "pas moi")"#, "seul(if "), ["un", "deux"]);
        assert_eq!(textes_de(r#"let b: &[(&str, A)] = if x { &[("un", A)] } else { &[("deux", B)] }; "pas moi""#, "b: &[(&str, A)] = if "), ["un", "deux"]);
    }
    /// Chaque texte du code passé à `t` a sa traduction.
    #[test]
    fn rien_d_oublie() {
        let mut manque = vec![];
        for f in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).unwrap().flatten() {
            if f.file_name() == "langue.rs" || f.path().extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let code = std::fs::read_to_string(f.path()).unwrap();
            for debut in ["t(\"", "tf(\"", "_t(\"", "Titre(\"", "Bascule(\"", "Choix(\"", "Reglette(\"", "Note(\"", "nom(\"", "seul(\"", "Cote::Gauche, \"", "Cote::Milieu, \"", "Cote::Droite, \""] {
                for (n, _) in code.match_indices(debut) {
                    // « t » et « nom » finissent d'autres noms, et `fenetres::nom` lit celui d'un programme.
                    if (debut.starts_with('t') || debut.starts_with("nom")) && code[..n].ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == '.') {
                        continue;
                    }
                    let mot = code[n + debut.len()..].split('"').next().unwrap();
                    if !mot.is_empty() && mot.chars().any(char::is_alphabetic) && !table().contains_key(mot) {
                        manque.push(format!("{} : {mot}", f.file_name().to_string_lossy()));
                    }
                }
            }
        }
        // Un texte choisi en route, ou rangé dans une liste de boutons : tous ceux de la parenthèse, jusqu'à celle qui la ferme.
        for (nom, code) in [("panneau.rs", include_str!("panneau.rs")), ("apercu.rs", include_str!("apercu.rs")), ("barre.rs", include_str!("barre.rs")), ("recherche.rs", include_str!("recherche.rs"))] {
            for debut in ["t(if ", "t(match ", "seul(if ", "Note(if ", "Titre(if ", "titre(if ", "boutons: &[(&str, Action)] = if "] {
                manque.extend(textes_de(code, debut).into_iter().filter(|m| !table().contains_key(m.as_str())).map(|m| format!("{nom} : {m}")));
            }
        }
        // Les listes : traduites au moment d'être montrées.
        let options = include_str!("panneau.rs").split("vec![(").skip(1).flat_map(|v| v.split(")]").next().unwrap().split('"').skip(1).step_by(2)).map(str::to_string);
        // `t(if x { "a" } else { "b" })`
        let deux = [include_str!("panneau.rs"), include_str!("barre.rs")].into_iter().flat_map(|c| c.split("t(if ").skip(1).flat_map(|v| v.split("})").next().unwrap().split('"').skip(1).step_by(2))).map(str::to_string);
        let listes = crate::panneau::ONGLETS.iter().chain(&crate::donnees::JOURS).chain(&crate::donnees::MOIS).copied();
        let listes = listes.chain(crate::index::REGLAGES.iter().chain(crate::index::OUTILS).map(|r| r.0)).chain(crate::reglages::Genre::TOUS.iter().map(|g| g.nom())).map(str::to_string);
        let dispo = crate::dispositions::PRETES.iter().map(|p| p.0).chain(crate::dispositions::AMBIANCES.iter().map(|a| a.0)).chain([crate::dispositions::ILLISIBLE, crate::dispositions::PLEIN, crate::dispositions::REFUSE]).map(str::to_string);
        manque.extend(listes.chain(dispo).chain(options).chain(deux).filter(|m| !m.starts_with("ms-settings:") && !table().contains_key(m.as_str())));
        manque.sort();
        manque.dedup();
        assert!(manque.is_empty(), "sans traduction :\n{}", manque.join("\n"));
    }
}
