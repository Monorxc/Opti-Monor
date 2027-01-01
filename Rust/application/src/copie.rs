//! Garder une copie de ses profils et de ses choix dans un fichier, et la retrouver sur un autre PC ou après avoir réinstallé Windows. Même fichier que Copie.ps1.
//! Il est choisi par la personne et ne part nulle part. En le relisant, chaque valeur est contrôlée : il peut venir de quelqu'un d'autre.
use crate::affichage::Ecran;
use crate::donnees::*;
use crate::energie;
use crate::etat::{ChoixTheme, Etat, Prefs};
use crate::jeux::{self, Jeux};
use crate::langue::t;
use crate::moteur::{Demande, Lu, Reglage, Reglages, Voulu};
use crate::pc::Rendu;
use crate::{dates, profil};
use serde_json::{json, Map};
use std::path::{Path, PathBuf};

/// Ce qu'il y avait ici avant d'avoir repris une copie.
const AVANT: &str = "avant-copie.json";
const MAXI: u64 = 5 << 20;

fn documents() -> PathBuf {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let Ok(p) = SHGetKnownFolderPath(&FOLDERID_Documents, KF_FLAG_DEFAULT, None) else { return PathBuf::new() };
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        s.into()
    }
}
/// Ce que Windows écrit à côté du nom, quand il demande un fichier.
pub fn genre() -> String {
    t("Copie d'Opti Monor (*.json)|*.json").split('|').next().unwrap_or_default().into()
}
/// La fenêtre de Windows où garder la copie. À lancer à part ; rien si la personne annule.
pub fn choisir(fenetre: isize) -> Option<String> {
    let nom = t("Mes réglages Opti Monor %1.json").replace("%1", &dates::format(dates::ici(), "yyyy-MM-dd"));
    enregistrer_sous(fenetre, &t("Où garder ta copie ?"), &genre(), "json", &nom)
}
/// La fenêtre de Windows où enregistrer un fichier, ouverte sur Documents. À lancer à part ; rien si la personne annule.
pub fn enregistrer_sous(fenetre: isize, titre: &str, genre: &str, fin: &str, nom: &str) -> Option<String> {
    use windows::core::*;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::*;
    if crate::pc::a_blanc() {
        return std::env::var("OPTI_ESSAI_FICHIER").ok().filter(|s| !s.is_empty());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IFileSaveDialog = CoCreateInstance(&FileSaveDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let (genre, motif) = (HSTRING::from(genre), HSTRING::from(format!("*.{fin}")));
        f.SetTitle(&HSTRING::from(titre)).ok()?;
        f.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(genre.as_ptr()), pszSpec: PCWSTR(motif.as_ptr()) }]).ok()?;
        f.SetDefaultExtension(&HSTRING::from(fin)).ok()?;
        f.SetFileName(&HSTRING::from(nom)).ok()?;
        if let Ok(ou) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(documents().as_path()), None) {
            let _ = f.SetDefaultFolder(&ou);
        }
        f.SetOptions(f.GetOptions().ok()? | FOS_FORCEFILESYSTEM).ok()?;
        f.Show(Some(HWND(fenetre as _))).ok()?;
        let p = f.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

// ---------------------------------------------------------------- Garder ------

