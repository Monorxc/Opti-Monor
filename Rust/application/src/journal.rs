//! Le journal de Windows (l'Observateur d'événements) : le lire, trier ses messages et y retrouver les plantages. Même analyse qu'Evenements.ps1.
//! Lecture seule. Rien n'est envoyé.
use crate::dates::{self, JOUR};
use crate::donnees::{lire_json, lire_psd1, liste, mot, Dossier, Value};
use crate::ecrans_bleus;
use crate::langue::{lire as dit, tf};
use crate::pc::Rendu;
use serde_json::json;
use std::collections::HashMap;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_EVT_CHANNEL_NOT_FOUND, ERROR_INSUFFICIENT_BUFFER, ERROR_NO_MORE_ITEMS};
use windows::Win32::System::EventLog::*;

pub const NOYAU: &str = "Microsoft-Windows-Kernel-Power";
const RAPPORT: &str = "Microsoft-Windows-WER-SystemErrorReporting";
const MATERIEL: &str = "Microsoft-Windows-WHEA-Logger";
/// Au-delà, les plus anciens sont laissés.
const MAXIMUM: usize = 20000;
pub const FICHIER: &str = "evenements.json";

// ---------------------------------------------------------------- Lire ------

/// Un message du journal. Ses valeurs sont en texte, vides pour des octets.
#[derive(Clone, Debug, Default)]
pub struct Message {
    pub source: String,
    pub id: u32,
    pub niveau: u8,
    pub date: i64,
    pub valeurs: Vec<String>,
}
impl Message {
    pub fn valeur(&self, n: usize) -> &str {
        self.valeurs.get(n).map_or("", |s| s.trim())
    }
}
/// Ce qu'on cherche. Vide : tout.
#[derive(Clone, Copy, Debug, Default)]
pub struct Filtre {
    pub journaux: &'static [&'static str],
    pub source: &'static str,
    pub numeros: &'static [u32],
    pub niveaux: &'static [u8],
    /// Pas plus vieux que ce nombre de jours ; 0 : tout.
    pub jours: i64,
}
/// D'où viennent les messages : Windows, ou une liste écrite pour un essai.
pub trait Source {
    /// Du plus récent au plus ancien. `vu` reçoit le message, et de quoi lire son texte.
    fn parcourir(&self, f: &Filtre, maximum: usize, ancien: bool, vu: &mut dyn FnMut(Message, &dyn Fn() -> String)) -> Rendu<()>;
    fn lire(&self, f: &Filtre, maximum: usize) -> Rendu<Vec<Message>> {
        let mut v = vec![];
        self.parcourir(f, maximum, false, &mut |m, _| v.push(m))?;
        Ok(v)
    }
}

