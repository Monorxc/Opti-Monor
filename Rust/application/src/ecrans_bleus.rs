//! Écrans bleus : lit les rapports gardés par Windows et cherche le pilote en cause, comme WhoCrashed. Même méthode qu'EcransBleus.ps1.
//! Un petit rapport contient un en-tête de 8 Ko (code, date), la pile de ce qui tournait et la liste des pilotes chargés : les adresses de la pile disent quels pilotes travaillaient à ce moment-là.
//! Lecture seule, et rien n'est envoyé.
use crate::dates::{self, JOUR};
use crate::donnees::{liste, mot, vrai, Value};
use crate::journal::{code_erreur, Filtre, Message, Plantage, Savoir, Source};
use crate::langue::{lire as dit, t, tf};
use crate::materiel_pc::EtatPc;
use crate::pc;
use serde_json::json;
use std::cell::OnceCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Une pile de Windows ne dépasse pas ça : plus grand, c'est un rapport abîmé.
const PILE_MAX: usize = 0x10000;
/// Le paramètre qui donne l'adresse du code fautif. Les autres sont l'adresse visée : son propriétaire est la victime. Aucun pour 0xBE.
const FAUTIF: &[(&str, usize)] = &[("0xA", 3), ("0xD1", 3), ("0x50", 2), ("0x1E", 1), ("0x3B", 1), ("0x7E", 1), ("0x8E", 1), ("0xBE", 4)];
const CLASSES: &[(&str, &str)] = &[
    ("4d36e968-e325-11ce-bfc1-08002be10318", "carte graphique"),
    ("4d36e96c-e325-11ce-bfc1-08002be10318", "son"),
    ("4d36e972-e325-11ce-bfc1-08002be10318", "réseau"),
    ("e0cbf06c-cd8b-4647-bb8a-263b43f0f974", "Bluetooth"),
    ("4d36e97d-e325-11ce-bfc1-08002be10318", "carte mère"),
    ("d94ee5d8-d189-4994-83d2-f68d7d41b0e6", "carte mère"),
    ("36fc9e60-c465-11cf-8056-444553540000", "USB"),
    ("745a17a0-74d3-11d0-b6fe-00a0c90f57da", "clavier, souris ou manette"),
    ("4d36e96b-e325-11ce-bfc1-08002be10318", "clavier, souris ou manette"),
    ("4d36e96f-e325-11ce-bfc1-08002be10318", "clavier, souris ou manette"),
    ("4d36e97b-e325-11ce-bfc1-08002be10318", "disques"),
    ("4d36e96a-e325-11ce-bfc1-08002be10318", "disques"),
];

// ------------------------------------------------------------- Les motifs ------

/// Un motif du catalogue tombe au début du nom : lettres, `\.`, `\d`, `\w`, `[a-z]`, et `+` derrière l'un d'eux.
pub fn motif(m: &str, nom: &str) -> bool {
    fn suite(m: &[char], s: &[char]) -> bool {
        let Some(&c) = m.first() else { return true };
        let long = match c {
            '\\' => 2,
            '[' => m.iter().position(|x| *x == ']').map_or(m.len(), |i| i + 1),
            _ => 1,
        };
        let (un, reste) = m.split_at(long.min(m.len()));
        let va = |x: char| match un {
            ['\\', 'd'] => x.is_ascii_digit(),
            ['\\', 'w'] => x.is_alphanumeric() || x == '_',
            ['\\', y] => x == *y,
            ['[', de, '-', a, ']'] => (*de..=*a).contains(&x),
            ['[', v @ .., ']'] => v.contains(&x),
            _ => x == c,
        };
        if reste.first() == Some(&'+') {
            let n = s.iter().take_while(|x| va(**x)).count();
            return (1..=n).rev().any(|n| suite(&reste[1..], &s[n..]));
        }
        s.first().is_some_and(|x| va(*x)) && suite(reste, &s[1..])
    }
    let s: Vec<char> = nom.to_lowercase().chars().collect();
    m.to_lowercase().split('|').any(|m| suite(&m.chars().collect::<Vec<_>>(), &s))
}
fn pilote_connu<'a>(s: &'a Savoir, fichier: &str) -> Option<&'a Value> {
    liste(&s.bleus["Pilotes"]).into_iter().find(|p| motif(&mot(&p["Motif"]), fichier))
}

// ------------------------------------------------------- Les pilotes de ce PC ------

/// Le fichier d'un pilote tel qu'il est aujourd'hui sur le disque.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Infos {
    pub chemin: String,
    pub editeur: String,
    pub description: String,
    pub version: String,
    /// Sa date de fabrication, écrite dans le fichier : différente de celle du rapport, le pilote a été remplacé depuis.
    pub marque: u32,
}
/// Où sont les rapports et les pilotes : ce PC, ou de faux pour un essai.
pub trait Pilotes {
    fn rapports(&self) -> PathBuf;
    fn infos(&self, fichier: &str) -> Option<Infos>;
}
/// Les chemins viennent des services de Windows, lus une seule fois.
#[derive(Default)]
pub struct CePc(OnceCell<HashMap<String, String>>);
impl Pilotes for CePc {
    fn rapports(&self) -> PathBuf {
        let d = pc::etendre(&pc::lire_texte("HKLM:\\SYSTEM\\CurrentControlSet\\Control\\CrashControl", "MinidumpDir"));
        if d.is_empty() { Path::new(&pc::etendre("%SystemRoot%")).join("Minidump") } else { d.into() }
    }
    fn infos(&self, fichier: &str) -> Option<Infos> {
        const S: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Services";
        let racine = pc::etendre("%SystemRoot%");
        let chemins = self.0.get_or_init(|| {
            let mut v = HashMap::new();
            for s in pc::cles(S) {
                let c = pc::etendre(&pc::lire_texte(&format!("{S}\\{s}"), "ImagePath"));
                let c = c.strip_prefix("\\??\\").unwrap_or(&c);
                let bas = c.to_lowercase();
                let c = if bas.trim_start_matches('\\').starts_with("systemroot\\") {
                    format!("{racine}\\{}", &c.trim_start_matches('\\')[11..])
                } else if bas.starts_with("system32\\") {
                    format!("{racine}\\System32\\{}", &c[9..])
                } else {
                    c.to_string()
                };
                if bas.ends_with(".sys") {
                    v.insert(nom_seul(&bas).to_string(), c);
                }
            }
            v
        });
        let chemin = chemins.get(&fichier.to_lowercase()).cloned().into_iter().chain([format!("{racine}\\System32\\drivers\\{fichier}"), format!("{racine}\\System32\\{fichier}")]).find(|c| Path::new(c).is_file())?;
        let f = Path::new(&chemin);
        let fiche = |quoi: &str| crate::systeme::fiche_fichier(f, quoi).unwrap_or_default().trim().to_string();
        Some(Infos {
            editeur: fiche("CompanyName"),
            description: fiche("FileDescription"),
            version: crate::systeme::version_fichier(f).unwrap_or_default().map(|n| n.to_string()).join("."),
            marque: fabrique(f).unwrap_or(0),
            chemin,
        })
    }
}
fn fabrique(f: &Path) -> Option<u32> {
    use std::io::Read;
    let mut o = vec![];
    std::fs::File::open(f).ok()?.take(4096).read_to_end(&mut o).ok()?;
    let debut = u32_a(&o, 0x3c)? as usize;
    u32_a(&o, debut + 8)
}
fn nom_seul(c: &str) -> &str {
    c.rsplit('\\').next().unwrap_or(c)
}
fn u32_a(o: &[u8], p: usize) -> Option<u32> {
    Some(u32::from_le_bytes(o.get(p..p.checked_add(4)?)?.try_into().ok()?))
}
fn u64_a(o: &[u8], p: usize) -> Option<u64> {
    Some(u64::from_le_bytes(o.get(p..p.checked_add(8)?)?.try_into().ok()?))
}