pub fn composer(d: &Dossier, version: &str, p: &Profils, prefs: &Prefs, r: &Reglages) -> Value {
    let j = Jeux::lire(d);
    // L'apparence de la 1.11.3, et par-dessus ce qui a été choisi dans cette version-ci.
    let mut apparence = d.lire("apparence.json");
    if !apparence.is_object() {
        apparence = json!({});
    }
    for (k, v) in [("Theme", json!(format!("{:?}", prefs.theme))), ("Ouverture", json!(prefs.ouverture)), ("Fond", json!(format!("{:?}", prefs.ambiance))), ("Verre", json!(prefs.verre))] {
        apparence[k] = v;
    }
    let o = d.options();
    json!({
        "Format": "CopieOptiMonor", "Version": 1, "Date": dates::iso(dates::ici()), "Application": version,
        "Langue": if crate::langue::anglais() { "en" } else { "fr" }, // celle des noms des profils de base
        "Profils": { "Liste": liste(&p.0["Liste"]), "Choix": p.0["Choix"], "Modeles": liste(&p.0["Modeles"]) },
        "Jeux": { "Choix": j.choix, "Ajoutes": j.ajoutes },
        "Apparence": apparence,
        "Options": { "RechercheAuto": o["RechercheAuto"] != false, "MajIgnorees": liste(&o["MajIgnorees"]) },
        // Seulement ceux qui ont été changés ici.
        "Reglages": r.catalogue.tous().filter(|x| r.origine.contains(&x.id) && r.lu(&x.id).net()).map(|x| json!({ "Id": x.id, "Etat": r.lu(&x.id).cle() })).collect::<Vec<_>>(),
    })
}
/// Rend vrai si le fichier est dans le dossier d'Opti Monor : il partirait avec lui.
pub fn garder(d: &Dossier, f: &Path, v: &Value) -> Rendu<bool> {
    let texte = serde_json::to_string_pretty(v).map_err(|e| e.to_string())?;
    effet(&format!("copie gardée : {}", f.display()), || {
        // À côté d'abord : clé pleine ou débranchée, la copie d'avant reste entière.
        let neuf = crate::remplacer::a_cote_de(f);
        let ecrire = || {
            let mut x = std::fs::File::create(&neuf)?;
            std::io::Write::write_all(&mut x, format!("\u{feff}{texte}").as_bytes())?;
            x.sync_all()?;
            drop(x);
            std::fs::rename(&neuf, f)
        };
        ecrire().inspect_err(|_| _ = std::fs::remove_file(&neuf))
    })?;
    let bas = |p: &Path| p.display().to_string().to_lowercase();
    Ok(bas(f).starts_with(&format!("{}\\", bas(&d.0))))
}

// ---------------------------------------------------------------- Relire ------