pub struct Windows;
struct Poignee(EVT_HANDLE);
impl Drop for Poignee {
    fn drop(&mut self) {
        let _ = unsafe { EvtClose(self.0) };
    }
}
impl Filtre {
    fn requete(&self) -> String {
        let mut v = vec![];
        if !self.source.is_empty() {
            v.push(format!("Provider[@Name='{}']", self.source));
        }
        for (nom, n) in [("EventID", self.numeros.to_vec()), ("Level", self.niveaux.iter().map(|n| *n as u32).collect())] {
            if !n.is_empty() {
                v.push(format!("({})", n.iter().map(|x| format!("{nom}={x}")).collect::<Vec<_>>().join(" or ")));
            }
        }
        if self.jours > 0 {
            v.push(format!("TimeCreated[timediff(@SystemTime) <= {}]", self.jours * JOUR * 1000));
        }
        if v.is_empty() { "*".into() } else { format!("*[System[{}]]", v.join(" and ")) }
    }
}
/// Une valeur de Windows, écrite comme .NET l'écrit.
#[allow(non_upper_case_globals)]
unsafe fn ecrire(v: &EVT_VARIANT) -> String {
    let a = v.Anonymous;
    if v.Type & EVT_VARIANT_TYPE_ARRAY != 0 {
        return String::new();
    }
    unsafe {
        match EVT_VARIANT_TYPE((v.Type & EVT_VARIANT_TYPE_MASK) as i32) {
            EvtVarTypeString if !a.StringVal.is_null() => a.StringVal.to_string().unwrap_or_default(),
            EvtVarTypeAnsiString if !a.AnsiStringVal.is_null() => a.AnsiStringVal.to_string().unwrap_or_default(),
            EvtVarTypeSByte => a.SByteVal.to_string(),
            EvtVarTypeByte => a.ByteVal.to_string(),
            EvtVarTypeInt16 => a.Int16Val.to_string(),
            EvtVarTypeUInt16 => a.UInt16Val.to_string(),
            EvtVarTypeInt32 => a.Int32Val.to_string(),
            EvtVarTypeUInt32 | EvtVarTypeHexInt32 => a.UInt32Val.to_string(),
            EvtVarTypeInt64 => a.Int64Val.to_string(),
            EvtVarTypeUInt64 | EvtVarTypeHexInt64 | EvtVarTypeFileTime => a.UInt64Val.to_string(),
            EvtVarTypeSizeT => a.SizeTVal.to_string(),
            EvtVarTypeSingle => a.SingleVal.to_string(),
            EvtVarTypeDouble => a.DoubleVal.to_string(),
            EvtVarTypeBoolean => if a.BooleanVal.as_bool() { "True" } else { "False" }.into(),
            EvtVarTypeGuid if !a.GuidVal.is_null() => format!("{:?}", *a.GuidVal).to_lowercase(),
            _ => String::new(),
        }
    }
}
/// `tampon` garde les textes : les valeurs rendues pointent dedans.
fn rendre<'a>(contexte: &Poignee, e: EVT_HANDLE, tampon: &'a mut Vec<u64>) -> Option<&'a [EVT_VARIANT]> {
    let (mut octets, mut n) = (0, 0);
    for _ in 0..2 {
        let place = (tampon.len() * 8) as u32;
        match unsafe { EvtRender(Some(contexte.0), e, EvtRenderEventValues.0, place, Some(tampon.as_mut_ptr() as _), &mut octets, &mut n) } {
            Ok(()) => return Some(unsafe { std::slice::from_raw_parts(tampon.as_ptr() as *const EVT_VARIANT, n as usize) }),
            Err(x) if x.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => tampon.resize(octets as usize / 8 + 1, 0),
            Err(_) => return None,
        }
    }
    None
}
fn texte_windows(auteur: Option<&Poignee>, e: EVT_HANDLE) -> String {
    let Some(auteur) = auteur else { return String::new() };
    let mut v = vec![0u16; 2048];
    for _ in 0..2 {
        let mut n = 0;
        match unsafe { EvtFormatMessage(Some(auteur.0), Some(e), 0, None, EvtFormatMessageEvent.0, Some(&mut v), &mut n) } {
            Ok(()) => return crate::pc::u16z(&v).trim().to_string(),
            Err(x) if x.code() == ERROR_INSUFFICIENT_BUFFER.to_hresult() => v.resize(n as usize + 1, 0),
            Err(_) => break,
        }
    }
    String::new()
}
/// Un journal en cours de lecture.
struct Lecteur {
    q: Poignee,
    lot: std::vec::IntoIter<Poignee>,
    /// Le prochain message, déjà lu.
    tete: Option<(Message, Poignee)>,
}
/// De quoi lire les messages, partagé entre les journaux.
struct Outils {
    systeme: Poignee,
    valeurs: Poignee,
    a: Vec<u64>,
    b: Vec<u64>,
}
fn souci(e: windows::core::Error) -> String {
    e.message().trim().trim_end_matches('.').to_string()
}
impl Lecteur {
    /// `None` : ce PC n'a pas ce journal. Rien dedans, ce n'est pas une panne.
    fn ouvrir(f: &Filtre, journal: &str, ancien: bool) -> Rendu<Option<Lecteur>> {
        let sens = if ancien { EvtQueryForwardDirection } else { EvtQueryReverseDirection };
        match unsafe { EvtQuery(None, &HSTRING::from(journal), &HSTRING::from(f.requete()), EvtQueryChannelPath.0 | sens.0) } {
            Ok(q) => Ok(Some(Lecteur { q: Poignee(q), lot: vec![].into_iter(), tete: None })),
            Err(e) if e.code() == ERROR_EVT_CHANNEL_NOT_FOUND.to_hresult() => Ok(None),
            Err(e) => Err(souci(e)),
        }
    }
    fn avancer(&mut self, o: &mut Outils) -> Rendu<()> {
        self.tete = None;
        while self.tete.is_none() {
            let Some(e) = self.lot.next() else {
                let mut lot = [0isize; 64];
                let mut n = 0;
                match unsafe { EvtNext(self.q.0, &mut lot, 30000, 0, &mut n) } {
                    Ok(()) if n > 0 => self.lot = lot[..n as usize].iter().map(|e| Poignee(EVT_HANDLE(*e))).collect::<Vec<_>>().into_iter(),
                    Err(e) if e.code() != ERROR_NO_MORE_ITEMS.to_hresult() => return Err(souci(e)),
                    _ => return Ok(()),
                }
                continue;
            };
            let Some(s) = rendre(&o.systeme, e.0, &mut o.a) else { continue };
            let quoi = |i: EVT_SYSTEM_PROPERTY_ID| s.get(i.0 as usize).map(|v| unsafe { ecrire(v) }).unwrap_or_default();
            let mut m = Message { source: quoi(EvtSystemProviderName), id: quoi(EvtSystemEventID).parse().unwrap_or(0), niveau: quoi(EvtSystemLevel).parse().unwrap_or(0), date: quoi(EvtSystemTimeCreated).parse().ok().and_then(dates::de_windows).unwrap_or(0), valeurs: vec![] };
            m.valeurs = rendre(&o.valeurs, e.0, &mut o.b).unwrap_or_default().iter().map(|v| unsafe { ecrire(v) }).collect();
            self.tete = Some((m, e));
        }
        Ok(())
    }
}
impl Source for Windows {
    fn parcourir(&self, f: &Filtre, maximum: usize, ancien: bool, vu: &mut dyn FnMut(Message, &dyn Fn() -> String)) -> Rendu<()> {
        let contexte = |quoi: EVT_RENDER_CONTEXT_FLAGS| unsafe { EvtCreateRenderContext(None, quoi.0) }.map(Poignee).map_err(souci);
        let mut o = Outils { systeme: contexte(EvtRenderContextSystem)?, valeurs: contexte(EvtRenderContextUser)?, a: vec![0; 512], b: vec![0; 1024] };
        let mut v = vec![];
        for j in f.journaux {
            if let Some(mut l) = Lecteur::ouvrir(f, j, ancien)? {
                l.avancer(&mut o)?;
                v.push(l);
            }
        }
        let mut auteurs: HashMap<String, Option<Poignee>> = HashMap::new();
        for _ in 0..maximum {
            // Windows rend les journaux l'un après l'autre : on les mêle nous-mêmes, dans l'ordre des dates.
            let date = |l: &&mut Lecteur| l.tete.as_ref().map(|t| if ancien { -t.0.date } else { t.0.date });
            let Some(l) = v.iter_mut().filter(|l| l.tete.is_some()).max_by_key(date) else { break };
            let Some((m, e)) = l.tete.take() else { break };
            let auteur = auteurs.entry(m.source.clone()).or_insert_with_key(|s| unsafe { EvtOpenPublisherMetadata(None, &HSTRING::from(s.as_str()), PCWSTR::null(), 0, 0) }.ok().map(Poignee));
            vu(m, &|| texte_windows(auteur.as_ref(), e.0));
            // Coupé en route : on garde ce qui est venu.
            let _ = l.avancer(&mut o);
        }
        Ok(())
    }
}