// ------------------------------------------------------------ Un rapport ------

/// Un pilote rencontré dans un rapport. `preuve` : Windows, Adresse, Appareil, Pile ou Microsoft.
#[derive(Clone, Debug, PartialEq)]
struct Vu {
    fichier: String,
    preuve: &'static str,
    marque: u32,
}
/// `lu` : la liste des pilotes a pu être lue ; sinon il n'y a que le code et la date (rapport complet, ou format inconnu).
#[derive(Clone, Debug, Default)]
struct Rapport {
    fichier: String,
    lu: bool,
    code: String,
    parametres: Vec<String>,
    date: i64,
    /// Depuis combien de secondes le PC tournait.
    allume: i64,
    /// Du plus probant au moins probant.
    vus: Vec<Vu>,
    pris: bool,
}
/// `ecrit` : la date du fichier, si celle du rapport est abîmée. `None` : ce n'est pas un rapport.
fn rapport(o: &[u8], ecrit: i64, s: &Savoir) -> Option<Rapport> {
    if o.len() < 0x2000 || !o.starts_with(b"PAGEDU64") {
        return None;
    }
    let p: Vec<u64> = (0..4).filter_map(|i| u64_a(o, 0x40 + 8 * i)).collect();
    let mut r = Rapport {
        code: code_erreur(&format!("0x{:08x}", u32_a(o, 0x38)?)),
        parametres: p.iter().map(|x| format!("0x{x:x}")).collect(),
        date: dates::de_windows(u64_a(o, 0xfa8)?).unwrap_or(ecrit),
        allume: (u64_a(o, 0x1030)? / 10_000_000) as i64,
        ..Default::default()
    };
    if u32_a(o, 0xf98) == Some(4) && o.len() >= 0x2080 {
        if let Some(v) = pilotes_vus(o, &r.code, &p, s) {
            (r.vus, r.lu) = (v, true);
        }
    }
    Some(r)
}
/// `None` : rapport coupé ou format inconnu.
fn pilotes_vus(o: &[u8], code: &str, p: &[u64], s: &Savoir) -> Option<Vec<Vu>> {
    struct Module {
        nom: String,
        base: u64,
        fin: u64,
        marque: u32,
    }
    let u32_ = |p: usize| u32_a(o, p);
    let place = |p: usize| u32_a(o, p).map(|x| x as usize);
    let texte = |p: usize| {
        let n = place(p)?;
        let lettres: Vec<u16> = o.get(p + 4..p + 4 + 2 * n).filter(|_| (1..=260).contains(&n))?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(nom_seul(String::from_utf16_lossy(&lettres).trim_matches('\0')).to_string())
    };
    let debut = place(0x2030)?;
    let mut modules = vec![];
    for i in 0..place(0x2034)? {
        let l = debut + 0x90 * i;
        let base = u64_a(o, l + 0x38)?;
        modules.push(Module { nom: texte(place(l)?)?, base, fin: base.saturating_add(u32_(l + 0x48)? as u64), marque: u32_(l + 0x88)? });
    }
    let trouver = |a: u64| modules.iter().find(|m| a >= m.base && a < m.fin);
    let mut vus: Vec<Vu> = vec![];
    let mut noter = |m: Option<&Module>, preuve| {
        if let Some(m) = m.filter(|m| !vus.iter().any(|v| v.fichier.eq_ignore_ascii_case(&m.nom))) {
            vus.push(Vu { fichier: m.nom.clone(), preuve, marque: m.marque });
        }
    };
    // 1. Celui que Windows désigne lui-même.
    let designe = place(0x2040)?;
    if designe > 0 {
        let nom = texte(designe)?;
        noter(modules.iter().find(|m| m.nom.eq_ignore_ascii_case(&nom)), "Windows");
    }
    // 2. L'adresse du code fautif : elle est dans les paramètres de beaucoup de codes. Pour ceux de la mémoire, c'est ce qui a été abîmé.
    let memoire = s.code(code)["Genre"] == "Memoire";
    let adresses = match FAUTIF.iter().find(|f| f.0 == code) {
        Some((_, n)) => p.get(*n).copied().into_iter().collect(),
        None if memoire => vec![],
        None => p.to_vec(),
    };
    for a in adresses.into_iter().filter(|a| *a > 0) {
        noter(trouver(a), "Adresse");
    }
    // 3. 0x9F : la demande de veille restée sans réponse mène à l'appareil, donc à son pilote.
    if code == "0x9F" && p[0] == 3 {
        let mut blocs = vec![];
        for i in 0..place(0x207c)? {
            let l = place(0x2078)? + 16 * i;
            blocs.push((u64_a(o, l)?, place(l + 8)?, u32_(l + 12)? as u64));
        }
        let lire = |a: u64| blocs.iter().find(|b| a >= b.0 && a - b.0 + 8 <= b.2).map_or(Some(0), |b| u64_a(o, b.1 + (a - b.0) as usize));
        let etape = lire(p[3].wrapping_add(0xb8))?;
        for appareil in [if etape > 0 { lire(etape.wrapping_add(0x28))? } else { 0 }, p[1]] {
            let pilote = if appareil > 0 { lire(appareil.wrapping_add(8))? } else { 0 };
            if pilote > 0 {
                noter(trouver(lire(pilote.wrapping_add(0x18))?), "Appareil");
            }
        }
    }
    // 4. La pile, du plus récent au plus ancien. Sauf si la mémoire est en cause : n'importe quel pilote peut y être tombé.
    if !memoire {
        let pile = place(0x2028)?;
        for i in 0..place(0x202c)?.min(PILE_MAX) / 8 {
            noter(trouver(u64_a(o, pile + 8 * i)?), "Pile");
        }
    }
    Some(vus)
}