#[derive(Clone, Debug, Default)]
pub struct Copie {
    pub date: Option<i64>,
    pub application: String,
    pub profils: Vec<Value>,
    choix: Map<String, Value>,
    modeles: Vec<String>,
    pub jeux: Map<String, Value>,
    ajoutes: Vec<(String, String)>,
    apparence: Value,
    options: Value,
    pub reglages: Vec<Demande>,
    /// Ce qui protège le PC ou l'ouvre à d'autres : jamais repris sans le dire.
    pub protections: Vec<Demande>,
    /// Les mêmes, dans les profils : le profil, le réglage, son état.
    pub proteges: Vec<(String, String, String)>,
}
fn risque(r: &Reglage, voulu: &str) -> bool {
    vrai(&r.v["HorsPartage"]) || r.defender() || !r.alerte(voulu).is_empty()
}
fn propre(c: char) -> bool {
    !c.is_control() && !matches!(c, '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}')
}
fn chiffres(s: &str, n: std::ops::RangeInclusive<usize>) -> bool {
    n.contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit())
}
/// Le même écran n'a pas le même numéro sur un autre PC, ni sur une autre prise : il se reconnaît à son modèle, s'il n'y en a qu'un comme lui.
fn ecran_ici(id: &str, pris: &[String], ecrans: &[Ecran]) -> String {
    fn modele(id: &str) -> Option<String> {
        Some(id.strip_prefix("\\\\?\\DISPLAY#")?.split_once('#')?.0.to_lowercase()).filter(|m| !m.is_empty())
    }
    if ecrans.iter().any(|e| e.id == id) {
        return id.into();
    }
    let pareils: Vec<&Ecran> = ecrans.iter().filter(|e| modele(id).is_some() && modele(&e.id) == modele(id) && !pris.contains(&e.id)).collect();
    if let [seul] = pareils.as_slice() { seul.id.clone() } else { id.into() }
}
/// Un profil lu dans une copie, ramené à ce qu'un profil a le droit de contenir. Rien s'il est inutilisable.
fn lire_profil(lu: &Value, ecrans: &[Ecran], lanceurs: &[String], r: &Reglages, proteges: &mut Vec<(String, String, String)>) -> Option<Value> {
    let id = mot(&lu["Id"]).to_lowercase();
    if !matches!(lu["Mode"].as_str(), Some("Jeu" | "Bureau")) || id.len() != 8 || !id.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let mut p = lu.clone();
    profil::completer(&mut p);
    let nom: String = mot(&lu["Nom"]).chars().filter(|c| propre(*c)).collect();
    let nom = nom.trim().chars().take(crate::partage::NOM_MAXI).collect::<String>().trim().to_string();
    if nom.is_empty() {
        return None;
    }
    (p["Id"], p["Nom"]) = (json!(id), json!(nom));
    let entre = |v: &Value, a: i64, b: i64| v.as_i64().is_some_and(|n| (a..=b).contains(&n));
    let hz = &p["Souris"]["Frequence"];
    if !hz.is_null() && !matches!(hz.as_i64(), Some(0 | 125 | 250 | 500 | 1000 | 2000 | 4000 | 8000)) {
        p["Souris"]["Frequence"] = json!(0);
    }
    if !entre(&p["Souris"]["Dpi"], 50, 65000) {
        p["Souris"]["Dpi"] = Value::Null;
    }
    let mut l: Vec<Value> = liste(&p["Ecrans"]["Liste"]).into_iter().filter(|e| vrai(&e["Id"])).cloned().collect();
    let mut pris: Vec<String> = l.iter().map(|e| mot(&e["Id"])).collect();
    for e in &mut l {
        let ici = ecran_ici(&mot(&e["Id"]), &pris, ecrans);
        if let Some(x) = ecrans.iter().find(|x| x.id == ici) {
            e["Titre"] = json!(x.titre);
        }
        if !mot(&e["Resolution"]).split_once('x').is_some_and(|(l, h)| chiffres(l, 3..=5) && chiffres(h, 3..=5)) {
            e["Resolution"] = Value::Null;
        }
        if !e["Frequence"].is_null() && !entre(&e["Frequence"], 0, 1000) {
            e["Frequence"] = json!(0);
        }
        if !e["Hdr"].is_boolean() {
            e["Hdr"] = Value::Null;
        }
        e["Id"] = json!(ici);
        pris.push(ici);
    }
    p["Ecrans"]["Liste"] = json!(l);
    let retenir = |p: &mut Value, k: &str, bon: &dyn Fn(&str, &Value) -> bool| match p[k].as_object_mut() {
        Some(o) => o.retain(|k, v| bon(k, v)),
        None => p[k] = json!({}),
    };
    retenir(&mut p, "Alimentation", &|k, v| match k {
        "Mode" => energie::MODES.iter().any(|m| m.0.eq_ignore_ascii_case(&mot(v))),
        "Ecran" | "Veille" => mot(v).split(',').count() <= 2 && mot(v).split(',').all(|d| chiffres(d, 1..=5)),
        _ => false,
    });
    if dates::lire(&mot(&p["Date"])).is_none() {
        p["Date"] = Value::Null;
    }
    // Ces noms vont dans une ligne de commande : ni guillemet, ni séparateur.
    let sur = |n: &str| (1..=260).contains(&n.chars().count()) && !n.ends_with('\\') && !n.contains(['"', '|']) && n.chars().all(propre);
    for k in ["Applis", "Taches"] {
        retenir(&mut p, k, &|n, v| sur(n) && matches!(v.as_str(), Some("Fermer" | "Garder" | "Rouvrir" | "Laisser")));
    }
    retenir(&mut p, "Services", &|n, _| sur(n));
    p["Services"].as_object_mut().into_iter().flatten().for_each(|(_, v)| *v = json!(mot(v)));
    let mut etats = Map::new();
    for (k, v) in p["Reglages"]["Etats"].as_object().into_iter().flatten() {
        let Some(x) = r.catalogue.tous().find(|x| x.id == *k).filter(|x| x.profil() && matches!(v.as_str(), Some("Active" | "Desactive"))) else { continue };
        if x.partage() {
            etats.insert(k.clone(), v.clone());
        } else {
            proteges.push((id.clone(), k.clone(), mot(v)));
        }
    }
    p["Reglages"]["Etats"] = json!(etats);
    if !lanceurs.contains(&mot(&p["Lanceur"])) {
        p["Lanceur"] = json!("");
    }
    Some(p)
}
/// Le profil de base porte le nom de son mode : une copie faite en anglais retrouve ici son nom français, et l'inverse.
fn noms_de_base(v: &mut [Value], langue: &str) {
    if (langue == "en") == crate::langue::anglais() {
        return;
    }
    for m in [Mode::Bureau, Mode::Jeu] {
        let ici = m.nom();
        let autre = if m == Mode::Bureau { ["Bureautique", "Desktop"] } else { ["Jeu", "Gaming"] }.into_iter().find(|n| *n != ici).unwrap_or_default();
        let nommes = |v: &[Value], n: &str| v.iter().filter(|p| p["Mode"] == m.cle() && mot(&p["Nom"]).eq_ignore_ascii_case(n)).count();
        if nommes(v, autre) == 1 && nommes(v, &ici) == 0 {
            v.iter_mut().filter(|p| p["Mode"] == m.cle() && mot(&p["Nom"]).eq_ignore_ascii_case(autre)).for_each(|p| p["Nom"] = json!(ici));
        }
    }
}
/// Un choix qui tient dans une clé simple : lettres, chiffres, et ce que contient le nom d'une mise à jour.
fn cle_maj(s: &str) -> bool {
    (1..=60).contains(&s.chars().count()) && s.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '.' | '+' | ' ' | '-'))
}
pub fn lire(f: &Path, ecrans: &[Ecran], config: &Value, r: &Reglages) -> Rendu<Copie> {
    let petit = std::fs::metadata(f).is_ok_and(|m| m.len() <= MAXI);
    let lu = petit.then(|| lire_json(f)).flatten().unwrap_or_default();
    let version = lu["Version"].as_f64().filter(|n| (1.0..=99.0).contains(n) && lu["Format"] == "CopieOptiMonor").ok_or_else(|| t("Ce fichier n'est pas une copie faite par Opti Monor, ou il est abîmé."))?;
    if version > 1.0 {
        return Err(t("Cette copie vient d'une version plus récente d'Opti Monor. Mets l'application à jour, puis recommence."));
    }
    let lanceurs: Vec<String> = liste(&config["Lanceurs"]).into_iter().map(|l| mot(&l["Id"])).collect();
    let mut c = Copie {
        date: dates::lire(&mot(&lu["Date"])).filter(|d| *d > 1_577_836_800), // 2020 : une date absente ou absurde n'est pas montrée
        application: mot(&lu["Application"]).chars().filter(|c| c.is_ascii_digit() || *c == '.').take(20).collect(),
        apparence: lu["Apparence"].clone(),
        ..Default::default()
    };
    for p in liste(&lu["Profils"]["Liste"]).into_iter().take(100) {
        let mut a_part = vec![];
        if let Some(p) = lire_profil(p, ecrans, &lanceurs, r, &mut a_part).filter(|p| !c.profils.iter().any(|x| x["Id"] == p["Id"])) {
            c.profils.push(p);
            c.proteges.append(&mut a_part);
        }
    }
    noms_de_base(&mut c.profils, &mot(&lu["Langue"]));
    for m in [Mode::Bureau, Mode::Jeu] {
        let id = lu["Profils"]["Choix"][m.cle()].clone();
        if c.profils.iter().any(|p| p["Id"] == id && p["Mode"] == m.cle()) {
            c.choix.insert(m.cle().into(), id);
        }
    }
    c.modeles = liste(&lu["Profils"]["Modeles"]).into_iter().map(mot).filter(|m| lanceurs.contains(m)).collect();
    c.ajoutes = liste(&lu["Jeux"]["Ajoutes"]).into_iter().map(|a| (mot(&a["Nom"]).chars().filter(|c| propre(*c)).take(100).collect(), mot(&a["Chemin"]))).filter(|(_, exe): &(String, String)| {
        let o = exe.as_bytes();
        o.len() > 7 && o[0].is_ascii_alphabetic() && exe.get(1..3) == Some(":\\") && exe.to_lowercase().ends_with(".exe") && exe.chars().all(propre) && Path::new(exe).is_file()
    }).collect();
    let connu = |v: &Value| matches!(v.as_str(), Some("" | "aucun")) || c.profils.iter().any(|p| p["Id"] == *v);
    c.jeux = lu["Jeux"]["Choix"].as_object().into_iter().flatten().filter(|(_, v)| connu(v)).map(|(k, v)| (k.clone(), v.clone())).collect();
    c.options = json!({ "RechercheAuto": lu["Options"]["RechercheAuto"] != false, "MajIgnorees": liste(&lu["Options"]["MajIgnorees"]).into_iter().map(mot).filter(|s| cle_maj(s)).collect::<Vec<_>>() });
    // Déjà dans cet état ici, ou absents de ce PC : rien à faire.
    for x in liste(&lu["Reglages"]) {
        let (id, etat) = (mot(&x["Id"]), mot(&x["Etat"]));
        let Some(ici) = r.catalogue.tous().find(|x| x.id == id) else { continue };
        let Some(voulu) = Voulu::de(&etat).filter(|v| *v != Voulu::Origine) else { continue };
        let lu = r.lu(&id);
        if matches!(lu, Lu::Absent | Lu::Verrouille) || lu.cle() == etat || c.reglages.iter().chain(&c.protections).any(|d| d.0 == id) {
            continue;
        }
        if risque(ici, &etat) { &mut c.protections } else { &mut c.reglages }.push((id, voulu));
    }
    Ok(c)
}