// ----------------------------------------------------- Ce qu'Opti Monor sait ------

/// Les messages, les codes et les pilotes connus : Evenements.psd1 et EcransBleus.psd1.
#[derive(Clone, Debug, Default)]
pub struct Savoir {
    pub evenements: Value,
    pub bleus: Value,
}
fn meme(v: &Value, s: &str) -> bool {
    mot(v).to_lowercase() == s.to_lowercase()
}
impl Savoir {
    pub fn lire(d: &Dossier) -> Savoir {
        let f = |n: &str| lire_psd1(&d.0.join("Application").join(n));
        Savoir { evenements: f("Evenements.psd1"), bleus: f("EcransBleus.psd1") }
    }
    /// La première explication qui correspond.
    pub fn connu(&self, source: &str, id: u32) -> Option<&Value> {
        liste(&self.evenements["Evenements"]).into_iter().find(|c| liste(&c["Source"]).iter().any(|s| meme(s, source)) && (c["Id"].is_null() || liste(&c["Id"]).iter().any(|i| i.as_u64() == Some(id as u64))))
    }
    pub fn code(&self, code: &str) -> &Value {
        &self.evenements["Codes"][code]
    }
}

/// Le texte pris par un motif du catalogue : après les premiers deux-points, la première ligne, ou ce qui précède « -- ».
fn extraire(motif: &str, texte: &str) -> String {
    let Some((avant, apres)) = texte.split_once(':') else { return String::new() };
    if avant.is_empty() || avant.contains(['\r', '\n']) {
        return String::new();
    }
    let ligne = apres.trim_start().lines().next().unwrap_or("");
    if !motif.ends_with("--") {
        return ligne.trim_end().into();
    }
    ligne.match_indices("--").map(|(i, _)| &ligne[..i]).find(|x| x.trim_end().len() < x.len() && !x.trim().is_empty()).unwrap_or("").trim_end().into()
}
/// Le programme ou le service dont parle le message.
fn sujet(m: &Message, connu: Option<&Value>) -> String {
    let Some((c, n)) = connu.and_then(|c| Some((c, c["Sujet"].as_u64()? as usize))) else { return String::new() };
    let texte = m.valeur(n);
    if let Some(motif) = c["Motif"].as_str() {
        return extraire(motif, texte);
    }
    // svchost fait tourner tous les services : le fichier en cause dit lequel.
    if texte.eq_ignore_ascii_case("svchost.exe") && m.valeurs.len() > 3 {
        return format!("{texte} ({})", m.valeurs[3]);
    }
    texte.into()
}
/// Windows écrit le même code de plusieurs façons : 159, 0x0000009f ou 0x1000009f.
pub fn code_erreur(valeur: &str) -> String {
    let v = valeur.trim_start();
    let hexa = v.starts_with("0x") || v.starts_with("0X");
    let v = if hexa { &v[2..] } else { v };
    let chiffres: String = v.chars().take_while(|c| if hexa { c.is_ascii_hexdigit() } else { c.is_ascii_digit() }).collect();
    let mut n = i64::from_str_radix(&chiffres, if hexa { 16 } else { 10 }).unwrap_or(0);
    // 0xC000021A, lui, s'écrit en entier.
    if n >> 28 == 1 {
        n &= 0x0fff_ffff;
    }
    if n == 0 { String::new() } else { format!("0x{n:X}") }
}
/// Les nombres « 0x… » d'un texte.
pub fn hexas(s: &str) -> Vec<String> {
    s.match_indices("0x").map(|(i, _)| s[i..].chars().take(2).chain(s[i + 2..].chars().take_while(|c| c.is_ascii_hexdigit())).collect::<String>()).filter(|x| x.len() > 2).collect()
}

// ------------------------------------------------------------ Les plantages ------