/// Le pilote à montrer du doigt, et les autres croisés. Un pilote ajouté passe avant ceux de Windows, qui sont presque toujours appelés par lui. Sauf pour 0x9F : l'appareil resté bloqué est connu, la pile n'a rien à voir.
fn accuser(vus: &[Vu], code: &str, s: &Savoir, pilotes: &dyn Pilotes) -> (Value, Vec<String>) {
    // Processeur ou mémoire : les pilotes n'y sont pour rien.
    if s.code(code)["Genre"] == "Materiel" {
        return (Value::Null, vec![]);
    }
    let complets: Vec<Value> = vus
        .iter()
        .map(|v| {
            let (connu, i) = (pilote_connu(s, &v.fichier), pilotes.infos(&v.fichier));
            let absent = i.is_none();
            let i = i.unwrap_or_default();
            json!({
                "Fichier": v.fichier, "Preuve": v.preuve, "Editeur": i.editeur, "Version": i.version, "Chemin": i.chemin,
                "Nom": connu.map(|c| mot(&c["Nom"])).unwrap_or(if i.description.is_empty() { v.fichier.clone() } else { i.description }),
                "Genre": connu.map_or("Logiciel".into(), |c| mot(&c["Genre"])),
                "Windows": connu.map_or(i.editeur.to_lowercase().starts_with("microsoft"), |c| vrai(&c["Windows"])),
                "Change": i.marque != 0 && v.marque != 0 && i.marque != v.marque,
                "Parti": absent && v.preuve != "Microsoft",
            })
        })
        .collect();
    let ajoute = |p: &&Value| p["Windows"] == false;
    let genre = |p: &&Value| vrai(&p["Genre"]);
    let choix = complets.iter().find(|p| code == "0x9F" && p["Preuve"] == "Appareil" && genre(p)).or(complets.iter().find(ajoute)).or(complets.iter().find(|p| !ajoute(p) && genre(p)));
    let ici = choix.map(|c| c["Fichier"].clone()).unwrap_or_default();
    let autres = complets.iter().filter(ajoute).filter(|p| p["Fichier"] != ici).take(4).map(|p| format!("{} ({})", mot(&p["Nom"]), mot(&p["Fichier"]))).collect();
    (choix.cloned().unwrap_or_default(), autres)
}

// ------------------------------------------------------- Tous les écrans bleus ------

/// « LKD_0xD1_IMAGE_inconnu.sys_x » → « inconnu.sys ».
fn image(s: &str) -> Option<String> {
    s.match_indices("IMAGE_").find_map(|(i, m)| {
        let r = &s[i + m.len()..];
        let r = &r[..r.find(|c: char| !(c.is_alphanumeric() || "_-.".contains(c))).unwrap_or(r.len())];
        let bas = r.to_lowercase();
        let fin = [".sys", ".dll", ".exe"].iter().filter_map(|e| bas.find(e)).filter(|i| *i > 0).min()?;
        r.get(..fin + 4).map(String::from)
    })
}
/// Un écran bleu par ligne, du plus récent au plus ancien. `plantages` vient du journal : le code y reste même quand le rapport a été effacé.
/// État : Lu, EnTete, Efface, Refuse (il faut une autorisation) ou Complet (seulement le gros MEMORY.DMP).
/// `avant` : les écrans bleus de l'analyse précédente. Ce qui a été lu avec une autorisation reste vrai, inutile de la redemander.
pub fn lire(j: &dyn Source, s: &Savoir, pilotes: &dyn Pilotes, plantages: &[Plantage], avant: &Value) -> Vec<Value> {
    let interdit = |e: &std::io::Error| e.kind() == std::io::ErrorKind::PermissionDenied;
    let mut refuse = false;
    let mut rapports = vec![];
    match std::fs::read_dir(pilotes.rapports()) {
        Err(e) => refuse = interdit(&e),
        Ok(v) => {
            let date = |f: &Path| std::fs::metadata(f).and_then(|m| m.modified()).map(dates::de_fichier).unwrap_or(0);
            let mut v: Vec<(i64, PathBuf)> = v.flatten().map(|f| f.path()).filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case("dmp"))).map(|f| (date(&f), f)).collect();
            v.sort_by_key(|f| -f.0);
            for (ecrit, f) in v.into_iter().take(20) {
                let lu = std::fs::File::open(&f).and_then(|x| {
                    use std::io::Read;
                    let mut o = vec![];
                    x.take(32 << 20).read_to_end(&mut o).map(|_| o)
                });
                match lu {
                    Ok(o) => rapports.extend(rapport(&o, ecrit, s).map(|r| Rapport { fichier: f.to_string_lossy().into(), ..r })),
                    Err(e) => refuse |= interdit(&e),
                }
            }
        }
    }
    let deja: Vec<&Value> = if refuse { liste(avant).into_iter().filter(|b| b["Etat"] == "Lu" || b["Etat"] == "EnTete").collect() } else { vec![] };
    let mut reponses = j.lire(&Filtre { journaux: &["Application"], source: "Windows Error Reporting", numeros: &[1001], ..Default::default() }, 1000).unwrap_or_default();
    reponses.retain(|m| m.valeurs.len() > 5 && m.valeur(2) == "BlueScreen");

    // Par le nom, sinon par le code et la date : quand Windows garde aussi un MEMORY.DMP, le journal ne cite que lui.
    let mut tous: Vec<(i64, String, Vec<String>, String, Option<Rapport>)> = vec![];
    for p in plantages.iter().filter(|p| p.genre == "EcranBleu") {
        let nom = nom_seul(&p.fichier).to_string();
        let ou = rapports.iter().position(|r: &Rapport| !r.pris && !nom.is_empty() && nom_seul(&r.fichier).eq_ignore_ascii_case(&nom)).or_else(|| {
            let v = rapports.iter().enumerate().filter(|(_, r)| !r.pris && r.code == p.code && r.date < p.date + 300 && r.date > p.date - JOUR);
            v.max_by_key(|(_, r)| r.date).map(|x| x.0)
        });
        let r = ou.map(|i| {
            rapports[i].pris = true;
            rapports[i].clone()
        });
        tous.push((p.date, p.code.clone(), p.parametres.clone(), p.fichier.clone(), r));
    }
    // Le journal a été vidé, le rapport est resté.
    tous.extend(rapports.into_iter().filter(|r| !r.pris).map(|r| (r.date, r.code.clone(), r.parametres.clone(), r.fichier.clone(), Some(r))));
    tous.sort_by_key(|b| -b.0);
    let mut suivant = i64::MAX;
    let mut v = vec![];
    for (date, code, parametres, fichier, r) in tous.into_iter().take(30) {
        let limite = std::mem::replace(&mut suivant, date - 300);
        if let (None, Some(d)) = (&r, deja.iter().find(|d| d["Date"] == dates::iso(date))) {
            v.push((*d).clone());
            continue;
        }
        let mut vus = r.as_ref().map(|r| r.vus.clone()).unwrap_or_default();
        if vus.is_empty() {
            // Microsoft renvoie parfois le nom du pilote, quand Windows lui a envoyé le rapport : après ce plantage, et avant le suivant.
            let quand = |m: &&Message| m.date >= date - 300 && m.date < date + 2 * JOUR && m.date < limite;
            vus.extend(reponses.iter().filter(quand).filter_map(|m| image(m.valeur(0))).next_back().map(|fichier| Vu { fichier, preuve: "Microsoft", marque: 0 }));
        }
        let (pilote, autres) = accuser(&vus, &code, s, pilotes);
        let etat = match &r {
            Some(r) if r.lu => "Lu",
            Some(_) => "EnTete",
            None if refuse => "Refuse",
            None if fichier.to_uppercase().ends_with("\\MEMORY.DMP") && Path::new(&fichier).exists() => "Complet",
            None => "Efface",
        };
        let r = r.unwrap_or(Rapport { date, parametres, fichier, ..Default::default() });
        v.push(json!({
            "Date": dates::iso(date), "Moment": dates::iso(r.date), "Exact": etat == "Lu" || etat == "EnTete", "Code": code, "Parametres": r.parametres,
            "Fichier": r.fichier, "Etat": etat, "Allume": r.allume, "Pilote": pilote, "Autres": autres,
        }));
    }
    v
}

