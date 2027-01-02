//! Partager un profil : une ligne de texte à envoyer à un ami, qui la copie et clique sur « Importer un profil ». Même code que Partage.ps1.
//!   OPTIMONOR1; nom=Fortnite; mode=jeu; souris=8000max; ecran1=240max,hdr0; energie=performances; lanceur=Epic; oui=ModeJeu; non=XboxEnregistrement; FIN
//! « max » : c'était le maximum du matériel. Chez l'ami, ça devient son maximum à lui.
//! Rien de personnel dedans : ni nom de PC, ni modèle d'écran, ni applis. Et un code reçu vient de quelqu'un d'autre : chaque valeur
//! est comparée à ce qu'un profil a le droit de retenir, le reste est ignoré. Il ne peut donc pas toucher aux réglages de sécurité.
use crate::affichage::Ecran;
use crate::choix::{valeur_profil, Partie, Valeur};
use crate::donnees::*;
use crate::energie::{self, Alimentation, DUREES, MODES};
use crate::etat::Etat;
use crate::langue::{t, tf};
use crate::moteur::{Lu, Reglages};
use crate::onglets::{Droite, Ligne, Ton};
use serde_json::json;

const FREQUENCES: [i64; 7] = [125, 250, 500, 1000, 2000, 4000, 8000];
/// Le mot du code, et la clé de l'alimentation.
const DUREE: [(&str, &str); 2] = [("eteindre", "Ecran"), ("veille", "Veille")];
const ENERGIE: [&str; 3] = ["econome", "equilibre", "performances"];
pub const NOM_MAXI: usize = 30;

/// Les écrans branchés, le principal d'abord, puis de gauche à droite : le même ordre chez tout le monde.
fn ordonnes(e: &Etat) -> Vec<&Ecran> {
    e.ecrans.iter().filter(|x| x.principal).chain(e.ecrans.iter().filter(|x| !x.principal)).collect()
}
fn en_code(hz: i64, possibles: impl Iterator<Item = i64>) -> String {
    format!("{hz}{}", if possibles.max().is_some_and(|m| hz >= m) { "max" } else { "" })
}

pub fn ecrire(e: &Etat, p: &Value) -> String {
    let nom: String = mot(&p["Nom"]).chars().map(|c| if c.is_control() || matches!(c, ';' | '=') { ' ' } else { c }).collect();
    let mut v = vec!["OPTIMONOR1".to_string(), format!("nom={}", nom.split_whitespace().collect::<Vec<_>>().join(" ")), format!("mode={}", if p["Mode"] == "Jeu" { "jeu" } else { "bureau" })];
    if let Some(hz) = valeur_profil(p, Partie::Souris, "") {
        v.push(format!("souris={}", en_code(hz.nombre(), e.souris.modele().into_iter().flat_map(|s| s.frequences.iter().copied()))));
    }
    for (n, x) in ordonnes(e).into_iter().enumerate() {
        let mut l = vec![];
        if let Some(hz) = valeur_profil(p, Partie::Frequence, &x.id) {
            l.push(en_code(hz.nombre(), x.frequences.iter().map(|f| *f as i64)));
        }
        if let Some(Valeur::Oui(h)) = valeur_profil(p, Partie::Hdr, &x.id) {
            l.push(format!("hdr{}", h as u8));
        }
        if !l.is_empty() {
            v.push(format!("ecran{}={}", n + 1, l.join(",")));
        }
    }
    for (m, cle) in DUREE {
        if let Some(d) = valeur_profil(p, Partie::Alimentation, cle) {
            v.push(format!("{m}={}", energie::couper(d.texte()).0)); // sur un portable : la durée sur secteur
        }
    }
    if let Some(m) = valeur_profil(p, Partie::Alimentation, "Mode") {
        // « Performances supérieures » n'existe que sur certains PC.
        v.push(format!("energie={}", MODES.iter().position(|x| x.0 == m.texte()).and_then(|n| ENERGIE.get(n)).unwrap_or(&ENERGIE[2])));
    }
    if vrai(&p["Lanceur"]) {
        v.push(format!("lanceur={}", mot(&p["Lanceur"])));
    }
    if let Some(r) = e.lu::<Reglages>() {
        for (m, etat) in [("oui", "Active"), ("non", "Desactive")] {
            let ids: Vec<&str> = r.catalogue.tous().filter(|x| x.partage() && valeur_profil(p, Partie::Reglage, &x.id).is_some_and(|v| v.texte() == etat)).map(|x| x.id.as_str()).collect();
            if !ids.is_empty() {
                v.push(format!("{m}={}", ids.join(",")));
            }
        }
    }
    v.push("FIN".into());
    v.join("; ")
}

