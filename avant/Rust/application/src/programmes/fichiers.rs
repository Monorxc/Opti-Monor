//! Les fichiers de réglages des programmes. On ne change que la valeur voulue, à sa place, puis on relit : le reste du fichier n'est jamais réécrit.
use super::{Format, Reglage};
use crate::donnees::{effet, Value};
use crate::langue::t;
use crate::pc::{a_blanc, Rendu};
use std::collections::HashMap;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Storage::FileSystem::{ReplaceFileW, REPLACEFILE_WRITE_THROUGH};

pub fn inattendu() -> String {
    t("son fichier de réglages n'a pas la forme attendue")
}

// ------------------------------------------------------- Lire et écrire ------

/// Ce qui aurait été écrit pendant un essai.
static ECRITS: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);
fn retenu(f: &Path) -> Option<String> {
    ECRITS.lock().unwrap_or_else(|e| e.into_inner()).as_ref()?.get(f).cloned()
}
pub fn existe(f: &Path) -> bool {
    f.exists() || retenu(f).is_some()
}
/// Son texte, et s'il commence par la marque de l'UTF-8. Ce qui n'est pas de l'UTF-8 est refusé.
pub fn lire(f: &Path) -> Rendu<(String, bool)> {
    let o = match retenu(f) {
        Some(s) => return Ok((s, false)),
        None => std::fs::read(f).map_err(|e| e.to_string())?,
    };
    let marque = o.starts_with(&[0xef, 0xbb, 0xbf]);
    let s = String::from_utf8(o).map_err(|_| inattendu())?;
    Ok(if marque { (s[3..].into(), true) } else { (s, false) })
}
/// Écrit à côté puis remplace. Un programme qui vient de se fermer peut garder son fichier un instant.
pub fn ecrire(f: &Path, texte: &str, marque: bool) -> Rendu<()> {
    if a_blanc() {
        ECRITS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(f.into(), texte.into());
    }
    effet(&format!("fichier de réglages {}", f.file_name().unwrap_or_default().display()), || {
        let mut nom = f.as_os_str().to_os_string();
        nom.push(".optimonor");
        let provisoire = PathBuf::from(nom);
        let contenu = [if marque { "\u{feff}" } else { "" }, texte].concat();
        for n in 0..6 {
            if n > 0 {
                std::thread::sleep(Duration::from_millis(400));
            }
            let ecrit = std::fs::write(&provisoire, &contenu).is_ok();
            if ecrit && unsafe { ReplaceFileW(&HSTRING::from(f), &HSTRING::from(provisoire.as_path()), None, REPLACEFILE_WRITE_THROUGH, None, None) }.is_ok() {
                return Ok(());
            }
            let _ = std::fs::remove_file(&provisoire);
        }
        Err(t("son fichier de réglages est bloqué"))
    })
}
/// Un fichier de réglages tout neuf, pour un programme qui marche sans.
pub fn creer(f: &Path) -> Rendu<()> {
    if a_blanc() {
        return ecrire(f, VIDE, false);
    }
    std::fs::write(f, VIDE).map_err(|e| e.to_string())
}
pub const VIDE: &str = "{\r\n}\r\n";

// ----------------------------------------------------------------- JSON ------