// ------------------------------------------------- Ce qui a changé sur le PC ------

fn mot_entier(s: &str, m: &str) -> bool {
    let lettre = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    let (s, m) = (s.to_lowercase(), m.to_lowercase());
    s.match_indices(&m).any(|(i, _)| !lettre(s[..i].chars().next_back()) && !lettre(s[i + m.len()..].chars().next()))
}
/// « Advanced Micro Devices, Inc. » → « AMD », « Machin VPN Ltd. » → « Machin VPN ».
pub fn editeur(nom: &str) -> String {
    for m in ["AMD", "NVIDIA", "Intel", "Realtek", "Logitech", "Microsoft", "MediaTek", "Razer", "Corsair", "SteelSeries"] {
        if mot_entier(nom, m) {
            return m.into();
        }
    }
    if nom.to_lowercase().contains("advanced micro") {
        return "AMD".into();
    }
    let forme = |m: &str| {
        let m: String = m.to_lowercase().trim_end_matches(|c: char| !c.is_alphanumeric() && c != '.').into();
        ["inc", "llc", "ltd", "limited", "corp", "corporation", "gmbh", "co", "sa", "sas", "s.a", "s.a.s"].contains(&m.trim_end_matches('.')) || m.strip_prefix("technolog").is_some_and(|x| !x.is_empty())
    };
    let mut garde = vec![];
    for m in nom.split_whitespace() {
        if !garde.is_empty() && forme(m) {
            break;
        }
        garde.push(m);
    }
    garde.join(" ").trim_end_matches(',').trim().into()
}
struct Change {
    date: i64,
    editeur: String,
    classe: Option<&'static str>,
    nom: String,
}
/// Les pilotes changés sur ce PC et les mises à jour de Windows, regroupés par installation. Un pilote revu à chaque démarrage (VPN, disque virtuel) n'est compté qu'à son arrivée, et le premier jour du journal ne compte pas : on ne sait pas ce qu'il y avait avant.
pub fn nouveaux_pilotes(j: &dyn Source) -> Vec<Value> {
    let mut lus = j.lire(&Filtre { journaux: &["Microsoft-Windows-Kernel-PnP/Configuration"], numeros: &[400], ..Default::default() }, 5000).unwrap_or_default();
    lus.sort_by_key(|m| m.date);
    let debut = lus.first().map_or(0, |m| m.date + JOUR);
    let mut connus = std::collections::HashSet::new();
    let mut par_appareil: HashMap<String, String> = HashMap::new();
    let mut changes = vec![];
    for m in &lus {
        // Livré avec Windows.
        if m.valeurs.len() < 12 || !m.valeur(1).to_lowercase().starts_with("oem") || m.valeur(6).eq_ignore_ascii_case("true") {
            continue;
        }
        let paquet = if m.valeur(14).is_empty() { m.valeur(1) } else { m.valeur(14) };
        let nom = paquet.get(..paquet.to_lowercase().find(".inf").unwrap_or(paquet.len())).unwrap_or(paquet);
        let cle = format!("{nom} {}", m.valeur(4)).trim().to_string();
        let avant = par_appareil.insert(m.valeur(0).to_lowercase(), cle.clone());
        let nouveau = connus.insert(cle.to_lowercase()) || avant.is_some_and(|a| !a.eq_ignore_ascii_case(&cle));
        if nouveau && m.date >= debut {
            let c = m.valeur(2).trim_matches(['{', '}']).to_lowercase();
            changes.push(Change { date: m.date, editeur: editeur(m.valeur(5)), classe: CLASSES.iter().find(|x| x.0 == c).map(|x| x.1), nom: cle });
        }
    }
    let maj = Filtre { journaux: &["System"], source: "Microsoft-Windows-WindowsUpdateClient", numeros: &[19], ..Default::default() };
    for m in j.lire(&maj, 300).unwrap_or_default() {
        let titre = m.valeur(0);
        let kb = titre.match_indices("KB").any(|(i, _)| titre[i + 2..].starts_with(|c: char| c.is_ascii_digit()));
        // Sans les définitions de l'antivirus, presque quotidiennes.
        if kb && !["KB2267602", "KB4052623", "KB890830", "Defender"].iter().any(|x| titre.contains(x)) {
            changes.push(Change { date: m.date, editeur: "Windows".into(), classe: None, nom: titre.into() });
        }
    }
    changes.sort_by_key(|c| c.date);
    struct Groupe {
        date: i64,
        fin: i64,
        editeur: String,
        classes: Vec<&'static str>,
        noms: Vec<String>,
    }
    let mut groupes: Vec<Groupe> = vec![];
    for c in changes {
        let i = groupes.iter().rposition(|g| g.editeur == c.editeur && c.date - g.fin < 3600).unwrap_or_else(|| {
            groupes.push(Groupe { date: c.date, fin: c.date, editeur: c.editeur.clone(), classes: vec![], noms: vec![] });
            groupes.len() - 1
        });
        let g = &mut groupes[i];
        g.fin = c.date;
        g.classes.extend(c.classe.filter(|x| !g.classes.contains(x)));
        if !g.noms.contains(&c.nom) {
            g.noms.push(c.nom);
        }
    }
    let n = groupes.len().saturating_sub(60);
    groupes[n..].iter().map(|g| json!({ "Date": dates::iso(g.date), "Editeur": g.editeur, "Classes": g.classes, "Noms": g.noms[..g.noms.len().min(12)] })).collect()
}