/// Un profil reçu, adapté à ce PC.
#[derive(Debug)]
pub struct Recu {
    pub profil: Value,
    pub lignes: Vec<Ligne>,
    pub ignores: Vec<String>,
}
/// La fréquence d'ici qui ressemble le plus à celle du code : le maximum si c'en était un, sinon la même, sinon juste en dessous.
fn proche(voulue: i64, max: bool, possibles: &[i64]) -> i64 {
    let dessous = possibles.iter().copied().filter(|f| max || *f <= voulue).max();
    dessous.or_else(|| possibles.iter().copied().min()).unwrap_or(voulue)
}
fn simple(nom: String, valeur: String) -> Ligne {
    Ligne::nouvelle(nom, "").droite(Droite::Etat(valeur, Ton::Texte))
}
fn frequence(nom: String, code: i64, ici: i64, detail: String) -> Ligne {
    if code == ici { simple(nom, format!("{ici} Hz")) } else { Ligne::nouvelle(nom, detail).droite(Droite::Change(format!("{code} Hz"), format!("{ici} Hz"))) }
}
/// « 8000max » : le nombre, et si c'était le maximum. Entre `mini` et `maxi` chiffres.
fn hertz(s: &str, chiffres: std::ops::RangeInclusive<usize>) -> Option<(i64, bool)> {
    let n = s.bytes().take_while(u8::is_ascii_digit).count();
    let max = s[n..].eq_ignore_ascii_case("max");
    (chiffres.contains(&n) && (max || n == s.len())).then(|| s[..n].parse().ok().map(|x| (x, max))).flatten()
}
/// Le corps du premier code entier de ce texte, et sa version. `Err(vrai)` : un code commence, mais ne finit pas.
fn trouver(plat: &str) -> std::result::Result<(u32, &str), bool> {
    let bas = plat.to_ascii_lowercase();
    let mut debut = false;
    for (i, m) in bas.match_indices("optimonor") {
        let reste = &bas[i + m.len()..];
        let n = reste.bytes().take_while(u8::is_ascii_digit).count();
        debut |= n > 0;
        let apres = &reste[n..];
        let blanc = apres.starts_with(' ') as usize;
        if !(1..=3).contains(&n) || !apres[blanc..].starts_with(';') {
            continue;
        }
        let a = i + m.len() + n + blanc + 1;
        for (j, _) in bas[a..].match_indices(';') {
            let f = bas[a + j + 1..].strip_prefix(' ').unwrap_or(&bas[a + j + 1..]);
            if f.strip_prefix("fin").is_some_and(|x| !x.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_')) {
                return Ok((reste[..n].parse().unwrap_or(0), &plat[a..a + j]));
            }
        }
    }
    Err(debut)
}