/// La fin du texte entre guillemets qui commence en `i`.
fn fin_texte(o: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    loop {
        match o.get(j)? {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
}
fn fin_blancs(o: &[u8], mut i: usize) -> usize {
    while o.get(i).is_some_and(u8::is_ascii_whitespace) {
        i += 1;
    }
    i
}
/// Les commentaires deviennent des espaces : les places restent celles du fichier.
fn sans_commentaires(s: &str) -> String {
    let mut o = s.as_bytes().to_vec();
    let mut i = 0;
    while i < o.len() {
        let fin = match (o[i], o.get(i + 1)) {
            (b'"', _) => {
                i = fin_texte(&o, i).unwrap_or(i + 1);
                continue;
            }
            (b'/', Some(b'/')) => o[i..].iter().position(|c| matches!(c, b'\r' | b'\n')).map_or(o.len(), |n| i + n),
            (b'/', Some(b'*')) => match o[i + 2..].windows(2).position(|c| c == b"*/") {
                Some(n) => i + n + 4,
                None => i,
            },
            _ => i,
        };
        o[i..fin].fill(b' ');
        i = fin.max(i + 1);
    }
    String::from_utf8(o).unwrap_or_else(|_| s.into())
}
/// Les virgules en trop avant « } » ou « ] » sont permises par ces programmes.
fn arbre(s: &str) -> Rendu<Value> {
    let mut o = s.as_bytes().to_vec();
    let mut i = 0;
    while i < o.len() {
        match o[i] {
            b'"' => i = fin_texte(&o, i).unwrap_or(o.len()),
            b',' => {
                if matches!(o.get(fin_blancs(&o, i + 1)), Some(b'}' | b']')) {
                    o[i] = b' ';
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    if o.iter().all(u8::is_ascii_whitespace) {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&o).map_err(|_| inattendu())
}
/// La valeur comme elle est écrite dans le fichier.
fn valeur_arbre(a: &Value, noms: &[&str]) -> Option<String> {
    noms.iter().try_fold(a, |v, n| v.as_object()?.get(*n)).filter(|v| !v.is_null()).map(|v| match v {
        Value::String(s) => format!("\"{s}\""),
        v => v.to_string(),
    })
}
fn retirer(a: &mut Value, noms: &[&str]) {
    let Some((dernier, parents)) = noms.split_last() else { return };
    let mut p = &mut *a;
    for n in parents {
        let Some(x) = p.get_mut(*n) else { return };
        p = x;
    }
    let vide = p.as_object_mut().is_some_and(|o| {
        o.shift_remove(*dernier);
        o.is_empty()
    });
    if let (true, false, Some(o)) = (vide, parents.is_empty(), a.as_object_mut()) {
        o.shift_remove(noms[0]);
    }
}
/// Là où ce nom est suivi de deux points, à partir de `depuis` : la place de ce qui vient après.
fn apres_nom<'a>(net: &'a str, nom: &str, depuis: usize) -> impl Iterator<Item = usize> + 'a {
    let cle = format!("\"{nom}\"");
    let mut ici = depuis;
    std::iter::from_fn(move || loop {
        ici += net.get(ici..)?.find(&cle)? + cle.len();
        let deux = fin_blancs(net.as_bytes(), ici);
        if net.as_bytes().get(deux) == Some(&b':') {
            return Some(fin_blancs(net.as_bytes(), deux + 1));
        }
    })
}
/// Un changement possible : la place à remplacer, et par quoi.
type Remplacement = (Range<usize>, String);
fn remplacements(net: &str, noms: &[&str], voulu: &str) -> Vec<Remplacement> {
    let o = net.as_bytes();
    let dernier = noms[noms.len() - 1];
    let departs: Vec<usize> = match noms.len() {
        1 => vec![0],
        n => apres_nom(net, noms[n - 2], 0).filter(|i| o.get(*i) == Some(&b'{')).map(|i| i + 1).collect(),
    };
    let mut v = vec![];
    // La valeur est déjà là : on la remplace.
    for d in &departs {
        for i in apres_nom(net, dernier, *d).take(5) {
            let fin = if o.get(i) == Some(&b'"') { fin_texte(o, i) } else { Some(i + net[i..].find(|c: char| !(c.is_alphanumeric() || "_.+-".contains(c))).unwrap_or(net.len() - i)) };
            if let Some(fin) = fin.filter(|f| *f > i) {
                v.push((i..fin, voulu.to_string()));
            }
        }
    }
    // Sinon on l'ajoute en premier, avec la même mise en page que la suite.
    let mut ajouts: Vec<(usize, &str, bool)> = if noms.len() > 1 { departs.iter().map(|d| (*d, dernier, false)).collect() } else { vec![] };
    if let (true, Some(racine)) = (noms.len() <= 2, net.find('{')) {
        ajouts.push((racine + 1, noms[0], noms.len() > 1));
    }
    for (place, nom, complet) in ajouts {
        let suite = fin_blancs(o, place);
        let blancs = &net[place..suite];
        let marge = match blancs.find('\n') {
            Some(n) => [if blancs[..n].ends_with('\r') { "\r\n" } else { "\n" }, &blancs[blancs.rfind('\n').unwrap_or(n) + 1..]].concat(),
            None => blancs.into(),
        };
        let e = if marge.is_empty() { "" } else { " " };
        let valeur = if complet { format!("{{{e}\"{dernier}\":{e}{voulu}{e}}}") } else { voulu.into() };
        let virgule = if o.get(suite) == Some(&b'}') { "" } else { "," };
        v.push((place..place, format!("{marge}\"{nom}\":{e}{valeur}{virgule}")));
    }
    v
}
fn mettre_json(texte: &str, r: &Reglage, voulu: &str) -> Rendu<String> {
    let net = if r.commentaires { sans_commentaires(texte) } else { texte.into() };
    let noms: Vec<&str> = r.cle().split('/').collect();
    let mut avant = arbre(&net)?;
    retirer(&mut avant, &noms);
    // Gardé seulement si la valeur est la bonne et que rien d'autre n'a bougé dans le fichier.
    let bon = |(place, neuf): &Remplacement| {
        let Ok(mut a) = arbre(&remplacer(&net, place.clone(), neuf)) else { return false };
        let juste = valeur_arbre(&a, &noms).as_deref() == Some(voulu);
        retirer(&mut a, &noms);
        juste && a == avant
    };
    let (place, neuf) = remplacements(&net, &noms, voulu).into_iter().find(bon).ok_or_else(inattendu)?;
    Ok(remplacer(texte, place, &neuf))
}
fn remplacer(s: &str, place: Range<usize>, neuf: &str) -> String {
    [&s[..place.start], neuf, &s[place.end..]].concat()
}

// ---------------- Les autres : une ligne de texte, YAML, fichiers de Steam ------

/// Chaque ligne avec sa place, sans sa fin (« \n » ou « \r\n »).
fn lignes(s: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut ici = 0;
    s.split_inclusive('\n').map(move |l| {
        let debut = ici;
        ici += l.len();
        let l = l.strip_suffix('\n').unwrap_or(l);
        (debut, l.strip_suffix('\r').unwrap_or(l))
    })
}
fn blancs_de_fin(s: &str) -> &str {
    s.trim_end_matches([' ', '\t'])
}
fn sans_blancs(s: &str) -> &str {
    s.trim_start_matches([' ', '\t'])
}
/// La fin de la ligne qui commence en `i`, son retour compris ; rien si le fichier s'arrête avant.
fn ligne_suivante(s: &str, i: usize) -> Option<usize> {
    s[i..].find('\n').map(|n| i + n + 1)
}
/// Le début de ce qui est dans le bloc de Steam de ce nom.
fn bloc_vdf(s: &str, nom: &str) -> Option<usize> {
    let titre = format!("\t\"{nom}\"");
    lignes(s).filter(|(_, l)| blancs_de_fin(l) == titre).find_map(|(i, _)| {
        let ouvre = ligne_suivante(s, i)?;
        let dedans = ligne_suivante(s, ouvre)?;
        (s[ouvre..dedans].trim_end_matches(['\r', '\n']) == "\t{").then_some(dedans)
    })
}
/// Là où se trouve la valeur, si elle est dans le fichier.
fn trouver(s: &str, r: &Reglage) -> Option<Range<usize>> {
    let (bloc, nom) = r.cle().split_once('/').unwrap_or_default();
    match r.format {
        Format::Ligne => lignes(s).find_map(|(i, l)| {
            let valeur = blancs_de_fin(l).strip_prefix(&r.avant)?.strip_suffix(&r.apres)?;
            let debut = i + r.avant.len();
            Some(debut..debut + valeur.len())
        }),
        Format::Yaml => {
            let titre = format!("{bloc}:");
            let cle = format!("{nom}:");
            lignes(s).filter(|(_, l)| blancs_de_fin(l) == titre).find_map(|(i, _)| {
                let dedans = ligne_suivante(s, i)?;
                lignes(&s[dedans..]).take_while(|(_, l)| l.starts_with([' ', '\t'])).find_map(|(j, l)| {
                    let valeur = sans_blancs(sans_blancs(l).strip_prefix(&cle)?);
                    let debut = dedans + j + l.len() - valeur.len();
                    let n = valeur.find(|c: char| c == '#' || c.is_whitespace()).unwrap_or(valeur.len());
                    (n > 0).then_some(debut..debut + n)
                })
            })
        }
        Format::Vdf => {
            let dedans = bloc_vdf(s, bloc)?;
            let cle = format!("\t\t\"{nom}\"");
            lignes(&s[dedans..]).take_while(|(_, l)| l.starts_with("\t\t")).find_map(|(j, l)| {
                let suite = l.strip_prefix(&cle)?;
                let valeur = sans_blancs(suite).strip_prefix('"').filter(|_| suite.starts_with([' ', '\t']))?;
                let debut = dedans + j + l.len() - valeur.len();
                Some(debut..debut + valeur.find('"')?)
            })
        }
        _ => None,
    }
}

/// La valeur écrite dans ce texte ; rien si elle n'y est pas.
pub fn valeur(texte: &str, r: &Reglage) -> Rendu<Option<String>> {
    if r.format == Format::Json {
        let a = if r.commentaires { arbre(&sans_commentaires(texte))? } else { arbre(texte)? };
        return Ok(valeur_arbre(&a, &r.cle().split('/').collect::<Vec<_>>()));
    }
    Ok(trouver(texte, r).map(|p| texte[p].to_string()))
}
/// Le même texte avec cette valeur.
pub fn mettre(texte: &str, r: &Reglage, voulu: &str) -> Rendu<String> {
    if r.format == Format::Json {
        return mettre_json(texte, r, voulu);
    }
    if let Some(p) = trouver(texte, r) {
        return Ok(remplacer(texte, p, voulu));
    }
    let saut = if texte.contains("\r\n") { "\r\n" } else { "\n" };
    match r.format {
        Format::Ligne => {
            let ligne = format!("{}{voulu}{}{saut}", r.avant, r.apres);
            let titre = format!("[{}]", r.section);
            if !r.section.is_empty() {
                if let Some(i) = lignes(texte).find(|(_, l)| blancs_de_fin(l) == titre).and_then(|(i, _)| ligne_suivante(texte, i)) {
                    return Ok(remplacer(texte, i..i, &ligne));
                }
            }
            let fin = if texte.is_empty() || texte.ends_with('\n') { "" } else { saut };
            let titre = if r.section.is_empty() { String::new() } else { titre + saut };
            Ok(format!("{texte}{fin}{titre}{ligne}"))
        }
        Format::Vdf => {
            let (bloc, nom) = r.cle().split_once('/').unwrap_or_default();
            let ligne = format!("\t\t\"{nom}\"\t\t\"{voulu}\"{saut}");
            if let Some(i) = bloc_vdf(texte, bloc) {
                return Ok(remplacer(texte, i..i, &ligne));
            }
            // Un compte où ce groupe n'existe pas encore.
            let i = texte.trim_end().strip_suffix('}').map(str::len).filter(|i| *i == 0 || texte[..*i].ends_with('\n')).ok_or_else(inattendu)?;
            Ok(remplacer(texte, i..i, &format!("\t\"{bloc}\"{saut}\t{{{saut}{ligne}\t}}{saut}")))
        }
        _ => Err(inattendu()),
    }
}