// ----------------------------------------------------------------- Montrer ------

/// Un pilote changé plus tôt que ça n'est plus suspect.
pub const JOURS_AVANT: i64 = 7;

pub fn quand(b: &Value, cle: &str) -> i64 {
    dates::lire(&mot(&b[cle])).unwrap_or(0)
}
/// « moins d'une minute », « 12 min », « 28 h », « 3 jours ».
pub fn ecart(secondes: i64) -> String {
    match secondes {
        ..60 => t("moins d'une minute"),
        ..3600 => format!("{} min", secondes / 60),
        ..172_800 => format!("{} h", (secondes as f64 / 3600.0).round_ties_even()),
        _ => tf("%1 jours", &[&(secondes / JOUR)]),
    }
}
/// Ce qui avait changé dans les jours d'avant, du plus proche au plus ancien.
pub fn changes_avant(a: &Value, moment: i64, jours: i64) -> Vec<&Value> {
    let mut v: Vec<&Value> = liste(&a["Changements"]).into_iter().filter(|c| (1..=jours * JOUR).contains(&(moment - quand(c, "Date")))).collect();
    v.sort_by_key(|c| std::cmp::Reverse(quand(c, "Date")));
    v
}
/// « pilotes AMD (carte graphique, son) ».
pub fn dire_change(c: &Value) -> String {
    if c["Editeur"] == "Windows" {
        return t("mise à jour de Windows");
    }
    let classes: Vec<String> = liste(&c["Classes"]).iter().map(|x| dit(&mot(x))).collect();
    tf("pilotes %1%2", &[&mot(&c["Editeur"]), &if classes.is_empty() { String::new() } else { format!(" ({})", classes.join(", ")) }])
}
/// Commence par une espace : à coller derrière une phrase.
pub fn texte_avant(a: &Value, moment: i64, jours: i64) -> String {
    changes_avant(a, moment, jours).first().map(|c| tf(" Changé %1 avant : %2.", &[&ecart(moment - quand(c, "Date")), &dire_change(c)])).unwrap_or_default()
}
fn genre(s: &Savoir, b: &Value) -> String {
    [&b["Pilote"]["Genre"], &s.code(&mot(&b["Code"]))["Genre"]].into_iter().map(mot).find(|g| !g.is_empty()).unwrap_or("Pilote".into())
}
/// Ce qu'il faut essayer, dans l'ordre. Un code sans pilote trouvé a parfois ses propres conseils, d'abord.
pub fn solutions<'a>(s: &'a Savoir, b: &Value) -> Vec<&'a Value> {
    let mut v = if b["Pilote"].is_null() { liste(&s.code(&mot(&b["Code"]))["Faire"]) } else { vec![] };
    v.extend(liste(&s.bleus["Genres"][&genre(s, b)]));
    v
}
pub fn recherche(s: &Savoir, b: &Value) -> String {
    let code = mot(&b["Code"]);
    format!("{code} {} {} Windows", mot(&s.code(&code)["Nom"]), mot(&b["Pilote"]["Fichier"])).replace("  ", " ")
}
/// En une phrase : le pilote, sinon la piste donnée par le code.
pub fn piste(s: &Savoir, b: &Value) -> String {
    let p = &b["Pilote"];
    if p.is_object() {
        let suite = if vrai(&p["Change"]) {
            t(" Il a été remplacé depuis : attends de voir si ça recommence.")
        } else if vrai(&p["Parti"]) {
            t(" Il n'est plus sur ce PC.")
        } else {
            String::new()
        };
        return tf("Pilote probable : %1 (%2).%3", &[&dit(&mot(&p["Nom"])), &mot(&p["Fichier"]), &suite]);
    }
    let code = mot(&b["Code"]);
    let c = s.code(&code);
    if c.is_object() { tf("Piste : %1.", &[&dit(&mot(&c["Texte"]))]) } else { tf("Code %1.", &[&code]) }
}
/// Pourquoi ce pilote-là.
pub fn preuve(b: &Value) -> String {
    match mot(&b["Pilote"]["Preuve"]).as_str() {
        "Windows" => t("Windows le désigne lui-même dans son rapport."),
        "Adresse" => t("L'erreur s'est produite dans son code."),
        "Appareil" => t("C'est lui qui n'a pas répondu."),
        "Pile" => t("Il travaillait au moment du plantage : c'est une piste, pas une preuve."),
        "Microsoft" => t("D'après l'analyse de Microsoft."),
        _ => String::new(),
    }
}
/// Pourquoi aucun pilote n'a été trouvé.
pub fn sans_pilote(s: &Savoir, b: &Value) -> String {
    t(match mot(&b["Etat"]).as_str() {
        "Efface" => "Le rapport de Windows n'existe plus : un nettoyage l'a sans doute effacé. Opti Monor garde maintenant les prochains.",
        "Refuse" => "Windows demande une autorisation pour lire ce rapport : bouton « Lire les rapports » dans l'onglet.",
        "Complet" => "Windows n'a gardé que le gros rapport (MEMORY.DMP), qu'Opti Monor ne sait pas lire.",
        "EnTete" => "Le rapport ne contient pas la liste des pilotes.",
        _ if s.code(&mot(&b["Code"]))["Genre"] == "Materiel" => "Ce code vient du matériel, pas d'un pilote.",
        _ => "Aucun pilote ne ressort de ce rapport.",
    })
}
pub fn parametres(b: &Value) -> String {
    mots(&b["Parametres"]).join(", ")
}
pub fn mots(v: &Value) -> Vec<String> {
    liste(v).iter().map(|x| mot(x)).filter(|x| !x.is_empty()).collect()
}
/// À coller dans un message à quelqu'un qui s'y connaît. Ni nom d'utilisateur, ni nom du PC.
pub fn texte_rapport(a: &Value, s: &Savoir, b: &Value, pc: &EtatPc) -> String {
    let (moment, code, p) = (quand(b, "Moment"), mot(&b["Code"]), &b["Pilote"]);
    let date = dates::format(moment, &t("dd/MM/yyyy HH:mm"));
    let version = Some(mot(&p["Version"])).filter(|v| !v.is_empty()).map(|v| format!(", {}", tf("version %1", &[&v]))).unwrap_or_default();
    let trouve = if p.is_object() { tf("%1 (%2%3), trouvé par : %4", &[&mot(&p["Fichier"]), &dit(&mot(&p["Nom"])), &version, &mot(&p["Preuve"])]) } else { t("pas trouvé") };
    let mut v = vec![tf("Écran bleu du %1", &[&date]), tf("Code : %1 %2 (%3)", &[&code, &mot(&s.code(&code)["Nom"]), &parametres(b)]), tf("Pilote probable : %1", &[&trouve])];
    let autres = mots(&b["Autres"]);
    if !autres.is_empty() {
        v.push(tf("Aussi en marche : %1", &[&autres.iter().map(|x| dit(x)).collect::<Vec<_>>().join(", ")]));
    }
    for c in changes_avant(a, moment, JOURS_AVANT).into_iter().take(4) {
        v.push(tf("Changé %1 avant : %2 : %3", &[&ecart(moment - quand(c, "Date")), &dire_change(c), &mots(&c["Noms"]).join(", ")]));
    }
    let cartes = pc.cartes.iter().map(|c| c.nom.as_str()).collect::<Vec<_>>().join(" + ");
    v.push(tf("PC : %1, %2, %3 %4 BIOS %5, Windows %6", &[&pc.processeur, &cartes, &pc.bios.marque, &pc.bios.modele, &pc.bios.version, &crate::materiel_pc::build()]));
    v.join("\r\n")
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::journal::essais::{message, savoir, Faux};
    use std::collections::BTreeMap;

    pub struct FauxPc {
        pub dossier: PathBuf,
        pub marque: u32,
    }
    impl Pilotes for FauxPc {
        fn rapports(&self) -> PathBuf {
            self.dossier.clone()
        }
        fn infos(&self, f: &str) -> Option<Infos> {
            let i = |editeur: &str, description: &str, version: &str, marque| Some(Infos { chemin: "C:\\x".into(), editeur: editeur.into(), description: description.into(), version: version.into(), marque });
            match f {
                "inconnu.sys" => i("Truc Inc.", "Pilote Truc", "1.2.0.0", 777),
                "bidule.sys" => None,
                _ => i("X", "X", "3.4.0.0", self.marque),
            }
        }
    }
    const MODULES: [&str; 8] = ["ntoskrnl.exe", "hal.dll", "tcpip.sys", "UsbHub3.sys", "nvlddmkm.sys", "RTCore64.sys", "inconnu.sys", "bidule.sys"];
    pub fn dans(nom: &str, plus: u64) -> u64 {
        let n = MODULES.iter().position(|m| *m == nom).unwrap() as u64;
        0xffff_f800_0000_0000 + ((17 + n) << 24) + plus
    }
    #[derive(Default)]
    pub struct Faux1 {
        pub code: u32,
        pub p: [u64; 4],
        pub pile: Vec<u64>,
        pub designe: &'static str,
        pub memoire: BTreeMap<u64, u64>,
        pub date: i64,
    }
    fn filetime(ici: i64) -> u64 {
        // À la minute près de l'heure d'ici : on cherche la date universelle qui redonne la même.
        let base = (ici + 11_644_473_600) * 10_000_000;
        (-14 * 4..=14 * 4).map(|q| (base + q * 900 * 10_000_000) as u64).find(|f| dates::de_windows(*f) == Some(ici)).unwrap()
    }
    /// Un petit rapport comme Windows les écrit. Même format que les vrais, vérifié avec le débogueur de Microsoft.
    pub fn octets(r: &Faux1) -> Vec<u8> {
        let mut o = vec![0u8; 0x2080];
        fn m4(o: &mut [u8], p: usize, v: usize) {
            o[p..p + 4].copy_from_slice(&(v as u32).to_le_bytes());
        }
        fn m8(o: &mut [u8], p: usize, v: u64) {
            o[p..p + 8].copy_from_slice(&v.to_le_bytes());
        }
        o[..8].copy_from_slice(b"PAGEDU64");
        m4(&mut o, 0x38, r.code as usize);
        m4(&mut o, 0xf98, 4);
        m8(&mut o, 0xfa8, filetime(r.date));
        m8(&mut o, 0x1030, 13320 * 10_000_000);
        for (i, p) in r.p.iter().enumerate() {
            m8(&mut o, 0x40 + 8 * i, *p);
        }
        let n = o.len();
        m4(&mut o, 0x2028, n);
        m4(&mut o, 0x202c, 8 * r.pile.len());
        r.pile.iter().for_each(|v| o.extend(v.to_le_bytes()));
        let mut noms = vec![];
        for m in MODULES {
            noms.push(o.len());
            o.extend((m.len() as u32).to_le_bytes());
            m.encode_utf16().for_each(|c| o.extend(c.to_le_bytes()));
            while o.len() % 8 > 0 {
                o.push(0);
            }
        }
        let n = o.len();
        m4(&mut o, 0x2030, n);
        m4(&mut o, 0x2034, MODULES.len());
        for (m, nom) in MODULES.iter().zip(&noms) {
            let mut l = [0u8; 0x90];
            m4(&mut l, 0, *nom);
            m8(&mut l, 0x38, dans(m, 0));
            m4(&mut l, 0x48, 0x10000);
            m4(&mut l, 0x88, 777);
            o.extend(l);
        }
        if let Some(i) = MODULES.iter().position(|m| *m == r.designe) {
            m4(&mut o, 0x2040, noms[i]);
        }
        if !r.memoire.is_empty() {
            let n = o.len();
            m4(&mut o, 0x2078, n);
            m4(&mut o, 0x207c, r.memoire.len());
            let debut = n + 16 * r.memoire.len();
            for (i, a) in r.memoire.keys().enumerate() {
                o.extend(a.to_le_bytes());
                o.extend(((debut + 8 * i) as u32).to_le_bytes());
                o.extend(8u32.to_le_bytes());
            }
            r.memoire.values().for_each(|v| o.extend(v.to_le_bytes()));
        }
        o
    }
    pub fn dossier(nom: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("OptiMonorEssai-{nom}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }
    pub fn quand() -> i64 {
        dates::ce_matin() - 3 * JOUR + 7200
    }
    fn dit(b: &Value) -> String {
        format!("{} {} {} {}", mot(&b["Code"]), mot(&b["Etat"]), mot(&b["Pilote"]["Fichier"]), mot(&b["Pilote"]["Preuve"])).trim().into()
    }

    #[test]
    fn motifs() {
        for (m, nom, oui) in [
            (r"e1[a-z]\d|e2f", "e1d68x64.sys", true),
            (r"e1[a-z]\d|e2f", "e1dx.sys", false),
            (r"rzudd|rz\w+\.sys", "rzabc_1.sys", true),
            (r"rz\w+\.sys", "rz.sys", false),
            (r"hal\.|win32k", "HAL.dll", true),
            (r"hal\.|win32k", "halx.dll", false),
            ("asw|avg", "xasw.sys", false),
        ] {
            assert_eq!(motif(m, nom), oui, "{m} {nom}");
        }
        // Le mini-lecteur suffit à tous les motifs du catalogue.
        for p in liste(&savoir().bleus["Pilotes"]) {
            let m = mot(&p["Motif"]);
            assert!(!m.contains(['(', '*', '?', '{', '^', '$']) && m.split('\\').skip(1).all(|x| x.starts_with(['.', 'd', 'w'])), "{m}");
        }
    }
    #[test]
    fn un_rapport() {
        let (d, s) = (dossier("rapport"), savoir());
        let pc = FauxPc { dossier: d.clone(), marque: 777 };
        let essai = |r: Faux1| {
            std::fs::write(d.join("a.dmp"), octets(&Faux1 { date: quand(), ..r })).unwrap();
            dit(&lire(&Faux(vec![]), &s, &pc, &[], &Value::Null)[0])
        };
        let nt = dans("ntoskrnl.exe", 0x123);
        let x = |n| dans(n, 0x123);
        for (nom, r, attendu) in [
            ("code fautif dans un pilote ajouté", Faux1 { code: 0xd1, p: [40, 2, 0, x("inconnu.sys")], pile: vec![nt, x("tcpip.sys")], ..Default::default() }, "0xD1 Lu inconnu.sys Adresse"),
            ("code fautif dans Windows, appelé par un pilote ajouté", Faux1 { code: 0xd1, p: [40, 2, 0, x("tcpip.sys")], pile: vec![nt, x("inconnu.sys")], ..Default::default() }, "0xD1 Lu inconnu.sys Pile"),
            ("aucun pilote ajouté : la partie de Windows", Faux1 { code: 0xd1, p: [40, 2, 0, x("tcpip.sys")], pile: vec![nt], ..Default::default() }, "0xD1 Lu tcpip.sys Adresse"),
            ("seulement le noyau : personne", Faux1 { code: 0x1e, p: [0, nt, 0, 0], pile: vec![nt, x("hal.dll")], ..Default::default() }, "0x1E Lu"),
            ("carte graphique bloquée", Faux1 { code: 0x116, p: [1, x("nvlddmkm.sys"), 0, 0], ..Default::default() }, "0x116 Lu nvlddmkm.sys Adresse"),
            ("désigné par Windows : passe avant la pile", Faux1 { code: 0xa, p: [1, 2, 3, 4], pile: vec![x("RTCore64.sys"), nt], designe: "inconnu.sys", ..Default::default() }, "0xA Lu inconnu.sys Windows"),
            ("juste après la fin d'un pilote : pas lui", Faux1 { code: 0xa, p: [1, 2, 3, dans("inconnu.sys", 0x10000 - 0)], ..Default::default() }, "0xA Lu"),
            ("veille : appareil absent du rapport", Faux1 { code: 0x9f, p: [3, 5, 0, 7], pile: vec![x("RTCore64.sys")], ..Default::default() }, "0x9F Lu RTCore64.sys Pile"),
            ("erreur du matériel : aucun pilote accusé", Faux1 { code: 0x124, pile: vec![x("nvlddmkm.sys")], ..Default::default() }, "0x124 Lu"),
            ("mémoire ou pilote : seulement le code fautif", Faux1 { code: 0x50, p: [x("RTCore64.sys"), 0, x("inconnu.sys"), 0], ..Default::default() }, "0x50 Lu inconnu.sys Adresse"),
            ("mémoire ou pilote : pas la pile", Faux1 { code: 0x50, p: [x("RTCore64.sys"), 0, nt, 0], pile: vec![x("RTCore64.sys")], ..Default::default() }, "0x50 Lu"),
            ("écriture interdite : pas celui dont la mémoire était visée", Faux1 { code: 0xbe, p: [x("RTCore64.sys"), 0, 0, 0], pile: vec![nt, x("inconnu.sys")], ..Default::default() }, "0xBE Lu inconnu.sys Pile"),
            ("adresse visée et code fautif : le code", Faux1 { code: 0xd1, p: [x("RTCore64.sys"), 2, 0, x("inconnu.sys")], ..Default::default() }, "0xD1 Lu inconnu.sys Adresse"),
        ] {
            assert_eq!(essai(r), attendu, "{nom}");
        }
        for code in [0x1a, 0x4e, 0x12b, 0x109] {
            assert_eq!(essai(Faux1 { code, p: [x("RTCore64.sys"), 0, 0, 0], pile: vec![x("inconnu.sys")], ..Default::default() }), format!("0x{code:X} Lu"), "mémoire : le pilote de la pile n'est pas accusé");
        }
        let a = 0xffff_9489_0000_0000u64;
        let memoire = BTreeMap::from([(a + 0xb8, a + 0x1000), (a + 0x1028, a + 0x2000), (a + 0x2008, a + 0x3000), (a + 0x3018, dans("UsbHub3.sys", 0))]);
        assert_eq!(essai(Faux1 { code: 0x9f, p: [3, a + 0x9000, 0, a], pile: vec![x("RTCore64.sys")], memoire, ..Default::default() }), "0x9F Lu UsbHub3.sys Appareil", "veille : l'appareil bloqué, pas la pile");
        essai(Faux1 { code: 0x124, ..Default::default() });
        let b = &lire(&Faux(vec![]), &s, &pc, &[], &Value::Null)[0];
        assert_eq!((mot(&b["Moment"]), b["Allume"].as_i64(), &b["Exact"], &b["Pilote"]), (dates::iso(quand()), Some(13320), &json!(true), &Value::Null));
        // Coupé : le code quand même.
        let plein = octets(&Faux1 { code: 0xd1, p: [40, 2, 0, x("inconnu.sys")], pile: vec![nt], date: quand(), ..Default::default() });
        std::fs::write(d.join("a.dmp"), &plein[..0x2151]).unwrap();
        assert_eq!(dit(&lire(&Faux(vec![]), &s, &pc, &[], &Value::Null)[0]), "0xD1 EnTete");
        // Une taille de pile et une date absurdes, dans un fichier d'un Mo : ni attente sans fin, ni rapport perdu.
        let mut abime = plein.clone();
        abime.resize(abime.len() + (1 << 20), 0);
        abime[0x202c..0x2030].fill(255);
        abime[0xfa8..0xfb0].fill(255);
        std::fs::write(d.join("a.dmp"), &abime).unwrap();
        assert_eq!(dit(&lire(&Faux(vec![]), &s, &pc, &[], &Value::Null)[0]), "0xD1 Lu inconnu.sys Adresse");
        std::fs::write(d.join("a.dmp"), "pas un rapport").unwrap();
        std::fs::write(d.join("vide.dmp"), "").unwrap();
        assert!(lire(&Faux(vec![]), &s, &pc, &[], &Value::Null).is_empty(), "faux fichiers : ignorés");
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn relier_au_journal() {
        let (d, s, q) = (dossier("journal"), savoir(), quand());
        let mut pc = FauxPc { dossier: d.clone(), marque: 777 };
        std::fs::write(d.join("un.dmp"), octets(&Faux1 { code: 0x116, p: [1, dans("nvlddmkm.sys", 1), 0, 0], date: q, ..Default::default() })).unwrap();
        std::fs::write(d.join("deux.dmp"), octets(&Faux1 { code: 0x3b, p: [1, dans("nvlddmkm.sys", 1), 0, 0], pile: vec![dans("RTCore64.sys", 1)], date: q + JOUR, ..Default::default() })).unwrap();
        let p = |jours: i64, code: &str, fichier: &str| Plantage { genre: "EcranBleu", date: q + jours * JOUR + 60, code: code.into(), fichier: fichier.into(), parametres: vec!["0x1".into()], ..Default::default() };
        let j = Faux(vec![Message { valeurs: ["LKD_0xD1_IMAGE_inconnu.sys_x", "0", "BlueScreen", "", "", "", ""].map(String::from).to_vec(), ..message("Windows Error Reporting", 1001, 4, q - JOUR + 300, &[]) }]);
        let v = lire(&j, &s, &pc, &[p(0, "0x116", "C:\\Windows\\Minidump\\un.dmp"), p(1, "0x3B", "C:\\Windows\\MEMORY.DMP"), p(-1, "0xD1", "C:\\Windows\\Minidump\\parti.dmp"), p(-2, "0x1A", ""), Plantage { genre: "Arret", date: q, ..Default::default() }], &Value::Null);
        assert_eq!(v.iter().map(dit).collect::<Vec<_>>(), ["0x3B Lu nvlddmkm.sys Adresse", "0x116 Lu nvlddmkm.sys Adresse", "0xD1 Efface inconnu.sys Microsoft", "0x1A Efface"]);
        assert_eq!(v[0]["Autres"], json!(["MSI Afterburner (RTCore64.sys)"]));
        assert_eq!(v[1]["Pilote"]["Change"], false);
        let deja = lire(&j, &s, &pc, &[p(0, "0x116", "C:\\Windows\\Minidump\\un.dmp")], &Value::Null);
        pc.marque = 888;
        assert_eq!(lire(&j, &s, &pc, &[], &Value::Null)[1]["Pilote"]["Change"], true, "pilote remplacé depuis");
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!(lire(&j, &s, &pc, &[p(0, "0x116", "C:\\x\\un.dmp")], &json!(deja))[0]["Etat"], "Efface", "pas de dossier : rien n'a été gardé");
    }
    #[test]
    fn changements() {
        let q = quand();
        let pilote = |h: f64, appareil: &str, paquet: &str, version: &str, editeur: &str, classe: &str, inf: &str, windows: &str| message("", 400, 4, q - (h * 3600.0) as i64, &[appareil, inf, classe, "", version, editeur, windows, "", "", "", "", "True", "0", "", paquet]);
        let (graphique, son, reseau) = ("{4d36e968-e325-11ce-bfc1-08002be10318}", "{4D36E96C-E325-11CE-BFC1-08002BE10318}", "{4d36e972-e325-11ce-bfc1-08002be10318}");
        let j = Faux(vec![
            pilote(900.0, "PCI\\1", "u01.inf_amd64_x", "1.0", "Advanced Micro Devices, Inc.", graphique, "oem1.inf", "False"),
            pilote(899.0, "SWD\\VPN", "vpn.inf_amd64_x", "5.0", "Machin VPN Ltd.", reseau, "oem1.inf", "False"),
            pilote(40.0, "SWD\\VPN", "vpn.inf_amd64_x", "5.0", "Machin VPN Ltd.", reseau, "oem1.inf", "False"),
            pilote(30.0, "USB\\9", "usb.inf_amd64_x", "10.0", "Microsoft", "{36fc9e60-c465-11cf-8056-444553540000}", "usb.inf", "True"),
            pilote(4.0, "PCI\\1", "u02.inf_amd64_x", "2.0", "Advanced Micro Devices, Inc.", graphique, "oem1.inf", "False"),
            pilote(3.9, "HDAUDIO\\1", "atihd.inf_amd64_x", "2.1", "AMD", son, "oem1.inf", "False"),
            pilote(100.0, "PCI\\7", "wifi.inf_amd64_x", "3.0", "Intel Corporation", reseau, "oem1.inf", "False"),
            pilote(50.0, "PCI\\7", "wifi.inf_amd64_x", "2.9", "Intel Corporation", reseau, "oem1.inf", "False"),
            pilote(20.0, "PCI\\7", "wifi.inf_amd64_x", "3.0", "Intel Corporation", reseau, "oem1.inf", "False"),
            message("Microsoft-Windows-WindowsUpdateClient", 19, 4, q - 60 * 3600, &["2026-12 Mise à jour cumulative (KB5099999)"]),
            message("Microsoft-Windows-WindowsUpdateClient", 19, 4, q - 2 * 3600, &["Microsoft Defender Antivirus - KB2267602"]),
        ]);
        let v: Vec<String> = nouveaux_pilotes(&j).iter().map(|c| format!("{} {} {}", mot(&c["Editeur"]), liste(&c["Classes"]).iter().map(|x| mot(x)).collect::<Vec<_>>().join("+"), liste(&c["Noms"]).len())).collect();
        assert_eq!(v, ["Intel réseau 1", "Windows  1", "Intel réseau 1", "Intel réseau 1", "AMD carte graphique+son 2"]);
        assert_eq!(["Advanced Micro Devices, Inc.", "NVIDIA Corporation", "Intel(R) Corporation", "Machin VPN Ltd.", "WireGuard LLC", "Truc"].map(editeur), ["AMD", "NVIDIA", "Intel", "Machin VPN", "WireGuard", "Truc"]);
    }
}