// ------------------------------------------------------------- Retrouver ------

/// Ceux d'ici qu'un profil de la copie remplace, avec l'identifiant de celui qui prend leur place.
pub fn remplaces(c: &Copie, p: &Profils) -> Vec<(String, String, String)> {
    let meme_nom = |a: &Value, b: &Value| a["Mode"] == b["Mode"] && mot(&a["Nom"]).to_lowercase() == mot(&b["Nom"]).to_lowercase();
    liste(&p.0["Liste"]).into_iter().filter_map(|ici| {
        let neuf = c.profils.iter().find(|x| x["Id"] == ici["Id"]).or_else(|| c.profils.iter().find(|x| meme_nom(x, ici)))?;
        Some((mot(&ici["Id"]), mot(&ici["Nom"]), mot(&neuf["Id"])))
    }).collect()
}
/// De quoi revenir en arrière.
pub fn garder_avant(d: &Dossier, v: &Value) -> Rendu<()> {
    d.ecrire(AVANT, v).map_err(|e| e.to_string())
}
pub fn reprendre_profils(e: &mut Etat, c: &Copie, protections: bool) -> Rendu<()> {
    let Some(d) = e.dossier.clone() else { return Ok(()) };
    let mut j = Jeux::lire(&d);
    e.changer_profils(|e| {
        poser_profils(&mut e.profils, &mut j, c, protections);
        profil::de_base(&mut e.profils, &Value::Null, &|_| false); // un mode sans profil en retrouve un
    })?;
    j.garder(&d, &e.profils).map_err(|e| e.to_string())
}
fn poser_profils(p: &mut Profils, j: &mut Jeux, c: &Copie, protections: bool) {
    let anciens = remplaces(c, p);
    // Ce qui désignait l'ancien désigne maintenant celui qui le remplace.
    let suivre = |v: &mut Value| {
        if let Some(x) = anciens.iter().find(|x| *v == x.0) {
            *v = json!(x.2);
        }
    };
    j.choix.values_mut().for_each(suivre);
    p.0["Choix"].as_object_mut().into_iter().flat_map(|o| o.values_mut()).for_each(suivre);
    let mut l: Vec<Value> = liste(&p.0["Liste"]).into_iter().filter(|x| !anciens.iter().any(|a| x["Id"] == a.0)).cloned().collect();
    for neuf in &c.profils {
        l.push(neuf.clone());
        for (_, id, etat) in c.proteges.iter().filter(|x| protections && neuf["Id"] == x.0) {
            l.last_mut().map(|p| p["Reglages"]["Etats"][id] = json!(etat));
        }
    }
    p.0["Liste"] = json!(l);
    for (m, id) in &c.choix {
        p.0["Choix"][m] = id.clone();
    }
    let mut modeles: Vec<String> = liste(&p.0["Modeles"]).into_iter().map(mot).collect();
    c.modeles.iter().for_each(|m| if !modeles.contains(m) { modeles.push(m.clone()) });
    p.0["Modeles"] = json!(modeles);
    j.choix.extend(c.jeux.clone());
    for (nom, exe) in &c.ajoutes {
        if !j.trouves.iter().any(|x| jeux::comme(exe, &x.motif)) {
            j.ajoutes.push(json!({ "Nom": nom, "Chemin": exe }));
            j.trouves.push(jeux::du_programme(exe, nom));
        }
    }
}
/// L'apparence de la copie, ramenée à des valeurs possibles. Une copie de la 1.11.3 donne son thème et son dégradé.
pub fn apparence(c: &Copie, ici: &Prefs) -> Prefs {
    let (a, mut p) = (&c.apparence, ici.clone());
    p.theme = match a["Theme"].as_str() {
        Some("Sombre") => ChoixTheme::Sombre,
        Some("Clair") => ChoixTheme::Clair,
        Some("Windows") => ChoixTheme::Windows,
        _ => p.theme,
    };
    let fond = match a["Degrade"].as_str() {
        _ if a["Fond"].is_string() => mot(&a["Fond"]),
        Some("Rouge") => "Braise".into(),
        Some("Aucun") => "Nuit".into(),
        Some("Orange") => "Aube".into(),
        _ => String::new(),
    };
    if let Some(x) = crate::themes::FICHES.iter().map(|x| x.ambiance).find(|x| format!("{x:?}") == fond) {
        p.ambiance = x;
    }
    p.verre = a["Verre"].as_i64().unwrap_or(p.verre).clamp(0, 100);
    p.ouverture = a["Ouverture"].as_bool().unwrap_or(p.ouverture);
    p
}
pub fn reprendre_options(d: &Dossier, c: &Copie) -> Rendu<()> {
    let mut o = d.options();
    if !o.is_object() {
        o = json!({});
    }
    for (k, v) in c.options.as_object().into_iter().flatten() {
        o[k] = v.clone();
    }
    d.ecrire("options.json", &o).map_err(|e| e.to_string())
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::moteur::{Catalogue, Groupe};
    fn ici() -> (Vec<Ecran>, Value, Reglages) {
        let r = |id: &str, plus: Value| {
            let mut v = json!({ "Id": id, "Nom": id });
            v.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone());
            Reglage::nouveau(v, crate::etat::Page::Reglages)
        };
        let reglages = vec![r("Simple", json!({})), r("Alerte", json!({ "AlerteDesactiver": "Attention." })), r("Hors", json!({ "HorsPartage": true })), r("Boot", json!({ "Redemarrage": true })), r("Absent", json!({}))];
        let catalogue = Catalogue(vec![Groupe { nom: "G".into(), page: crate::etat::Page::Reglages, lignes: vec![], reglages }]);
        let etats = [("Simple", Lu::Desactive), ("Alerte", Lu::Active), ("Hors", Lu::Active), ("Boot", Lu::Desactive), ("Absent", Lu::Absent)].into_iter().map(|x| (x.0.to_string(), x.1)).collect();
        let ecran = |id: &str| Ecran { id: id.into(), titre: "Écran 1".into(), ..Default::default() };
        (vec![ecran("\\\\?\\DISPLAY#AUS1234#5&aa&0"), ecran("\\\\?\\DISPLAY#DEL1#1"), ecran("\\\\?\\DISPLAY#DEL1#2")], json!({ "Lanceurs": [{ "Id": "Epic" }] }), Reglages { catalogue: std::sync::Arc::new(catalogue), etats, origine: vec!["Simple".into(), "Absent".into()], ..Default::default() })
    }
    fn dossier(nom: &str) -> Dossier {
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-{nom}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&d.0);
        std::fs::create_dir_all(d.donnee("")).unwrap();
        d
    }
    fn relire(d: &Dossier, v: &Value) -> Rendu<Copie> {
        let f = d.0.join("copie.json");
        std::fs::write(&f, v.to_string()).unwrap();
        let (e, c, r) = ici();
        lire(&f, &e, &c, &r)
    }
    #[test]
    fn aller_et_retour() {
        crate::langue::forcer(None);
        let d = dossier("copie");
        let (e, config, r) = ici();
        d.ecrire("jeux.json", &json!({ "Trouves": [], "Choix": { "steam:1": "aucun", "epic:x": "0000000a" }, "Ajoutes": [] })).unwrap();
        d.ecrire("options.json", &json!({ "RechercheAuto": false, "MajIgnorees": ["Epic"], "Autre": 1 })).unwrap();
        let mut p = Profils(json!({ "Liste": [], "Choix": {}, "Modeles": ["Epic"] }));
        let mut x = profil::nouveau("Mon é", Mode::Jeu, "Epic");
        x["Id"] = json!("0000000a");
        p.ajouter(x);
        p.0["Choix"]["Jeu"] = json!("0000000a");
        let prefs = Prefs { theme: ChoixTheme::Clair, ambiance: Default::default(), verre: 35, ouverture: false };
        let v = composer(&d, "1.11.3", &p, &prefs, &r);
        assert_eq!(v["Reglages"], json!([{ "Id": "Simple", "Etat": "Desactive" }]));
        let f = d.0.join("ma copie.json");
        assert!(garder(&d, &f, &v).unwrap() && !garder(&d, &std::env::temp_dir().join(format!("OptiMonorEssai-{}.json", std::process::id())), &v).unwrap());
        std::fs::remove_file(std::env::temp_dir().join(format!("OptiMonorEssai-{}.json", std::process::id()))).unwrap();
        assert!(std::fs::read(&f).unwrap().starts_with(b"\xef\xbb\xbf{"));
        let c = lire(&f, &e, &config, &r).unwrap();
        assert_eq!((c.profils.len(), c.application.as_str(), c.date.is_some(), c.jeux.len(), c.reglages.len()), (1, "1.11.3", true, 2, 0));
        assert_eq!((c.profils[0]["Nom"].clone(), c.profils[0]["Lanceur"].clone()), (json!("Mon é"), json!("Epic")));
        let depart = Prefs { theme: ChoixTheme::Sombre, ambiance: Default::default(), verre: 20, ouverture: true };
        assert_eq!(apparence(&c, &depart), prefs);
        d.ecrire("options.json", &json!({ "Autre": 2 })).unwrap();
        reprendre_options(&d, &c).unwrap();
        assert_eq!(d.options(), json!({ "Autre": 2, "RechercheAuto": false, "MajIgnorees": ["Epic"] }));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn copie_piegee() {
        crate::langue::forcer(None);
        let d = dossier("piege");
        assert!(relire(&d, &json!("x")).is_err() && relire(&d, &json!({ "Format": "CopieOptiMonor", "Version": true })).is_err());
        assert!(relire(&d, &json!({ "Format": "CopieOptiMonor", "Version": 2 })).unwrap_err().contains("plus récente"));
        let ok = |plus: Value| {
            let mut v = json!({ "Format": "CopieOptiMonor", "Version": 1 });
            v.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone());
            relire(&d, &v).unwrap()
        };
        assert!(ok(json!({})).profils.is_empty());
        let c = ok(json!({
            "Application": "1.2<b>", "Date": "pas une date",
            "Profils": { "Liste": [
                { "Id": "../../x", "Mode": "Jeu", "Nom": "a" }, { "Id": "0000000b", "Mode": "Autre", "Nom": "a" }, { "Id": "0000000c", "Mode": "Jeu", "Nom": "\u{202e}\n " },
                { "Id": "0000000A", "Mode": "Jeu", "Nom": format!("  Un\n\u{202e}{}", "x".repeat(60)), "Date": "hier", "Lanceur": "Inconnu",
                  "Souris": { "Frequence": 9999, "Dpi": 5 }, "Alimentation": { "Mode": "x & calc", "Ecran": "600,0", "Veille": "1,2,3", "Autre": "1" },
                  "Ecrans": { "Liste": [{ "Id": "\\\\?\\DISPLAY#AUS1234#9&zz&0", "Titre": "Vieux", "Resolution": "2560x1440", "Frequence": 5000, "Hdr": "oui" }, { "Id": "\\\\?\\DISPLAY#DEL1#7", "Resolution": "x", "Frequence": 60, "Hdr": true }, { "Titre": "sans" }] },
                  "Applis": { "bon.exe": "Fermer", "a\"b": "Fermer", "c|d": "Garder", "fin\\": "Garder", "autre": "Effacer" }, "Taches": { "\\Tache": "Laisser" }, "Services": { "Spooler": 3, "x|y": "a" },
                  "Reglages": { "Etats": { "Simple": "Active", "Hors": "Desactive", "Boot": "Active", "Inconnu": "Active", "Alerte": "Peut-être" } } },
                { "Id": "0000000a", "Mode": "Bureau", "Nom": "Doublon" }], "Choix": { "Bureau": "0000000a", "Jeu": "0000000A" }, "Modeles": ["Epic", "Autre"] },
            "Jeux": { "Choix": { "a": "aucun", "b": "", "c": "ffffffff", "d": 3 }, "Ajoutes": [{ "Nom": "N", "Chemin": "C:\\Windows\\notepad.exe" }, { "Nom": "N", "Chemin": "\\\\serveur\\x.exe" }, { "Nom": "N", "Chemin": "C:\\absent\\x.exe" }, { "Nom": "N", "Chemin": "C:\\Windows\\win.ini" }] },
            "Options": { "MajIgnorees": ["Epic", "a/b", ""] },
            "Reglages": [{ "Id": "Simple", "Etat": "Active" }, { "Id": "Simple", "Etat": "Active" }, { "Id": "Alerte", "Etat": "Desactive" }, { "Id": "Hors", "Etat": "Desactive" }, { "Id": "Boot", "Etat": "Desactive" }, { "Id": "Absent", "Etat": "Active" }, { "Id": "Inconnu", "Etat": "Active" }, { "Id": "Simple", "Etat": "Origine" }],
        }));
        assert_eq!((c.application.as_str(), c.date, c.profils.len(), c.modeles.clone(), c.ajoutes.len(), c.jeux.len()), ("1.2", None, 1, vec!["Epic".to_string()], 1, 2));
        let p = &c.profils[0];
        assert_eq!((mot(&p["Id"]), mot(&p["Nom"]).chars().count(), mot(&p["Lanceur"]), p["Date"].clone()), ("0000000a".into(), 30, String::new(), Value::Null));
        assert_eq!((&p["Souris"]["Frequence"], &p["Souris"]["Dpi"], &p["Alimentation"]), (&json!(0), &Value::Null, &json!({ "Ecran": "600,0" })));
        assert_eq!(p["Ecrans"]["Liste"][0], json!({ "Id": "\\\\?\\DISPLAY#AUS1234#5&aa&0", "Titre": "Écran 1", "Resolution": "2560x1440", "Frequence": 0, "Hdr": null }));
        // Deux écrans pareils ici : impossible de savoir lequel, il reste comme il était.
        assert_eq!((p["Ecrans"]["Liste"][1]["Id"].clone(), p["Ecrans"]["Liste"].as_array().unwrap().len()), (json!("\\\\?\\DISPLAY#DEL1#7"), 2));
        assert_eq!((&p["Applis"], &p["Taches"], &p["Services"], &p["Reglages"]["Etats"]), (&json!({ "bon.exe": "Fermer" }), &json!({ "\\Tache": "Laisser" }), &json!({ "Spooler": "3" }), &json!({ "Simple": "Active" })));
        assert_eq!(c.proteges, [("0000000a".to_string(), "Hors".to_string(), "Desactive".to_string())]);
        assert_eq!((c.reglages.clone(), c.protections.clone()), (vec![("Simple".into(), Voulu::Active)], vec![("Alerte".into(), Voulu::Desactive), ("Hors".into(), Voulu::Desactive)]));
        assert_eq!(c.options, json!({ "RechercheAuto": true, "MajIgnorees": ["Epic"] }));

        // Reprise : le profil d'ici qui a le même nom est remplacé, et ce qui le désignait suit.
        let mut ici = Profils(json!({ "Liste": [], "Choix": { "Jeu": "00000001", "Bureau": "00000002" }, "Modeles": [] }));
        for (id, nom, m) in [("00000001", mot(&p["Nom"]).to_uppercase(), Mode::Jeu), ("00000002", "Bureautique".into(), Mode::Bureau), ("00000003", "Autre".into(), Mode::Jeu)] {
            let mut x = profil::nouveau(&nom, m, "");
            x["Id"] = json!(id);
            ici.ajouter(x);
        }
        let mut j = Jeux { choix: json!({ "epic:f": "00000001" }).as_object().unwrap().clone(), ..Default::default() };
        poser_profils(&mut ici, &mut j, &c, true);
        assert_eq!(liste(&ici.0["Liste"]).into_iter().map(|p| mot(&p["Id"])).collect::<Vec<_>>(), ["00000002", "00000003", "0000000a"]);
        assert_eq!((&ici.0["Choix"], &ici.0["Modeles"]), (&json!({ "Jeu": "0000000a", "Bureau": "00000002" }), &json!(["Epic"])));
        assert_eq!((j.choix["epic:f"].clone(), j.choix["a"].clone(), j.ajoutes.len(), j.trouves.len()), (json!("0000000a"), json!("aucun"), 1, 1));
        assert_eq!(ici.0["Liste"][2]["Reglages"]["Etats"], json!({ "Simple": "Active", "Hors": "Desactive" }));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn noms() {
        crate::langue::forcer(None);
        let p = |m: &str, n: &str| json!({ "Mode": m, "Nom": n });
        let mut v = [p("Bureau", "Desktop"), p("Jeu", "Gaming"), p("Jeu", "Jeu")];
        noms_de_base(&mut v, "en");
        assert_eq!(v, [p("Bureau", "Bureautique"), p("Jeu", "Gaming"), p("Jeu", "Jeu")]);
        let mut v = [p("Bureau", "Desktop")];
        noms_de_base(&mut v, "");
        assert_eq!(v[0]["Nom"], "Desktop", "une copie française ne change pas");
    }
}