pub fn lire(e: &Etat, texte: &str) -> std::result::Result<Recu, String> {
    // Une messagerie peut couper la ligne en plusieurs.
    let plat = texte.chars().take(20000).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ");
    let (version, corps) = trouver(&plat).map_err(|debut| t(if debut { "Ce code est incomplet. Copie-le en entier, jusqu'à « FIN », puis recommence." } else { "Copie d'abord le code reçu (ou tout le message), puis reclique sur « Importer un profil »." }))?;
    if version > 1 {
        return Err(t("Ce code vient d'une version plus récente d'Opti Monor. Mets l'application à jour, puis recommence."));
    }
    let mut code: Vec<(String, String)> = vec![];
    for x in corps.split(';') {
        let Some((k, v)) = x.split_once('=') else { continue };
        let k = k.trim_start_matches([' ', '>']).trim_end().to_ascii_lowercase();
        let lettres = k.strip_suffix(|c: char| c.is_ascii_digit()).unwrap_or(&k);
        if !lettres.is_empty() && lettres.bytes().all(|c| c.is_ascii_lowercase()) {
            code.retain(|x| x.0 != k);
            code.push((k, v.trim().into()));
        }
    }
    let de = |k: &str| code.iter().find(|x| x.0 == k).map_or("", |x| x.1.as_str());
    let mode = match de("mode").to_lowercase().as_str() {
        "jeu" => Mode::Jeu,
        "bureau" => Mode::Bureau,
        _ => return Err(t("Ce code est abîmé : il ne dit pas s'il est pour le mode Jeu ou Bureautique.")),
    };
    let nom: String = de("nom").chars().filter(|c| !c.is_control()).take(NOM_MAXI).collect();
    let nom = if nom.trim().is_empty() { t("Profil reçu") } else { nom.trim().to_string() };
    let mut p = crate::profil::nouveau(&nom, mode, "");
    p["Souris"]["Frequence"] = json!(0);
    let (mut lignes, mut ignores): (Vec<Ligne>, Vec<String>) = (vec![], vec![]);

    if let Some((hz, max)) = hertz(de("souris"), 3..=4).filter(|x| FREQUENCES.contains(&x.0)) {
        let s = e.souris.modele();
        let ici = s.map_or(hz, |s| proche(hz, max, &s.frequences));
        p["Souris"]["Frequence"] = json!(ici);
        let detail = t(if s.is_none() { "Ta souris Logitech n'est pas détectée pour l'instant." } else if max { "Le maximum de ta souris." } else { "Le plus proche sur ta souris." });
        let l = frequence(t("Souris"), hz, ici, detail.clone());
        lignes.push(if s.is_none() { Ligne { detail, ..l } } else { l });
    }
    let ecrans = ordonnes(e);
    let mut liste_ecrans = vec![];
    for n in 1..=9 {
        let v = de(&format!("ecran{n}")).to_ascii_lowercase();
        let (hz, hdr) = v.split_once("hdr").map_or((v.as_str(), None), |x| (x.0.strip_suffix(',').unwrap_or(x.0), Some(x.1)));
        let voulue = hertz(hz, 2..=3);
        if v.is_empty() || (!hz.is_empty() && voulue.is_none()) || !matches!(hdr, None | Some("0" | "1")) {
            continue;
        }
        let Some(x) = ecrans.get(n - 1) else {
            ignores.push(t("un écran de plus que toi"));
            continue;
        };
        let mut l = json!({ "Id": x.id, "Titre": x.titre, "Resolution": null, "Frequence": 0, "Hdr": null });
        if let Some((hz, max)) = voulue {
            let ici = proche(hz, max, &x.frequences.iter().map(|f| *f as i64).collect::<Vec<_>>());
            l["Frequence"] = json!(ici);
            lignes.push(frequence(x.titre.clone(), hz, ici, t(if max { "Le maximum de ton écran." } else { "Le plus proche sur ton écran." })));
        }
        match hdr {
            Some(h) if x.hdr_possible => {
                l["Hdr"] = json!(h == "1");
                lignes.push(simple(format!("{}, HDR", x.titre), Valeur::Oui(h == "1").dire(Partie::Hdr, "")));
            }
            Some("1") => ignores.push(t("le HDR, que ton écran n'a pas")),
            _ => {}
        }
        liste_ecrans.push(l);
    }
    p["Ecrans"]["Liste"] = json!(liste_ecrans);
    let ici = e.lu::<Alimentation>();
    for (m, cle) in DUREE {
        let Some(d) = de(m).parse::<u32>().ok().filter(|d| DUREES.contains(d)) else { continue };
        // Un portable garde sa durée sur batterie.
        let v = ici.filter(|a| a.portable).map_or(d.to_string(), |a| format!("{d},{}", energie::couper(a.valeur(cle)).1));
        lignes.push(simple(energie::nom(cle), energie::dire(cle, &v)));
        p["Alimentation"][cle] = json!(v);
    }
    if let Some(n) = ENERGIE.iter().position(|x| x.eq_ignore_ascii_case(de("energie"))) {
        p["Alimentation"]["Mode"] = json!(MODES[n].0);
        lignes.push(simple(energie::nom("Mode"), energie::dire("Mode", MODES[n].0)));
    }
    if !de("lanceur").is_empty() && mode == Mode::Jeu {
        match liste(&e.config["Lanceurs"]).into_iter().find(|l| mot(&l["Id"]).eq_ignore_ascii_case(de("lanceur"))) {
            Some(l) => {
                p["Lanceur"] = l["Id"].clone();
                lignes.push(simple(t("Lanceur de jeux"), mot(&l["Nom"])));
            }
            None => ignores.push(t("un lanceur de jeux inconnu")),
        }
    }
    let mut absents = 0;
    let vide = Reglages::default();
    let r = e.lu::<Reglages>().unwrap_or(&vide);
    for (m, etat) in [("oui", "Active"), ("non", "Desactive")] {
        let mut vus: Vec<String> = vec![];
        for id in de(m).split(',').map(str::trim).filter(|x| !x.is_empty()) {
            if vus.iter().any(|v| v.eq_ignore_ascii_case(id)) {
                continue;
            }
            vus.push(id.into());
            let x = r.catalogue.tous().find(|x| x.id.eq_ignore_ascii_case(id));
            if let Some(x) = x.filter(|x| vrai(&x.v["HorsPartage"])) {
                ignores.push(tf("« %1 », qu'un code ne peut pas changer", &[&x.nom_affiche()]));
                continue;
            }
            let Some(x) = x.filter(|x| x.profil() && !matches!(r.lu(&x.id), Lu::Absent | Lu::Verrouille) && p["Reglages"]["Etats"][&x.id].is_null()) else {
                absents += 1;
                continue;
            };
            p["Reglages"]["Etats"][&x.id] = json!(etat);
            lignes.push(Ligne { detail: x.alerte(etat), ton: Ton::Alerte, ..simple(x.nom_affiche(), crate::moteur::dire_etat(etat)) });
        }
    }
    if absents > 0 {
        ignores.push(if absents > 1 { tf("%1 réglages qui n'existent pas ici", &[&absents]) } else { t("un réglage qui n'existe pas ici") });
    }
    if lignes.is_empty() {
        return Err(t("Ce code ne contient rien que ton PC puisse utiliser."));
    }
    let mut uniques: Vec<String> = vec![];
    ignores.into_iter().for_each(|i| if !uniques.contains(&i) { uniques.push(i) });
    Ok(Recu { profil: p, lignes, ignores: uniques })
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::moteur::{Catalogue, Groupe, Reglage};
    use crate::souris::{Modele, Souris};
    fn etat() -> Etat {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("opti-rust-partage"));
        e.souris = Souris::Prete(Modele { frequences: vec![125, 500, 1000, 4000], ..Default::default() });
        let x = |id: &str, principal, hdr_possible, f: &[u32]| Ecran { id: id.into(), titre: id.to_uppercase(), principal, hdr_possible, frequences: f.to_vec(), ..Default::default() };
        e.ecrans = vec![x("b", false, false, &[60, 75]), x("a", true, true, &[60, 144, 240])];
        e.config = json!({ "Lanceurs": [{ "Id": "Epic", "Nom": "Epic Games" }] });
        e.poser(Alimentation { portable: true, ecran: "300,120".into(), veille: "0,600".into(), ..Default::default() });
        let r = |id: &str, plus: Value| { let mut v = json!({ "Id": id, "Nom": id }); v.as_object_mut().unwrap().extend(plus.as_object().unwrap().clone()); Reglage::nouveau(v, crate::etat::Page::Reglages) };
        let cat = Catalogue(vec![Groupe { nom: "G".into(), page: crate::etat::Page::Reglages, lignes: vec![], reglages: vec![r("ModeJeu", json!({})), r("Xbox", json!({ "AlerteDesactiver": "Attention." })), r("MAJ", json!({ "HorsPartage": true })), r("Boot", json!({ "Redemarrage": true }))] }]);
        let etats = ["ModeJeu", "Xbox", "MAJ", "Boot"].into_iter().map(|i| (i.to_string(), Lu::Desactive)).collect();
        e.poser(Reglages { catalogue: std::sync::Arc::new(cat), etats, ..Default::default() });
        e
    }
    #[test]
    fn aller_et_retour() {
        let e = etat();
        let mut p = crate::profil::nouveau("Fort; nite=1", Mode::Jeu, "Epic");
        p["Souris"] = json!({ "Frequence": 4000, "Dpi": 800 });
        p["Ecrans"]["Liste"] = json!([{ "Id": "a", "Titre": "A", "Resolution": "1920x1080", "Frequence": 144, "Hdr": false }, { "Id": "b", "Titre": "B", "Frequence": 75, "Hdr": null }]);
        p["Alimentation"] = json!({ "Ecran": "0,60", "Mode": MODES[2].0 });
        p["Reglages"]["Etats"] = json!({ "ModeJeu": "Active", "Xbox": "Desactive", "MAJ": "Desactive" });
        let code = ecrire(&e, &p);
        assert_eq!(code, "OPTIMONOR1; nom=Fort nite 1; mode=jeu; souris=4000max; ecran1=144,hdr0; ecran2=75max; eteindre=0; energie=performances; lanceur=Epic; oui=ModeJeu; non=Xbox; FIN");
        let r = lire(&e, &format!("Tiens !\r\n> {}\r\nà plus", code.replace("; oui", ";\r\n oui"))).unwrap();
        assert_eq!((&r.profil["Souris"]["Frequence"], &r.profil["Ecrans"]["Liste"][0]["Hdr"], &r.profil["Alimentation"], &r.profil["Lanceur"]), (&json!(4000), &json!(false), &json!({ "Ecran": "0,120", "Mode": MODES[2].0 }), &json!("Epic")));
        assert_eq!(r.profil["Reglages"]["Etats"], json!({ "ModeJeu": "Active", "Xbox": "Desactive" }));
        assert!(r.ignores.is_empty() && r.lignes.iter().any(|l| l.detail == "Attention."));
    }
    #[test]
    fn chez_un_autre() {
        let e = etat();
        let r = lire(&e, "optimonor1 ;mode=JEU;souris=8000max;ecran1=360max,hdr1;ecran2=100,hdr1;ecran3=60;oui=MAJ,Boot,Rien,ModeJeu,modejeu;lanceur=Autre; fin.").unwrap();
        assert_eq!((mot(&r.profil["Nom"]), &r.profil["Souris"]["Frequence"], &r.profil["Ecrans"]["Liste"][0]["Frequence"], &r.profil["Ecrans"]["Liste"][1]["Frequence"]), ("Profil reçu".into(), &json!(4000), &json!(240), &json!(75)));
        assert_eq!(r.ignores, ["le HDR, que ton écran n'a pas", "un écran de plus que toi", "un lanceur de jeux inconnu", "« MAJ », qu'un code ne peut pas changer", "2 réglages qui n'existent pas ici"]);
        assert_eq!(r.lignes[0].detail, "Le maximum de ta souris.");
        let erreur = |s: &str| lire(&e, s).unwrap_err();
        assert!(erreur("bonjour").starts_with("Copie d'abord") && erreur("OPTIMONOR1; mode=jeu; souris").starts_with("Ce code est incomplet") && erreur("OPTIMONOR1; mode=jeu; FINI").starts_with("Ce code est incomplet"));
        assert!(erreur("OPTIMONOR2; mode=jeu; FIN").contains("plus récente") && erreur("OPTIMONOR1; souris=1000; FIN").contains("abîmé") && erreur("OPTIMONOR1; mode=jeu; souris=999; non=MAJ; FIN").contains("ne contient rien"));
        assert_eq!((proche(300, false, &[125, 500]), proche(60, false, &[125, 500]), proche(1000, true, &[125, 500])), (125, 125, 500));
    }
}