/// `genre` : EcranBleu, Bouton (éteint en maintenant le bouton), Arret, Materiel, Pilote. Les deux derniers comptent par jour.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plantage {
    pub date: i64,
    pub code: String,
    pub genre: &'static str,
    pub nombre: i64,
    pub fichier: String,
    pub parametres: Vec<String>,
    /// Les erreurs notées autour de lui : elles en font partie.
    pub materiel: i64,
    pub pilote: i64,
}
/// Erreurs du processeur, de la mémoire ou du PCI Express. Sauf la 17 (PCI Express, corrigée toute seule) : certains PC en notent des milliers sans conséquence, et elles cacheraient les autres.
fn erreurs_materielles(j: &dyn Source) -> Rendu<Vec<Message>> {
    let f = Filtre { journaux: &["System"], source: MATERIEL, ..Default::default() };
    let mut v = j.lire(&Filtre { niveaux: &[1, 2], ..f }, 500)?;
    v.extend(j.lire(&Filtre { niveaux: &[3], numeros: &[2, 19, 21, 23, 25, 27, 28, 29, 41, 43, 45, 47, 49], ..f }, 500)?);
    Ok(v)
}
/// Tous les plantages du PC gardés dans le journal, du plus récent au plus ancien.
pub fn plantages(j: &dyn Source) -> Rendu<Vec<Plantage>> {
    let systeme = Filtre { journaux: &["System"], ..Default::default() };
    let mut bleus: Vec<(Plantage, bool)> = j
        .lire(&Filtre { source: RAPPORT, numeros: &[1001], ..systeme }, 500)?
        .into_iter()
        .map(|m| (Plantage { date: m.date, code: code_erreur(m.valeur(0)), genre: "EcranBleu", nombre: 1, fichier: m.valeur(1).into(), parametres: hexas(m.valeur(0)).into_iter().skip(1).collect(), ..Default::default() }, false))
        .collect();
    let mut arrets = vec![];
    for m in j.lire(&Filtre { source: NOYAU, numeros: &[41], ..systeme }, 500)? {
        let mut p = Plantage { date: m.date, code: code_erreur(m.valeur(0)), nombre: 1, ..Default::default() };
        // Le rapport d'un écran bleu s'écrit juste après, au même démarrage. Il ne sert qu'une fois : deux écrans bleus peuvent se suivre.
        let rapport = bleus.iter_mut().filter(|b| !b.1 && (-59..900).contains(&(b.0.date - m.date))).min_by_key(|b| b.0.date);
        let rapport = rapport.map(|b| {
            b.1 = true;
            b.0.clone()
        });
        if let (true, Some(r)) = (p.code.is_empty(), &rapport) {
            p.code = r.code.clone();
        }
        p.genre = if !p.code.is_empty() { "EcranBleu" } else if m.valeur(6).parse::<i64>().is_ok_and(|n| n != 0) { "Bouton" } else { "Arret" };
        if !p.code.is_empty() {
            let r = rapport.unwrap_or_default();
            p.fichier = r.fichier;
            p.parametres = if r.parametres.is_empty() { (1..=4).map(|i| format!("0x{:x}", m.valeur(i).parse::<u64>().unwrap_or(0))).collect() } else { r.parametres };
        }
        arrets.push(p);
    }
    arrets.extend(bleus.into_iter().filter(|b| !b.1).map(|b| b.0));
    let mut par_jour: Vec<Plantage> = vec![];
    let relances = j.lire(&Filtre { source: "Display", numeros: &[4101], ..systeme }, 500)?;
    for (genre, m) in erreurs_materielles(j)?.iter().map(|m| ("Materiel", m)).chain(relances.iter().map(|m| ("Pilote", m))) {
        if let Some(p) = arrets.iter_mut().find(|p| (p.date - m.date).abs() < 900) {
            *(if genre == "Pilote" { &mut p.pilote } else { &mut p.materiel }) += 1;
            continue;
        }
        match par_jour.iter_mut().find(|p| p.genre == genre && p.date.div_euclid(JOUR) == m.date.div_euclid(JOUR)) {
            Some(p) => p.nombre += 1,
            None => par_jour.push(Plantage { date: m.date, genre, nombre: 1, ..Default::default() }),
        }
    }
    arrets.extend(par_jour);
    arrets.sort_by_key(|p| -p.date);
    arrets.truncate(200);
    Ok(arrets)
}
fn en_json(p: &Plantage) -> Value {
    let mut v = json!({ "Date": dates::iso(p.date), "Code": p.code, "Nombre": p.nombre, "Type": p.genre });
    if p.genre == "EcranBleu" {
        v["Fichier"] = json!(p.fichier);
        v["Parametres"] = json!(p.parametres);
    }
    for (cle, n) in [("Materiel", p.materiel), ("Pilote", p.pilote)] {
        if n > 0 {
            v[cle] = json!(n);
        }
    }
    v
}

// ---------------------------------------------------------------- L'analyse ------

/// Tout ce que montre l'onglet Événements, comme evenements.json. `avant` : l'analyse précédente, pour les rapports d'écran bleu lus ce jour-là avec une autorisation.
pub fn analyser(j: &dyn Source, savoir: &Savoir, pilotes: &dyn ecrans_bleus::Pilotes, avant: &Value) -> Rendu<Value> {
    let maintenant = dates::ici();
    let mut groupes: Vec<Value> = vec![];
    let mut ou: HashMap<String, usize> = HashMap::new();
    let mut total = 0;
    j.parcourir(&Filtre { journaux: &["System", "Application"], niveaux: &[1, 2, 3], jours: 30, ..Default::default() }, MAXIMUM, false, &mut |m, texte| {
        total += 1;
        let connu = savoir.connu(&m.source, m.id);
        let s = sujet(&m, connu);
        let cle = match connu {
            Some(c) => format!("{} {} {s}", liste(&c["Source"]).first().map(|x| mot(x)).unwrap_or_default(), liste(&c["Id"]).first().map(|x| mot(x)).unwrap_or_default()).trim().to_string(),
            None => format!("{} {}", m.source, m.id),
        };
        let n = *ou.entry(cle.to_lowercase()).or_insert_with(|| {
            let mut t = texte();
            // Le programme qui l'a écrit n'est plus installé : il reste ses valeurs.
            if t.is_empty() {
                t = m.valeurs.iter().filter(|v| !v.trim().is_empty()).cloned().collect::<Vec<_>>().join("\n");
            }
            if t.chars().count() > 1500 {
                t = t.chars().take(1500).collect::<String>() + "...";
            }
            groupes.push(json!({ "Cle": cle, "Source": m.source, "Id": m.id, "Niveau": m.niveau, "Sujet": s, "Jour": 0, "Semaine": 0, "Mois": 0, "Dates": [], "Message": t }));
            groupes.len() - 1
        });
        let g = &mut groupes[n];
        let age = maintenant - m.date;
        for (quoi, jours) in [("Mois", i64::MAX / JOUR), ("Semaine", 7), ("Jour", 1)] {
            if age <= jours * JOUR {
                g[quoi] = json!(g[quoi].as_i64().unwrap_or(0) + 1);
            }
        }
        if let Some(d) = g["Dates"].as_array_mut().filter(|d| d.len() < 12) {
            d.push(json!(dates::iso(m.date)));
        }
    })?;
    let mut depuis = Value::Null;
    j.parcourir(&Filtre { journaux: &["System"], ..Default::default() }, 1, true, &mut |m, _| depuis = json!(dates::iso(m.date)))?;
    let p = plantages(j)?;
    Ok(json!({
        "Date": dates::iso(maintenant),
        "Depuis": depuis,
        "Total": total,
        "Complet": total < MAXIMUM,
        "Plantages": p.iter().map(en_json).collect::<Vec<_>>(),
        "Bleus": ecrans_bleus::lire(j, savoir, pilotes, &p, &avant["Bleus"]),
        "Changements": ecrans_bleus::nouveaux_pilotes(j),
        "Groupes": groupes,
    }))
}
/// Lit le journal de ce PC. Rien n'est écrit : c'est la fenêtre qui garde le résultat.
pub fn analyser_ce_pc(d: &Dossier) -> Rendu<Value> {
    let avant = lire_json(&d.donnee(FICHIER)).unwrap_or(Value::Null);
    analyser(&Windows, &Savoir::lire(d), &ecrans_bleus::CePc::default(), &avant)
}

/// Les plantages comptés sur tout le journal. Sert aussi à l'onglet Conseils.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stabilite {
    pub dernier: Option<i64>,
    pub depuis: i64,
    pub jours: i64,
    /// Aucun plantage depuis deux semaines.
    pub stable: bool,
    /// Le dernier est plus récent. Ni l'un ni l'autre : aucun plantage, mais le journal est trop court pour le dire.
    pub instable: bool,
    pub bleus: i64,
    pub arrets: i64,
    pub materiels: i64,
    pub pilotes: i64,
}
pub fn stabilite(a: &Value) -> Stabilite {
    let l = liste(&a["Plantages"]);
    let date = |v: &Value| v.as_str().and_then(dates::lire);
    let dernier = l.first().and_then(|p| date(&p["Date"]));
    let depuis = date(&a["Depuis"]).unwrap_or_else(dates::ici);
    let jours = (dates::ici() - dernier.unwrap_or(depuis)).div_euclid(JOUR);
    let genre = |p: &Value, g: &str| p["Type"] == g;
    let somme = |g: &str| l.iter().map(|p| if genre(p, g) { &p["Nombre"] } else { &p[g] }.as_i64().unwrap_or(0)).sum();
    Stabilite {
        dernier,
        depuis,
        jours,
        stable: jours >= 14,
        instable: dernier.is_some() && jours < 14,
        bleus: l.iter().filter(|p| genre(p, "EcranBleu")).count() as i64,
        arrets: l.iter().filter(|p| genre(p, "Arret") || genre(p, "Bouton")).count() as i64,
        materiels: somme("Materiel"),
        pilotes: somme("Pilote"),
    }
}

// ----------------------------------------------------------------- Expliquer ------

pub fn fois(n: i64) -> String {
    if n > 1 { tf("%1 fois", &[&n]) } else { crate::langue::t("Une fois") }
}
pub fn texte_code(s: &Savoir, code: &str) -> String {
    let c = s.code(code);
    if c.is_object() {
        tf("Code %1 (%2). Piste : %3.", &[&code, &mot(&c["Nom"]), &dit(&mot(&c["Texte"]))])
    } else if !code.is_empty() {
        tf("Code %1.", &[&code])
    } else {
        String::new()
    }
}
/// Ce que veut dire un groupe de messages, et s'il faut s'en occuper.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Explication {
    pub gravite: String,
    pub nom: String,
    pub texte: String,
    pub faire: String,
    pub recherche: String,
    pub avec_arret: bool,
}
/// `periode` : Jour, Semaine ou Mois.
pub fn expliquer(s: &Savoir, g: &Value, periode: &str) -> Explication {
    let (source, id, sujet, message) = (mot(&g["Source"]), mot(&g["Id"]), mot(&g["Sujet"]), mot(&g["Message"]));
    let nombre = g[periode].as_i64().unwrap_or(0);
    let recherche = format!("{source} event id {id}");
    let Some(c) = s.connu(&source, id.parse().unwrap_or(0)) else {
        // Inconnu : le message de Windows sert d'explication.
        let mut phrase = message.lines().find(|l| !l.trim().is_empty()).unwrap_or("").to_string();
        if phrase.chars().count() > 170 {
            phrase = phrase.chars().take(170).collect::<String>().trim_end().to_string() + "...";
        }
        let gravite = match g["Niveau"].as_i64() {
            Some(1) => "Grave",
            Some(2) if nombre >= 3 => "Surveiller",
            _ => "Normal",
        };
        return Explication { gravite: gravite.into(), nom: source, texte: phrase, recherche, ..Default::default() };
    };
    let mut e = Explication { gravite: mot(&c["Gravite"]), nom: dit(&mot(&c["Nom"])).replace("{0}", &if sujet.is_empty() { crate::langue::t("inconnu") } else { sujet.clone() }), texte: dit(&mot(&c["Texte"])), faire: dit(&mot(&c["Faire"])), recherche, avec_arret: c["AvecArret"] == true };
    if c["Souvent"].as_i64().is_some_and(|n| nombre < n) {
        e.gravite = "Normal".into();
    }
    if c["Nom"] == "Écran bleu" {
        let code = code_erreur(&hexas(&message).into_iter().find(|h| h.len() >= 10).unwrap_or_default());
        if !code.is_empty() {
            e.texte = format!("{} {}", e.texte, texte_code(s, &code));
            e.recherche = format!("{code} {} Windows 11", mot(&s.code(&code)["Nom"])).replace("  ", " ");
        }
    } else if source == "Application Error" {
        // Le nom du programme et le code de l'erreur suffisent, sans le chemin des fichiers.
        let code = hexas(&message).into_iter().find(|h| h.len() >= 10 && h[2..].starts_with(['c', 'C'])).map(|h| h[..10].to_string()).unwrap_or_default();
        e.recherche = format!("{sujet} crash {code}").trim().into();
    } else if !sujet.is_empty() {
        e.recherche = format!("{sujet} event id {id}");
    }
    e
}
/// Les groupes de cette période, avec leur explication, sans ce que Windows note deux fois ; les plus fréquents d'abord, puis les plus récents.
pub fn trier<'a>(s: &Savoir, a: &'a Value, periode: &str) -> Vec<(&'a Value, Explication)> {
    let mut v: Vec<(&Value, Explication)> = liste(&a["Groupes"]).into_iter().filter(|g| g[periode].as_i64().unwrap_or(0) > 0).map(|g| (g, expliquer(s, g, periode))).collect();
    let arret = v.iter().any(|(g, _)| g["Source"] == NOYAU && g["Id"] == 41);
    let plantes: Vec<Value> = v.iter().filter(|(g, _)| g["Source"] == "Application Error").map(|(g, _)| g["Sujet"].clone()).collect();
    v.retain(|(g, e)| !(arret && e.avec_arret) && !(g["Source"] == ".NET Runtime" && plantes.contains(&g["Sujet"])));
    v.sort_by_key(|(g, _)| std::cmp::Reverse((g[periode].as_i64(), mot(&g["Dates"][0]))));
    v
}
/// Une adresse de recherche : `EscapeDataString` de .NET.
pub fn chercher(quoi: &str) -> String {
    let mut r = String::from("https://www.google.com/search?q=");
    for o in quoi.bytes() {
        match o {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => r.push(o as char),
            _ => r += &format!("%{o:02X}"),
        }
    }
    r
}

/// Le dossier d'Opti Monor à côté du projet, pour lire ses vrais catalogues pendant les essais.
#[cfg(test)]
pub fn dossier_essai() -> Dossier {
    let ici = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    Dossier::trouver(ici).unwrap_or_else(|| Dossier(ici.with_file_name("donnees").join("fr")))
}
#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::ecrans_bleus::essais::FauxPc;

    pub struct Faux(pub Vec<Message>);
    impl Source for Faux {
        fn parcourir(&self, f: &Filtre, maximum: usize, ancien: bool, vu: &mut dyn FnMut(Message, &dyn Fn() -> String)) -> Rendu<()> {
            let n = dates::ici();
            let mut v: Vec<&Message> = self.0.iter().filter(|m| (f.source.is_empty() || f.source == m.source) && (f.numeros.is_empty() || f.numeros.contains(&m.id)) && (f.niveaux.is_empty() || f.niveaux.contains(&m.niveau)) && (f.jours == 0 || n - m.date <= f.jours * JOUR)).collect();
            v.sort_by_key(|m| if ancien { m.date } else { -m.date });
            v.into_iter().take(maximum).for_each(|m| vu(m.clone(), &|| m.valeurs.last().filter(|v| v.starts_with('§')).map(|v| v[2..].to_string()).unwrap_or_default()));
            Ok(())
        }
    }
    pub fn savoir() -> Savoir {
        Savoir::lire(&dossier_essai())
    }
    pub fn message(source: &str, id: u32, niveau: u8, date: i64, valeurs: &[&str]) -> Message {
        Message { source: source.into(), id, niveau, date, valeurs: valeurs.iter().map(|v| v.to_string()).collect() }
    }
    fn faux() -> Vec<Message> {
        let n = dates::ici();
        let m = |source: &str, id, niveau, heures: f64, valeurs: &[&str]| message(source, id, niveau, n - (heures * 3600.0) as i64, valeurs);
        let midi = (n - (dates::ce_matin() - 21 * JOUR + JOUR / 2)) as f64 / 3600.0;
        let dcom = "Microsoft-Windows-DistributedCOM";
        let zeros = |code: &'static str, bouton: &'static str| [code, "0", "0", "0", "0", "0", bouton];
        vec![
            m(dcom, 10016, 3, 1.0, &[]),
            m(dcom, 10016, 3, 72.0, &[]),
            m(dcom, 10010, 2, 480.0, &[]),
            m("Application Error", 1000, 2, 2.0, &["jeu.exe", "1", "x", "moteur.dll", "§Nom : jeu.exe\nCode : 0xc0000005\nChemin : C:\\Users\\Moi\\jeu.exe"]),
            m("Application Error", 1000, 2, 3.0, &["svchost.exe", "1", "x", "service.dll"]),
            m(".NET Runtime", 1026, 2, 2.0, &["Application : jeu.exe\r\nVersion : 4"]),
            m(".NET Runtime", 1026, 2, 5.0, &["Application : outil.exe\r\nVersion : 4"]),
            m(NOYAU, 41, 1, 30.0, &zeros("159", "0")),
            m("EventLog", 6008, 2, 30.0, &[]),
            m(RAPPORT, 1001, 2, 29.9, &["0x0000009f (0x0000000000000003, 0x1)", "", "§Erreur : 0x0000009f (0x0000000000000003)."]),
            m(NOYAU, 41, 1, 200.0, &zeros("0", "134422842128823187")),
            m(NOYAU, 41, 1, 900.0, &zeros("0", "0")),
            m(MATERIEL, 19, 3, midi, &[]),
            m(MATERIEL, 18, 2, midi + 0.1, &[]),
            m(MATERIEL, 17, 3, 1.0, &[]),
            m("Service Control Manager", 7034, 2, 10.0, &["Truc", "1"]),
            m("Service Control Manager", 7031, 2, 100.0, &["Truc", "2"]),
            m("Service Control Manager", 7034, 2, 300.0, &["Truc", "3"]),
            m("Logiciel X", 5, 2, 1.0, &["§Impossible d'ouvrir le port.\nDétails"]),
            m("Logiciel X", 5, 2, 2.0, &["§Impossible d'ouvrir le port.\nDétails"]),
            m("Logiciel X", 5, 2, 3.0, &["§Impossible d'ouvrir le port.\nDétails"]),
            m("Logiciel Y", 7, 3, 1.0, &["valeur", "", "autre"]),
            m("EventLog", 6005, 4, 2000.0, &[]),
        ]
    }
    fn dire(v: &[Plantage]) -> String {
        let plus = |n: &str, x: i64| if x > 0 { format!(" {n} {x}") } else { String::new() };
        v.iter().map(|p| format!("{} {}{}{} x{}", p.genre, p.code, plus("materiel", p.materiel), plus("pilote", p.pilote), p.nombre)).collect::<Vec<_>>().join(", ")
    }

    #[test]
    fn codes_et_sujets() {
        assert_eq!(["159", "0x0000009f (0x3)", "0x1000007e", "0", "", "0x00000124", "0xc000021a"].map(code_erreur), ["0x9F", "0x9F", "0x7E", "", "", "0x124", "0xC000021A"]);
        let s = savoir();
        let sujet_de = |source: &str, id, texte: &str| sujet(&message(source, id, 2, 0, &[texte]), s.connu(source, id));
        assert_eq!(sujet_de(".NET Runtime", 1026, "Anwendung: spiel.exe\r\nFrameworkversion: v4"), "spiel.exe");
        assert_eq!(sujet_de(".NET Runtime", 1026, "Application : jeu.exe\r\nVersion : 4"), "jeu.exe");
        assert_eq!(sujet_de("MsiInstaller", 11708, "Produkt: Mein Programm -- Installation fehlgeschlagen."), "Mein Programm");
        assert_eq!(sujet_de("MsiInstaller", 11708, "Produit : Mon appli -- Échec."), "Mon appli");
        assert_eq!([140, 130, 55, 211].map(|i| mot(&s.connu("Microsoft-Windows-Ntfs", i).unwrap()["Gravite"])), ["Surveiller", "Normal", "Grave", "Grave"]);
        assert_eq!(chercher("Truc & Cie é"), "https://www.google.com/search?q=Truc%20%26%20Cie%20%C3%A9");
    }
    #[test]
    fn catalogue() {
        let s = savoir();
        let e = liste(&s.evenements["Evenements"]);
        assert!(e.len() > 30 && s.evenements["Codes"].as_object().unwrap().len() > 30);
        for c in &e {
            assert!(["Grave", "Surveiller", "Normal"].contains(&c["Gravite"].as_str().unwrap()) && c["Texte"].is_string() && !liste(&c["Source"]).is_empty(), "{c}");
            // Les deux seuls motifs que `extraire` sait lire.
            assert!(c["Motif"].is_null() || [r"^[^:\r\n]+:\s*(.+?)\s*(?:[\r\n]|$)", r"^[^:\r\n]+:\s*(.+?)\s+--"].contains(&c["Motif"].as_str().unwrap()), "{c}");
        }
        let genres = &s.bleus["Genres"];
        for g in liste(&s.bleus["Pilotes"]).into_iter().chain(s.evenements["Codes"].as_object().unwrap().values()).map(|x| mot(&x["Genre"])).filter(|g| !g.is_empty()) {
            assert!(!liste(&genres[&g]).is_empty(), "le genre {g} n'a pas de conseils");
        }
        let codes = s.evenements["Codes"].as_object().unwrap().values().flat_map(|c| liste(&c["Faire"]));
        for x in genres.as_object().unwrap().values().flat_map(liste).chain(codes) {
            assert!(x["Onglet"].is_null() || crate::etat::Page::de(&mot(&x["Onglet"])).is_some(), "{x}");
        }
    }
    #[test]
    fn analyse() {
        crate::langue::forcer(None);
        let (s, pc) = (savoir(), FauxPc { dossier: "Z:\\rien".into(), marque: 1 });
        let messages = faux();
        let depuis = dates::iso(messages.last().unwrap().date);
        let a = analyser(&Faux(messages), &s, &pc, &Value::Null).unwrap();
        let g = |cle: &str| liste(&a["Groupes"]).into_iter().find(|g| g["Cle"] == cle).map(|g| format!("{} {} {}", g["Jour"], g["Semaine"], g["Mois"])).unwrap_or_default();
        assert_eq!((g("Microsoft-Windows-DistributedCOM"), g("Service Control Manager 7031 Truc")), ("1 2 3".into(), "1 2 3".into()), "même explication, un seul groupe");
        let mut v: Vec<String> = liste(&a["Groupes"]).into_iter().filter(|g| g["Source"] == "Application Error").map(|g| mot(&g["Sujet"])).collect();
        v.sort();
        assert_eq!(v, ["jeu.exe", "svchost.exe (service.dll)"]);
        assert_eq!(dire(&plantages(&Faux(faux())).unwrap()), "EcranBleu 0x9F x1, Bouton  x1, Materiel  x2, Arret  x1");
        assert_eq!(a["Depuis"], depuis);
        assert_eq!(mot(&liste(&a["Groupes"]).into_iter().find(|g| g["Source"] == "Logiciel Y").unwrap()["Message"]), "valeur\nautre", "plus de texte : ses valeurs");
        // Ce qui est montré : rien deux fois, les plus fréquents d'abord.
        let noms = |periode: &str, gravite: &str| trier(&s, &a, periode).into_iter().filter(|x| x.1.gravite == gravite).map(|x| x.1.nom).collect::<Vec<_>>().join(", ");
        assert_eq!(noms("Semaine", "Grave"), "Écran bleu, Arrêt brutal du PC");
        assert_eq!(noms("Semaine", "Surveiller"), "Logiciel X, Erreur PCI Express corrigée, jeu.exe a planté, svchost.exe (service.dll) a planté, outil.exe a planté (.NET)");
        assert!(noms("Semaine", "Normal").contains("Le service Truc s'est arrêté tout seul") && noms("Mois", "Surveiller").contains("Le service Truc"));
        let e = |source: &str| trier(&s, &a, "Semaine").into_iter().find(|x| x.0["Source"] == source).unwrap().1;
        assert_eq!((e("Application Error").recherche.as_str(), e("Logiciel X").recherche.as_str()), ("jeu.exe crash 0xc0000005", "Logiciel X event id 5"));
        assert_eq!(e("Logiciel X").texte, "Impossible d'ouvrir le port.");
        assert!(e(RAPPORT).texte.ends_with("Code 0x9F (DRIVER_POWER_STATE_FAILURE). Piste : un pilote resté bloqué pendant une mise en veille, un réveil ou un arrêt."));
        assert_eq!(e(RAPPORT).recherche, "0x9F DRIVER_POWER_STATE_FAILURE Windows 11");
    }
    #[test]
    fn plantages_relies() {
        let n = dates::ici();
        let m = |source: &str, id, niveau, heures: f64, valeurs: &[&str]| message(source, id, niveau, n - (heures * 3600.0) as i64, valeurs);
        let z = |code: &'static str| [code, "0", "0", "0", "0", "0", "0"];
        let j = Faux(faux().into_iter().filter(|m| m.id != 41 || m.valeur(0) != "159").collect());
        assert!(dire(&plantages(&j).unwrap()).starts_with("EcranBleu 0x9F x1"), "écran bleu noté une seule fois par Windows");
        let j = Faux(vec![m(NOYAU, 41, 1, 5.0, &z("209")), m(RAPPORT, 1001, 2, 4.99, &["0x000000d1 (0x1)"]), m(NOYAU, 41, 1, 4.85, &z("159")), m(RAPPORT, 1001, 2, 4.84, &["0x0000009f (0x3)"])]);
        let p = plantages(&j).unwrap();
        assert_eq!(dire(&p), "EcranBleu 0x9F x1, EcranBleu 0xD1 x1", "à 9 minutes : deux, pas trois");
        assert_eq!(p[0].parametres, ["0x3"]);
        let j = Faux(vec![m(NOYAU, 41, 1, 5.0, &z("292")), m(RAPPORT, 1001, 2, 4.99, &["0x00000124 (0x0)"]), m(MATERIEL, 18, 2, 4.98, &[]), m("Display", 4101, 3, 5.05, &[]), m(MATERIEL, 19, 3, 90.0, &[])]);
        let p = plantages(&j).unwrap();
        assert_eq!(dire(&p), "EcranBleu 0x124 materiel 1 pilote 1 x1, Materiel  x1", "autour d'un écran bleu : le même plantage");
        let s = stabilite(&json!({ "Plantages": p.iter().map(en_json).collect::<Vec<_>>(), "Depuis": dates::iso(n - 60 * JOUR) }));
        assert_eq!((s.materiels, s.pilotes, s.bleus, s.jours, s.instable), (2, 1, 1, 0, true));
        let mut v: Vec<Message> = (1..=600).map(|i| m(MATERIEL, 17, 3, i as f64 / 10.0, &[])).collect();
        v.push(m(MATERIEL, 19, 3, 200.0, &[]));
        assert_eq!(dire(&plantages(&Faux(v)).unwrap()), "Materiel  x1", "une vraie erreur derrière 600 messages sans conséquence");
        let s = |jours: i64| stabilite(&json!({ "Plantages": [], "Depuis": dates::iso(n - jours * JOUR) }));
        assert_eq!((s(5).stable, s(5).instable, s(20).stable), (false, false, true), "journal trop court : ni stable, ni en panne");
    }
    /// Le journal de ce PC, en vrai : lecture seule.
    #[test]
    fn ce_pc() {
        let mut dates_ = vec![];
        let mut sans = 0;
        let f = Filtre { journaux: &["System", "Application"], niveaux: &[1, 2, 3], jours: 30, ..Default::default() };
        Windows.parcourir(&f, 300, false, &mut |m, texte| {
            dates_.push(m.date);
            sans += texte().is_empty() as i32;
            assert!(!m.source.is_empty() && (1..=3).contains(&m.niveau));
        }).unwrap();
        // Au démarrage du PC, Windows note parfois un message avec quelques secondes de retard.
        println!("{:?}", dates_.windows(2).filter(|d| d[0] < d[1]).map(|d| d[1] - d[0]).collect::<Vec<_>>());
        assert!(dates_.windows(2).filter(|d| d[0] < d[1] - 60).count() <= dates_.len() / 20, "du plus récent au plus ancien, les deux journaux ensemble");
        assert!(dates_.is_empty() || (sans as usize) < dates_.len(), "les textes de Windows se lisent");
        assert!(Windows.lire(&Filtre { journaux: &["Rien/Du tout"], ..Default::default() }, 5).unwrap().is_empty(), "un journal absent n'est pas une panne");
        let debut = std::time::Instant::now();
        let a = analyser_ce_pc(&dossier_essai()).unwrap();
        println!("{} messages, {} groupes, {} plantages en {:?}", a["Total"], liste(&a["Groupes"]).len(), liste(&a["Plantages"]).len(), debut.elapsed());
        assert!(a["Depuis"].is_string());
    }
}
