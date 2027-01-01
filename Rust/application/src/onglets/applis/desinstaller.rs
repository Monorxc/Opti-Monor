//! Vue « Désinstaller » : lancer le vrai désinstallateur d'un programme, puis montrer ce qu'il a laissé. Le travail est dans la bibliothèque `desinstaller` ; ici, seulement ce qui se voit et se demande.
//! Rien ne part sans une question qui dit exactement quoi. Ce qui est à tout le PC part avec l'autorisation de Windows (`regler_admin`), qui refait toutes les vérifications elle-même.
use super::*;
use crate::donnees::{effet, liste as elements_de, mot, vrai};
use crate::pc;
use crate::programmes::icones::{garder_icones, icone, lire_icones, Icones};
use ::desinstaller::programmes::{Moyen, Origine};
use ::desinstaller::retrait::{self, Fin};
use ::desinstaller::supprimer::{self, Retour, Suite as Sort};
use ::desinstaller::{boutique, coffre, corbeille, dossiers, programmes as moteur_programmes, refus, restes, Empreinte, Genre, Lieux, Nature, Niveau, Programme, Raison, Refus, Reste, Restes};
use serde_json::json;
use std::collections::{HashSet, VecDeque};
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

/// Le travail qui demande l'autorisation, dans la liste `ADMIN` d'Applis.
pub const ADMIN: &str = "applis-restes";
/// Dans Donnees : une sauvegarde par programme. Sa moitié qui touche tout le PC est ailleurs, là où seuls les administrateurs écrivent (`coffre`).
const SAUVEGARDES: &str = "Desinstaller";
/// Où les restes sont cherchés : sans ça, une courte liste a l'air d'un oubli.
const OU: &str = "Cherché dans : Program Files, ProgramData, AppData, les fichiers temporaires, le menu Démarrer, le bureau, le registre, les services et les tâches.";
const AUTRE_COMPTE: &str = "L'autorisation vient d'un autre compte que le tien : ce qui est à tout le PC a été laissé en place.";

#[cfg(test)]
std::thread_local!(static FAUX: std::cell::RefCell<Option<Lieux>> = const { std::cell::RefCell::new(None) });
fn lieux(d: &Dossier) -> Lieux {
    #[cfg(test)]
    if let Some(l) = FAUX.with_borrow(|l| l.clone()) {
        return l;
    }
    // Un faux PC entier, pour les photos et les essais. Jamais dans la version donnée.
    #[cfg(feature = "scenario")]
    if let Some((base, cle)) = std::env::var("OPTI_FAUX_PC").ok().as_deref().and_then(|s| s.split_once(';')) {
        return Lieux::essai(Path::new(base), cle);
    }
    let mut l = Lieux::du_pc();
    l.a_nous.push(d.0.clone());
    l
}
/// Les essais automatiques sur un faux PC sont toujours à blanc, chacun pour soi : les autres essais de l'application tournent en même temps.
#[cfg(test)]
fn essai() -> Option<PathBuf> {
    FAUX.with_borrow(|l| l.as_ref().map(|l| l.coffre.with_file_name("a-blanc")))
}
fn a_blanc() -> bool {
    #[cfg(test)]
    if essai().is_some() {
        return true;
    }
    pc::a_blanc()
}
fn avec_droits(arg: Value, d: &Dossier, suivre: &mut dyn FnMut(Option<Value>)) -> Rendu<Value> {
    #[cfg(test)]
    {
        assert!(essai().is_some(), "un essai ne demande jamais l'autorisation");
        suivre(None);
        return regler_admin(&arg, d);
    }
    #[cfg(not(test))]
    crate::admin::demander(ADMIN, arg, d, suivre)
}
/// Fait vraiment quelque chose. Pendant un essai : seulement noté, sauf sur un faux PC, où tout est faux.
fn agir_ici<T: Default>(l: &Lieux, quoi: &str, f: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    if l.faux.is_some() { f() } else { effet(quoi, f) }
}
fn s(n: usize) -> &'static str {
    if n > 1 { "s" } else { "" }
}

// ------------------------------------------------------------- Ce qui se dit ------

fn dire_refus(r: &Refus) -> String {
    match r {
        Refus::Utilise(n) => tf("%1, encore installé, s'en sert.", &[n]),
        Refus::Place(n) => tf("La Corbeille de %1 n'a plus assez de place : vide-la, puis recommence.", &[n]),
        Refus::Ouvert(n) => tf("%1 est ouvert et s'y trouve : ferme-le d'abord.", &[n]),
        r => t(match r {
            Refus::Absent => "Il n'est plus là, ou plus rien ne prouve que c'est à ce programme.",
            Refus::Chemin => "Ce chemin n'est pas un dossier ordinaire de ce PC.",
            Refus::Racine => "Tout le PC s'en sert.",
            Refus::Windows => "Il fait partie de Windows.",
            Refus::Garde => "Son éditeur a demandé à Windows de ne pas le laisser partir d'ici.",
            Refus::Partage => "Plusieurs programmes s'en servent.",
            Refus::Lien => "C'est un lien vers un autre endroit.",
            Refus::ANous => "C'est Opti Monor.",
            Refus::Bibliotheque => "Il contient une bibliothèque de jeux.",
            Refus::Pilote => "Windows se sert encore de ce pilote : le retirer d'ici pourrait l'empêcher de démarrer.",
            Refus::Corbeille => "La Corbeille ne peut pas le garder : il serait effacé pour de bon.",
            Refus::Installe => "Il est encore installé.",
            Refus::Illisible => "Windows n'a pas donné la liste de ce qui est installé ou ouvert : dans le doute, rien n'est touché.",
            Refus::DossierReste => "Son dossier est encore là : sans cette ligne, Windows ne saurait plus le désinstaller.",
            Refus::Change => "Il a changé depuis la recherche : regarde-le à nouveau avant de dire oui.",
            _ => "Opti Monor ne supprime pas ce genre de chose.",
        }),
    }
}
fn dire_raison(r: &Raison) -> String {
    match r {
        Raison::Homonyme(n) => tf("%1, encore installé, porte presque le même nom.", &[n]),
        Raison::ChezEditeur(n) => tf("Il porte le nom de l'éditeur, et %1 est du même éditeur.", &[n]),
        Raison::Personnel(n) => tf("Il contient peut-être quelque chose à toi (%1).", &[n]),
        r => t(match r {
            Raison::Declare => "Le programme a dit à Windows qu'il était installé ici.",
            Raison::Deduit => "Son icône ou son désinstallateur était ici.",
            Raison::Mene => "Mène à son dossier.",
            Raison::Nom => "Porte exactement son nom.",
            Raison::NomEtEditeur => "Porte son nom, chez son éditeur.",
            Raison::NomProche => "Porte un nom qui ressemble au sien.",
            Raison::SaCle => "Sa ligne dans la liste des programmes de Windows.",
            Raison::Contient => "Contient l'adresse de son dossier.",
            Raison::EditeurVide => "Le dossier de son éditeur, vide.",
            Raison::ChezElle => "Il est dans tes dossiers à toi.",
            Raison::Reglages => "Tes réglages de ce programme y sont peut-être.",
            Raison::ContientPilote => "Il contient un fichier de pilote.",
            Raison::ContientLien => "Il contient un lien vers un autre endroit.",
            Raison::PasToutVu => "Opti Monor n'a pas pu tout y regarder.",
            Raison::ProgrammePartage => "D'autres programmes peuvent en avoir besoin.",
            Raison::ProgrammePilote => "Un pilote : mieux vaut le laisser à Windows.",
            Raison::NomAbsent => "Ce dossier ne porte pas son nom : d'autres programmes y sont peut-être.",
            Raison::DossierDouteux => "Ce dossier n'est peut-être pas qu'à lui.",
            Raison::MotDePasse => "Il s'ouvre avec le mot de passe d'un compte : « Remettre » ne pourrait pas le rendre.",
            Raison::ParLanceur => "Un lanceur de jeux s'en occupe.",
            _ => "Ce qu'il ouvre est encore là.",
        }),
    }
}
fn genre(g: Genre) -> (&'static str, char) {
    match g {
        Genre::Dossier => ("Dossier", '\u{E8B7}'),
        Genre::Raccourci => ("Raccourci", '\u{E71B}'),
        Genre::Cle => ("Registre", '\u{E8F1}'),
        Genre::Demarrage => ("Démarrage automatique", '\u{E7E8}'),
        Genre::Service => ("Service", '\u{E912}'),
        Genre::Tache => ("Tâche planifiée", '\u{E823}'),
    }
}
/// Une panne : les phrases du moteur ont leur anglais, celles de Windows sont déjà dans sa langue.
fn dire_panne(m: &str) -> String {
    let m = m.trim_end_matches('.');
    let connue = |m: &str| TEXTES.iter().any(|x| x.0 == m);
    // « Accès refusé ; il est relancé » : ce que Windows a dit, puis ce que nous avons fait.
    if let Some((a, b)) = m.rsplit_once(" ; ").filter(|x| connue(x.1)) {
        return format!("{} ; {}", dire_panne(a), t(b));
    }
    // « la sauvegarde ne s'écrit pas (Accès refusé) » : le début est à nous, la fin est à Windows.
    match m.split_once(" (").filter(|x| connue(x.0)) {
        Some((a, b)) => format!("{} ({b}", t(a)),
        None if connue(m) => t(m),
        None => m.into(),
    }
}
/// Ce qu'on montre d'un reste : sans le nom du compte.
fn nommer(r: &Reste, l: &[(PathBuf, String)]) -> String {
    let court = |p: &str| Lieux { etiquettes: l.to_vec(), ..Default::default() }.montrer(p);
    match r.genre {
        Genre::Demarrage => r.valeur.clone(),
        Genre::Service | Genre::Tache | Genre::Cle => r.chemin.clone(),
        _ if r.fichiers > 1 && r.genre == Genre::Raccourci => tf("%1 (%2 raccourcis)", &[&court(&r.chemin), &r.fichiers]),
        _ => court(&r.chemin),
    }
}
fn detail(p: &Programme) -> String {
    let date = p.date.and_then(|d| crate::dates::lire(&format!("{:04}-{:02}-{:02}T00:00:00", d[0], d[1], d[2]))).map(crate::dates::jour).unwrap_or_default();
    [p.editeur.trim(), p.version.trim(), &date].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" · ")
}
/// Ce qu'il faut savoir avant.
fn attention(p: &Programme) -> Option<String> {
    Some(t(match p.nature {
        Nature::Partage => "D'autres programmes en ont peut-être besoin pour s'ouvrir.",
        Nature::Pilote => "Il va avec un appareil de ton PC : sans lui, l'appareil peut moins bien marcher.",
        _ if matches!(p.moyen, Moyen::Lanceur(..)) => "C'est son lanceur de jeux qui le désinstalle.",
        _ => return None,
    }))
}

// ---------------------------------------------- D'une fenêtre à l'autre : en JSON ------

fn en_json(e: &Empreinte) -> Value {
    let p = &e.programme;
    let m = match &p.moyen {
        Moyen::Aucun => json!(["aucun"]),
        Moyen::Programme(f, a) => json!(["programme", f, a]),
        Moyen::Perdu(f) => json!(["perdu", f]),
        Moyen::Msi(n) => json!(["msi", n]),
        Moyen::Lanceur(f, a) => json!(["lanceur", f, a]),
        Moyen::Boutique(n) => json!(["boutique", n]),
    };
    let nature = [Nature::Normal, Nature::Partage, Nature::Pilote, Nature::Windows].iter().position(|n| *n == p.nature);
    json!({ "cle": p.cle, "nom": p.nom, "editeur": p.editeur, "moyen": m, "nature": nature, "garde": p.garde, "dossiers": e.dossiers.iter().map(|(d, o)| json!([d, *o == Origine::Declare])).collect::<Vec<_>>() })
}
fn de_json(v: &Value) -> Option<Empreinte> {
    let m = &v["moyen"];
    let f = || PathBuf::from(mot(&m[1]));
    Some(Empreinte {
        programme: Programme {
            cle: mot(&v["cle"]),
            nom: Some(mot(&v["nom"])).filter(|n| !n.is_empty())?,
            editeur: mot(&v["editeur"]),
            moyen: match m[0].as_str()? {
                "aucun" => Moyen::Aucun,
                "programme" => Moyen::Programme(f(), mot(&m[2])),
                "perdu" => Moyen::Perdu(f()),
                "msi" => Moyen::Msi(mot(&m[1])),
                "lanceur" => Moyen::Lanceur(f(), mot(&m[2])),
                "boutique" => Moyen::Boutique(mot(&m[1])),
                _ => return None,
            },
            nature: *[Nature::Normal, Nature::Partage, Nature::Pilote, Nature::Windows].get(v["nature"].as_u64()? as usize)?,
            garde: vrai(&v["garde"]),
            ..Default::default()
        },
        dossiers: elements_de(&v["dossiers"]).into_iter().map(|d| (PathBuf::from(mot(&d[0])), if vrai(&d[1]) { Origine::Declare } else { Origine::Deduit })).collect(),
    })
}
const GENRES: [Genre; 6] = [Genre::Dossier, Genre::Raccourci, Genre::Cle, Genre::Demarrage, Genre::Service, Genre::Tache];
/// Les raisons qui n'ont pas de nom avec elles.
const RAISONS: [Raison; 21] = [
    Raison::Declare, Raison::Deduit, Raison::Mene, Raison::Nom, Raison::NomEtEditeur, Raison::NomProche, Raison::SaCle, Raison::Contient, Raison::EditeurVide, Raison::ChezElle, Raison::Reglages, Raison::NomAbsent, Raison::DossierDouteux, Raison::MotDePasse, Raison::ContientPilote, Raison::ContientLien, Raison::PasToutVu, Raison::ProgrammePartage, Raison::ProgrammePilote, Raison::ParLanceur, Raison::CibleEncoreLa,
];
fn raison_json(r: &Raison) -> Value {
    match r {
        Raison::Homonyme(n) => json!(["homonyme", n]),
        Raison::Personnel(n) => json!(["personnel", n]),
        Raison::ChezEditeur(n) => json!(["editeur", n]),
        r => json!(RAISONS.iter().position(|x| x == r)),
    }
}
fn json_raison(v: &Value) -> Option<Raison> {
    if let Some(n) = v.as_u64() {
        return RAISONS.get(n as usize).cloned();
    }
    let n = mot(&v[1]);
    match v[0].as_str()? {
        "homonyme" => Some(Raison::Homonyme(n)),
        "personnel" => Some(Raison::Personnel(n)),
        "editeur" => Some(Raison::ChezEditeur(n)),
        _ => None,
    }
}
fn reste_json(r: &Reste) -> Value {
    json!([GENRES.iter().position(|g| *g == r.genre), r.chemin, r.valeur, r.octets, r.niveau == Niveau::Sur, r.droits, r.raisons.iter().map(raison_json).collect::<Vec<_>>()])
}
fn json_reste(v: &Value) -> Option<Reste> {
    Some(Reste { genre: *GENRES.get(v[0].as_u64()? as usize)?, chemin: v[1].as_str()?.into(), valeur: mot(&v[2]), octets: v[3].as_u64(), fichiers: 0, niveau: if vrai(&v[4]) { Niveau::Sur } else { Niveau::Doute }, raisons: elements_de(&v[6]).into_iter().filter_map(json_raison).collect(), droits: vrai(&v[5]) })
}

// ------------------------------------------------------------ Les suppressions ------

/// Ce qui a été coché pour un programme.
#[derive(Clone, Debug, PartialEq)]
struct Demande {
    e: Empreinte,
    forcer: bool,
    restes: Vec<Reste>,
}
/// Un reste que ce travail n'a pas supprimé, et pourquoi. `None` : il était déjà parti, donc il n'y a rien à en dire.
type Garde = (Reste, Option<String>);
/// Où sont les sauvegardes. Un essai a les siennes, dans le dossier temporaire : il ne doit ni en ajouter une vraie, ni marquer une vraie comme remise.
fn sauvegardes(d: &Dossier) -> PathBuf {
    #[cfg(test)]
    if let Some(e) = essai() {
        return e.join(SAUVEGARDES);
    }
    if a_blanc() { std::env::temp_dir().join(format!("OptiMonor-a-blanc-{}", std::process::id())).join(SAUVEGARDES) } else { d.donnee(SAUVEGARDES) }
}
/// Le dossier d'une sauvegarde. Seulement un nom que nous avons fait : ce nom arrive aussi par la ligne de commande.
fn sauvegarde(d: &Dossier, id: &str) -> Option<PathBuf> {
    (!id.is_empty() && id.len() < 40 && id.chars().all(|c| c.is_ascii_digit() || c == '-')).then(|| sauvegardes(d).join(id))
}
/// Une sauvegarde neuve : jamais par-dessus une autre, même faite dans la même seconde.
fn neuve(d: &Dossier, debut: i64) -> Result<(String, PathBuf), String> {
    std::fs::create_dir_all(sauvegardes(d)).map_err(|e| e.to_string())?;
    for n in 0..1000 {
        let id = format!("{debut}-{n}");
        let ici = sauvegardes(d).join(&id);
        match std::fs::create_dir(&ici) {
            Ok(()) => return Ok((id, ici)),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e.to_string()),
        }
    }
    Err("nom de sauvegarde refusé".into())
}
/// Lu une seule fois, et tenu : personne n'y écrit tant que le fichier rendu est ouvert.
fn lire_tenu(f: &Path) -> std::io::Result<(std::fs::File, Vec<u8>)> {
    // 1 : FILE_SHARE_READ.
    let mut x = std::fs::OpenOptions::new().read(true).share_mode(1).open(f)?;
    let mut o = vec![];
    x.read_to_end(&mut o)?;
    Ok((x, o))
}
fn empreinte(o: &[u8]) -> String {
    crate::adaptation::sha256(o).iter().map(|b| format!("{b:02x}")).collect()
}
/// Une moitié du travail : ce qui est au compte, ou ce qui est à tout le PC. Rend ce qu'elle n'a pas supprimé.
fn moitie(x: &Demande, droits: bool, l: &Lieux, ici: &Path) -> Vec<Garde> {
    let v: Vec<Reste> = x.restes.iter().filter(|r| r.droits == droits).cloned().collect();
    if v.is_empty() {
        return vec![];
    }
    let quoi = v.iter().map(|r| format!("{} {}", r.chemin, r.valeur).trim().to_string()).collect::<Vec<_>>().join(" ; ");
    let faire = || {
        // Avec les droits, la sauvegarde va dans le coffre, sous le même nom.
        let c = if droits { Some(coffre::neuf(&ici.file_name().unwrap_or_default().to_string_lossy(), l)?) } else { None };
        supprimer::supprimer(&x.e, &v, x.forcer, droits, l, c.as_ref().map_or(ici, |c| &c.dossier), &mut |_| {})
    };
    match agir_ici(l, &format!("supprimer {quoi}"), faire) {
        // Tout a raté d'un coup : pas de sauvegarde, donc rien n'est parti.
        Err(m) => v.into_iter().map(|r| (r, Some(tf("Rien n'a été supprimé : %1.", &[&dire_panne(&m)])))).collect(),
        // Un essai ne rend rien : tout est compté comme fait.
        Ok(s) => v.into_iter().zip(s).filter_map(|(r, s)| match s {
            Sort::Fait => None,
            Sort::Refuse(Refus::Absent) if !encore_la(&r, l) => Some((r, None)),
            Sort::Refuse(x) => Some((r, Some(dire_refus(&x)))),
            Sort::Rate(m) => Some((r, Some(tf("Windows a refusé : %1.", &[&dire_panne(&m)])))),
        }).collect(),
    }
}
fn noter(ici: &Path, v: &Value) -> Rendu<()> {
    std::fs::write(ici.join("infos.json"), v.to_string()).map_err(|e| e.to_string())
}
const ARRETE: &str = "Ce travail s'est arrêté avant la fin.";
fn infos(x: &Demande, gardes: &[Garde]) -> Value {
    let n = |g: &[Genre]| x.restes.iter().filter(|r| g.contains(&r.genre) && !gardes.iter().any(|y| y.0.memes(r))).count();
    json!({ "nom": x.e.programme.nom, "quand": crate::dates::ici(), "registre": n(&[Genre::Cle, Genre::Demarrage]), "services": n(&[Genre::Service]), "taches": n(&[Genre::Tache]), "corbeille": n(&[Genre::Dossier, Genre::Raccourci]) })
}
/// Pour ne pas dire « toujours là » de ce qui est parti.
fn encore_la(r: &Reste, l: &Lieux) -> bool {
    match r.genre {
        Genre::Dossier | Genre::Raccourci => Path::new(&r.chemin).symlink_metadata().is_ok(),
        Genre::Cle => l.registre.existe(&r.chemin),
        Genre::Demarrage => l.registre.ouvrir(&r.chemin).is_some_and(|k| k.valeur(&r.valeur).is_some()),
        Genre::Service => l.registre.existe(&format!("{}\\{}", refus::SERVICES, r.chemin)),
        // Sans réponse de Windows, on ne dit pas qu'elle est partie.
        Genre::Tache => ::desinstaller::taches::lire(l).map_or(true, |v| v.iter().any(|t| t.chemin == r.chemin)),
    }
}
/// À part. Rend, programme par programme, ce qui n'a pas été supprimé.
fn tout_supprimer(v: &[Demande], d: &Dossier, dire: &mut dyn FnMut(String)) -> Vec<Vec<Garde>> {
    let l = lieux(d);
    let mut gardes: Vec<Vec<Garde>> = v.iter().map(|_| vec![]).collect();
    // Le nom de la sauvegarde, l'empreinte de la demande, et le programme.
    let mut admin: Vec<(String, String, usize)> = vec![];
    let mut notes: Vec<(PathBuf, usize)> = vec![];
    // Ceux dont la ligne dans la liste de Windows est au compte, et un dossier à tout le PC : elle ne part qu'après lui.
    let tard = |x: &Demande| x.e.programme.cle.starts_with("HKCU") && x.restes.iter().any(|r| r.droits && r.genre == Genre::Dossier);
    let debut = crate::donnees::maintenant();
    for (n, x) in v.iter().enumerate() {
        let avec = x.restes.iter().any(|r| r.droits);
        let demande = json!({ "programme": en_json(&x.e), "forcer": x.forcer, "restes": x.restes.iter().filter(|r| r.droits).map(reste_json).collect::<Vec<_>>() }).to_string();
        let pret = neuve(d, debut).and_then(|(id, ici)| {
            noter(&ici, &infos(x, &[]))?;
            if avec {
                std::fs::write(ici.join("demande.json"), &demande).map_err(|e| e.to_string())?;
            }
            Ok((id, ici))
        });
        let (id, ici) = match pret {
            Ok(x) => x,
            Err(m) => {
                gardes[n].extend(x.restes.iter().map(|r| (r.clone(), Some(tf("Rien n'a été supprimé : %1.", &[&dire_panne(&m)])))));
                continue;
            }
        };
        if !tard(x) {
            gardes[n].extend(moitie(x, false, &l, &ici));
        }
        if avec {
            // Prise ici, sur ce que la personne a accepté : pas relue dans le fichier, que n'importe quel programme peut changer.
            admin.push((id, empreinte(demande.as_bytes()), n));
        }
        notes.push((ici, n));
    }
    if !admin.is_empty() {
        dire(t("Windows te demande l'autorisation..."));
        let ids: Vec<Value> = admin.iter().map(|x| json!([x.0, x.1])).collect();
        let r = avec_droits(json!({ "supprimer": ids }), d, &mut |x| if x.is_none() { dire(t("Suppression des restes...")) });
        for (id, _, n) in &admin {
            let rates = |m: String| v[*n].restes.iter().filter(|r| r.droits && encore_la(r, &l)).map(|r| (r.clone(), Some(m.clone()))).collect::<Vec<_>>();
            gardes[*n].extend(match r.as_ref().map(|r| r.get(id)) {
                Ok(Some(r)) => elements_de(r).into_iter().filter_map(|g| Some((json_reste(&g[0])?, g[1].as_str().map(String::from)))).collect(),
                // Arrêté en route : une partie est peut-être déjà partie.
                Ok(None) => rates(t(ARRETE)),
                Err(m) => rates(if crate::admin::refuse(m) { t("Tu as refusé l'autorisation de Windows.") } else { m.clone() }),
            });
            if let Some(f) = sauvegarde(d, id) {
                let _ = std::fs::remove_file(f.join("demande.json"));
            }
        }
    }
    // Ce qui est vraiment parti, pas ce qui était demandé.
    for (ici, n) in notes {
        if tard(&v[n]) {
            gardes[n].extend(moitie(&v[n], false, &l, &ici));
        }
        let _ = noter(&ici, &infos(&v[n], &gardes[n]));
    }
    gardes
}
/// Relancé avec l'autorisation de Windows. Ne croit personne : tout est cherché et vérifié à nouveau.
pub fn regler_admin(v: &Value, d: &Dossier) -> Rendu<Value> {
    let compte = pc::COMPTE.read().unwrap_or_else(|e| e.into_inner()).clone();
    // Avec le compte de quelqu'un d'autre, on ne verrait ni ses programmes ni sa Corbeille : on ne touche à rien.
    if !compte.is_empty() && compte != pc::sid() {
        return Err(t(AUTRE_COMPTE));
    }
    let l = lieux(d);
    if let Some(id) = v["remettre"].as_str() {
        // Seulement depuis le coffre : le dossier du compte n'est même pas regardé.
        return agir_ici(&l, &format!("remettre {id}"), || coffre::ouvrir(id, &l).and_then(|c| supprimer::remettre(&c.dossier, true, &l))).map(|r| retour_json(&r));
    }
    if !v["effacer"].is_null() {
        // Seulement les vieilles, quoi que dise la ligne de commande.
        let rates = agir_ici(&l, "effacer de vieilles sauvegardes", || Ok(elements_de(&v["effacer"]).into_iter().map(mot).filter(|id| vieille(id)).filter_map(|id| coffre::effacer(&id, &l).err()).collect::<Vec<_>>()))?;
        return Ok(json!(rates));
    }
    // Toutes les demandes d'abord, tenues ouvertes jusqu'au bout : une seule changée, et rien ne commence.
    let mut demandes = vec![];
    for x in elements_de(&v["supprimer"]) {
        let Some((id, ici)) = x[0].as_str().and_then(|id| Some((id.to_string(), sauvegarde(d, id)?))) else { continue };
        let Ok((tenu, o)) = lire_tenu(&ici.join("demande.json")) else { continue };
        if x[1].as_str() != Some(empreinte(&o).as_str()) {
            return Err(t("La demande a été changée après ton accord : rien n'a été supprimé avec l'autorisation de Windows."));
        }
        let lue: Value = serde_json::from_slice(&o).unwrap_or_default();
        let Some(e) = de_json(&lue["programme"]) else { continue };
        let restes = elements_de(&lue["restes"]).into_iter().filter_map(json_reste).collect();
        demandes.push((id, ici, Demande { e, forcer: vrai(&lue["forcer"]), restes }, tenu));
    }
    let faits = demandes.iter().map(|(id, ici, x, _)| (id.clone(), moitie(x, true, &l, ici).iter().map(|(r, m)| json!([reste_json(r), m])).collect())).collect();
    Ok(Value::Object(faits))
}
fn retour_json(r: &Retour) -> Value {
    json!({ "remis": r.remis, "laisses": r.laisses, "rates": r.rates, "reinstalle": r.reinstalle })
}
fn json_retour(v: &Value) -> Retour {
    Retour {
        remis: v["remis"].as_u64().unwrap_or(0) as usize,
        laisses: elements_de(&v["laisses"]).into_iter().map(mot).collect(),
        rates: elements_de(&v["rates"]).into_iter().map(|x| (mot(&x[0]), mot(&x[1]))).collect(),
        reinstalle: vrai(&v["reinstalle"]),
    }
}
/// À part. Ce qui est au compte d'abord, puis le reste avec l'autorisation. Une moitié ratée n'arrête pas l'autre ; tant que tout n'est pas revenu, « Remettre » reste.
fn tout_remettre(id: &str, d: &Dossier) -> Rendu<Retour> {
    let l = lieux(d);
    let ici = sauvegarde(d, id).filter(|f| f.is_dir()).ok_or_else(|| t("Cette sauvegarde n'est plus là."))?;
    let [compte, tout] = supprimer::a_remettre(&ici, &l);
    let mut r = Retour::default();
    if compte {
        r = agir_ici(&l, &format!("remettre {id}"), || supprimer::remettre(&ici, false, &l)).unwrap_or_else(|m| Retour { rates: vec![(String::new(), m)], ..Default::default() });
    }
    if tout && !r.reinstalle {
        match avec_droits(json!({ "remettre": id }), d, &mut |_| {}) {
            Ok(v) => {
                let x = json_retour(&v);
                r.remis += x.remis;
                r.laisses.extend(x.laisses);
                r.rates.extend(x.rates);
                r.reinstalle = x.reinstalle;
            }
            Err(m) if crate::admin::refuse(&m) => r.rates.push((String::new(), t(if compte { "Tu as refusé l'autorisation de Windows : seul ce qui est à ton compte est remis." } else { "Tu as refusé l'autorisation de Windows." }))),
            Err(m) => r.rates.push((String::new(), m)),
        }
    }
    if r.rates.is_empty() && !r.reinstalle {
        let mut v = lire_infos(&ici);
        v["remis"] = json!(crate::dates::ici());
        noter(&ici, &v)?;
    }
    Ok(r)
}
fn lire_infos(ici: &Path) -> Value {
    std::fs::read_to_string(ici.join("infos.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}
/// Au-delà, la personne se serait aperçue qu'il manque quelque chose.
const VIEILLE: i64 = 30 * 24 * 3600;
/// Le début de son nom est l'heure où elle a été faite.
fn vieille(id: &str) -> bool {
    id.split('-').next().and_then(|q| q.parse::<i64>().ok()).is_some_and(|q| q > 0 && crate::donnees::maintenant() - q > VIEILLE)
}
/// Une sauvegarde, ses deux moitiés ensemble.
#[derive(Clone, Debug, PartialEq)]
struct Poids {
    id: String,
    octets: u64,
    /// Une moitié est dans le coffre : l'effacer demande l'autorisation.
    coffre: bool,
    /// Faite par un autre compte, ou avant qu'Opti Monor change de dossier.
    ailleurs: bool,
}
fn poids(d: &Dossier, l: &Lieux) -> Vec<Poids> {
    let mut v: Vec<Poids> = coffre::liste(l).into_iter().map(|(id, octets)| Poids { id, octets, coffre: true, ailleurs: true }).collect();
    for e in std::fs::read_dir(sauvegardes(d)).into_iter().flatten().flatten() {
        let id = e.file_name().to_string_lossy().to_string();
        let Some(ici) = sauvegarde(d, &id) else { continue };
        let octets = std::fs::read_dir(ici).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum::<u64>();
        match v.iter_mut().find(|x| x.id == id) {
            Some(x) => (x.octets, x.ailleurs) = (x.octets + octets, false),
            None => v.push(Poids { id, octets, coffre: false, ailleurs: false }),
        }
    }
    v
}
/// À part. Rend combien sont effacées, et ce qui a empêché les autres.
fn effacer_vieilles(v: &[Poids], d: &Dossier) -> (usize, Option<String>) {
    let l = lieux(d);
    // Une ligne de commande a une fin : les autres partiront la fois d'après.
    let v: Vec<&Poids> = v.iter().filter(|x| vieille(&x.id)).take(800).collect();
    let ids: Vec<&str> = v.iter().filter(|x| x.coffre).map(|x| x.id.as_str()).collect();
    let mut panne = None;
    if !ids.is_empty() {
        match avec_droits(json!({ "effacer": ids }), d, &mut |_| {}) {
            Ok(r) => panne = elements_de(&r).first().map(|m| phrase(&mot(m))),
            Err(m) => panne = Some(if crate::admin::refuse(&m) { t("Tu as refusé l'autorisation de Windows.") } else { phrase(&m) }),
        }
    }
    let mut n = 0;
    for x in v {
        // La moitié du compte dit de quoi il s'agit : elle ne part pas avant l'autre.
        if x.coffre && coffre::existe(&x.id, &l) {
            continue;
        }
        let ici = sauvegarde(d, &x.id).filter(|f| std::fs::symlink_metadata(f).is_ok_and(|m| m.is_dir()));
        let Some(ici) = ici else { n += x.coffre as usize; continue };
        // Nos fichiers seulement, puis le dossier s'il est vide.
        for f in ["registre-compte.reg", "taches-compte.txt", "programme-compte.txt", "droits-compte.txt", "demande.json", "infos.json"] {
            let _ = std::fs::remove_file(ici.join(f));
        }
        match std::fs::remove_dir(&ici) {
            Ok(()) => n += 1,
            Err(e) => panne = panne.or(Some(e.to_string())),
        }
    }
    (n, panne)
}
/// Une suppression passée, qui peut se remettre.
struct Ancienne {
    id: String,
    infos: Value,
    /// Il y a du registre, un service ou une tâche à remettre.
    a_remettre: bool,
}
fn anciennes(d: &Dossier, l: &Lieux) -> Vec<Ancienne> {
    let mut v: Vec<Ancienne> = std::fs::read_dir(sauvegardes(d)).into_iter().flatten().flatten().filter_map(|e| {
        let id = e.file_name().to_string_lossy().to_string();
        let ici = sauvegarde(d, &id)?;
        let infos = lire_infos(&ici);
        let partis = ["registre", "services", "taches", "corbeille"].iter().any(|k| infos[*k].as_u64().unwrap_or(0) > 0);
        // Une suppression ratée, ou coupée au milieu, compte aussi : ce qui est sauvegardé est peut-être déjà parti.
        let a_remettre = supprimer::a_remettre(&ici, l).contains(&true);
        (a_remettre || (partis && !mot(&infos["nom"]).is_empty())).then_some(Ancienne { a_remettre, id, infos })
    }).collect();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

// ------------------------------------------------------------------- La vue ------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Tri {
    #[default]
    Nom,
    Taille,
    Date,
}
const TRIS: [(Tri, &str); 3] = [(Tri::Nom, "Nom"), (Tri::Taille, "Taille"), (Tri::Date, "Date")];

/// Des programmes qui partent l'un après l'autre.
struct Cours {
    file: VecDeque<Programme>,
    nom: String,
    /// Du Store : Windows le retire lui-même, sans fenêtre.
    boutique: bool,
    /// Le programme encore ouvert qu'on attend.
    ouvert: String,
    arret: Arc<AtomicBool>,
    partis: Vec<Empreinte>,
    /// Ceux qui sont toujours là, et pourquoi.
    restes_la: Vec<(Programme, String)>,
    redemarrer: bool,
}
/// Ce qu'un programme a laissé, et ce qui est coché.
struct Trouve {
    e: Empreinte,
    forcer: bool,
    restes: Restes,
    coches: Vec<bool>,
}
#[derive(Default)]
enum Etape {
    #[default]
    Liste,
    EnCours(Cours),
    Cherche(String),
    Restes(Vec<Trouve>),
}
struct Lecture {
    numero: u64,
    lus: Result<Vec<Programme>, String>,
    anciennes: Vec<Ancienne>,
    poids: Vec<Poids>,
    etiquettes: Vec<(PathBuf, String)>,
}
/// Ce que rend un désinstallateur : le programme, ce qu'on en savait avant, et comment ça a fini.
type Rendue = (Programme, Empreinte, Rendu<Fin>);

#[derive(Default)]
pub struct Vue {
    lus: Option<Vec<Programme>>,
    /// La liste de Windows ne se lit pas : ce qu'il en dit.
    panne: String,
    /// Ceux dont un reste a changé entre la question et la suppression.
    a_revoir: Vec<(Empreinte, bool)>,
    /// Celles du Store : lues ensuite, Windows met un moment à répondre.
    boutique: Vec<Programme>,
    /// Mesurées pour ceux qui n'annoncent rien.
    tailles: HashMap<String, u64>,
    anciennes: Vec<Ancienne>,
    poids: Vec<Poids>,
    etiquettes: Vec<(PathBuf, String)>,
    numero: u64,
    tri: Tri,
    /// « Choisir plusieurs » : les cochés.
    choisis: Option<HashSet<String>>,
    etape: Etape,
}
impl Trouve {
    /// Demandé sans désinstaller : ce ne sont pas que des restes. Si son désinstallateur marche encore, rien n'est coché.
    fn nouveau(e: Empreinte, forcer: bool, restes: Restes) -> Trouve {
        let d_avance = !(forcer && e.programme.retirable());
        Trouve { coches: restes.trouves.iter().map(|x| d_avance && x.niveau == Niveau::Sur).collect(), restes, e, forcer }
    }
    fn avertir(&self) -> Option<Bloc> {
        let p = &self.e.programme;
        self.forcer.then(|| Bloc::Texte(tf(if p.retirable() { "%1 est encore installé, et son désinstallateur est là : mieux vaut passer par lui. Ce que tu cocherais ici est le programme lui-même." } else { "%1 est encore dans la liste de Windows : ce qui est montré ici est le programme lui-même, pas seulement des restes." }, &[&p.nom]), Ton::Alerte))
    }
}
impl Vue {
    fn tous(&self) -> impl Iterator<Item = &Programme> {
        self.lus.iter().flatten().chain(&self.boutique)
    }
    fn trouver(&self, cle: &str) -> Option<&Programme> {
        self.tous().find(|p| p.cle == cle)
    }
    fn taille(&self, p: &Programme) -> Option<u64> {
        p.octets.or_else(|| self.tailles.get(&p.cle).copied())
    }
    pub fn relire(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.numero += 1;
        let n = self.numero;
        c.faire("desinstaller-liste", move || {
            let l = lieux(&d);
            Lecture { numero: n, lus: moteur_programmes::lire(&l), anciennes: anciennes(&d, &l), poids: poids(&d, &l), etiquettes: l.etiquettes }
        });
    }
    /// Les icônes et les tailles qui manquent : la liste est déjà montrée.
    fn completer(&mut self, v: &[Programme], c: &mut Ctx) {
        let chemin = |p: &Programme| if p.icone.is_empty() { None } else { Some(p.icone.clone()) };
        let icones: Vec<String> = v.iter().filter_map(chemin).filter(|i| icone(i).is_err()).collect();
        // Par petits paquets : les premières arrivent tout de suite.
        for paquet in icones.chunks(24) {
            let p = paquet.to_vec();
            c.faire("desinstaller-icones", move || lire_icones(&p));
        }
        let Some(d) = c.dossier() else { return };
        let voulus: Vec<Programme> = v.iter().filter(|p| self.taille(p).is_none()).cloned().collect();
        if voulus.is_empty() {
            return;
        }
        c.faire_suivi("desinstaller-tailles", move |suivi| {
            let l = lieux(&d);
            let v: Vec<(String, PathBuf)> = voulus.iter().filter_map(|p| Some((p.cle.clone(), if p.boutique() { p.dossier.clone()? } else { moteur_programmes::dossiers(p, &l).into_iter().next()?.0 }))).filter(|x| !l.racines.contains(&x.1)).collect();
            let suivi = Mutex::new(suivi.clone());
            dossiers::mesurer(&v, &AtomicBool::new(false), &|cle, n| suivi.lock().unwrap_or_else(|e| e.into_inner()).dire((cle.to_string(), n)));
        });
    }

    fn ligne(&self, p: &Programme, libre: bool) -> Ligne {
        let taille = self.taille(p).map(pc::taille).unwrap_or_default();
        let mut l = Ligne::nouvelle(p.nom.clone(), detail(p)).mots(format!("{} désinstaller supprimer enlever uninstall remove", p.editeur));
        l = match icone(&p.icone) {
            Ok(Some(v)) if !p.icone.is_empty() => l.image(Some(v)),
            _ => l.signe('\u{ECAA}', Ton::Discret),
        };
        if let Some(s) = attention(p) {
            l = l.note(s, Ton::Discret);
        }
        if !taille.is_empty() {
            l = l.droite(Droite::Etat(taille, Ton::Texte));
        }
        // Ce qui ne se désinstalle pas d'ici dit pourquoi, à la place du bouton.
        let refuse = refus::programme(p, &Lieux { nos_noms: vec!["Opti Monor".into()], ..Default::default() });
        if let Some(r) = refuse {
            return l.note(dire_refus(&r), Ton::Discret);
        }
        if !p.retirable() {
            l = l.note(t("Son désinstallateur n'est plus là."), Ton::Alerte);
        }
        if let Some(v) = &self.choisis {
            let oui = v.contains(&p.cle);
            return if p.retirable() { l.droite(Droite::Bascule(Some(oui), tf("Choisir %1", &[&p.nom]), demander("voir-d-choisi", p.cle.clone()))) } else { l.si(false) };
        }
        if p.retirable() {
            l.bouton(B::simple(t("Désinstaller"), demander("d-desinstaller", p.cle.clone())).nom(tf("Désinstaller %1", &[&p.nom])).si(libre))
        } else {
            l.bouton(B::simple(t("Voir ses restes"), demander("d-restes-seuls", p.cle.clone())).nom(tf("Voir les restes de %1", &[&p.nom])).si(libre))
        }
    }
    fn dans_l_ordre(&self) -> Vec<&Programme> {
        let mut v: Vec<&Programme> = self.tous().collect();
        v.sort_by_cached_key(|p| crate::recherche::simple(&p.nom));
        match self.tri {
            Tri::Nom => {}
            Tri::Taille => v.sort_by_key(|p| std::cmp::Reverse(self.taille(p).unwrap_or(0))),
            Tri::Date => v.sort_by_key(|p| std::cmp::Reverse(p.date)),
        }
        v
    }
    fn liste(&self, libre: bool) -> Vec<Partie> {
        let intro = Bloc::Texte(t("Le programme se désinstalle avec son propre outil, puis Opti Monor cherche ce qu'il a laissé et te le montre. Aucun reste n'est supprimé sans ton accord."), Ton::Discret);
        let Some(lus) = &self.lus else { return vec![Partie::nouvelle("", vec![intro, Bloc::Texte(t("Lecture en cours..."), Ton::Texte)])] };
        let mut dit = tf("%1 programme%2", &[&lus.len(), &s(lus.len())]);
        if !self.boutique.is_empty() {
            dit = tf("%1 et %2 du Microsoft Store", &[&dit, &self.boutique.len()]);
        }
        let plusieurs = (t(if self.choisis.is_some() { "Ne plus choisir" } else { "En choisir plusieurs" }), demander("voir-d-choisir", Value::Null));
        let tris = TRIS.iter().enumerate().map(|(i, (x, nom))| Choix::nouveau(t(nom), *x == self.tri, demander("voir-d-tri", i as u64))).collect();
        let lignes = self.dans_l_ordre().into_iter().map(|p| self.ligne(p, libre)).collect();
        if !self.panne.is_empty() {
            return vec![Partie::nouvelle("", vec![intro, Bloc::Texte(tf("Windows n'a pas donné la liste des programmes : %1. Rien ne peut être désinstallé d'ici pour le moment.", &[&dire_panne(&self.panne)]), Ton::Alerte)])];
        }
        let mut v = vec![Partie::nouvelle("", vec![intro, resume(format!("{dit}."), Some(plusieurs), libre), Bloc::Piste(t("Ranger par"), tris), Bloc::Lignes(lignes)])];
        if !self.anciennes.is_empty() || !self.poids.is_empty() {
            let lignes = self.anciennes.iter().map(|a| self.ancienne(a, libre)).collect();
            let mut texte = t("« Remettre » rend le registre, les services et les tâches. Les dossiers et les raccourcis se reprennent dans la Corbeille.");
            if !self.poids.is_empty() {
                texte = format!("{texte} {}", tf("Sauvegardes gardées : %1, %2.", &[&self.poids.len(), &pc::taille(self.poids.iter().map(|x| x.octets).sum())]));
            }
            let mut tete = vec![B::simple(t("Ouvrir la Corbeille"), demander("voir-d-corbeille", Value::Null))];
            if self.vieilles().next().is_some() {
                tete.insert(0, B::simple(t("Effacer les anciennes"), demander("d-effacer", Value::Null)).si(libre));
            }
            v.push(Partie::lignes(t("Restes déjà supprimés"), lignes).texte(texte).tete(tete));
        }
        v
    }
    fn vieilles(&self) -> impl Iterator<Item = &Poids> {
        self.poids.iter().filter(|x| vieille(&x.id))
    }
    /// La question avant d'effacer pour de bon.
    fn effacer(&self) -> Option<Fiche> {
        let n = self.vieilles().count();
        (n > 0).then(|| {
            let mut texte = tf("Elles ont plus de 30 jours et prennent %1. « Remettre » ne pourra plus rien rendre de ces suppressions-là. Elles ne passent pas par la Corbeille : c'est définitif.", &[&pc::taille(self.vieilles().map(|x| x.octets).sum())]);
            if self.vieilles().any(|x| x.ailleurs) {
                texte = format!("{texte}\n{}", t("Certaines viennent peut-être d'un autre compte de ce PC."));
            }
            if self.vieilles().any(|x| x.coffre) {
                texte = format!("{texte}\n{}", t("Windows va te demander l'autorisation."));
            }
            Fiche { titre: tf("Effacer %1 sauvegarde%2 ?", &[&n, &s(n)]), texte, boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Effacer pour de bon"), true, demander("d-effacer-oui", Value::Null))], ..Default::default() }
        })
    }
    fn ancienne(&self, a: &Ancienne, libre: bool) -> Ligne {
        let n = |k: &str| a.infos[k].as_u64().unwrap_or(0) as usize;
        let quoi = [("corbeille", "%1 à la Corbeille"), ("registre", "%1 dans le registre"), ("services", "%1 service%2"), ("taches", "%1 tâche%2")].iter().filter(|x| n(x.0) > 0).map(|x| tf(x.1, &[&n(x.0), &s(n(x.0))])).collect::<Vec<_>>().join(", ");
        let nom = nom_ancien(a);
        let quoi = if quoi.is_empty() { t("suppression arrêtée avant la fin") } else { quoi };
        let quand = a.infos["quand"].as_i64().map(crate::dates::moment).unwrap_or_default();
        let l = Ligne::nouvelle(nom.clone(), [quand, quoi].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" · "));
        match a.infos["remis"].as_i64() {
            Some(q) => l.droite(Droite::Etat(tf("Remis %1", &[&crate::dates::moment(q)]), Ton::Discret)),
            None if a.a_remettre => l.bouton(B::simple(t("Remettre"), demander("d-remettre", a.id.clone())).nom(tf("Remettre les restes de %1", &[&nom])).si(libre)),
            None => l,
        }
    }
    fn en_cours(&self, c: &Cours) -> Vec<Partie> {
        let suite = match c.file.len() {
            0 => String::new(),
            1 => t("Encore un programme après celui-ci."),
            n => tf("Encore %1 programmes après celui-ci.", &[&n]),
        };
        let mut l = Ligne::nouvelle(tf("Désinstallation de %1...", &[&c.nom]), t(if c.boutique { "Windows retire cette application." } else { "Suis ce que demande sa fenêtre. Elle est peut-être derrière une autre." })).signe('\u{E74D}', Ton::Accent);
        if !c.boutique {
            l = l.bouton(B::simple(t("Ne plus attendre"), demander("voir-d-arreter", Value::Null)).aide(t("Rien n'est fermé : Opti Monor arrête seulement d'attendre.")));
        }
        if !c.ouvert.is_empty() {
            l = l.note(tf("Encore ouvert : %1", &[&c.ouvert]), Ton::Discret);
        }
        vec![Partie::nouvelle("", vec![Bloc::Lignes(vec![l]), Bloc::Texte(suite, Ton::Discret)])]
    }
    fn les_restes(&self, v: &[Trouve]) -> Vec<Partie> {
        let forces: Vec<Bloc> = v.iter().filter_map(Trouve::avertir).collect();
        let intro = if forces.is_empty() { "Ce qui est sûr est coché. Le reste ne l'est pas : regarde avant de le cocher. Rien ne part tant que tu n'as pas confirmé, en bas." } else { "Regarde bien avant de cocher. Rien ne part tant que tu n'as pas confirmé, en bas." };
        let mut r = vec![Partie::nouvelle("", forces.into_iter().chain([Bloc::Texte(t(intro), Ton::Discret), Bloc::Texte(t(OU), Ton::Discret)]).collect())];
        for (i, x) in v.iter().enumerate() {
            let nom = &x.e.programme.nom;
            let ceux = |n: Niveau| -> Vec<Ligne> { x.restes.trouves.iter().enumerate().filter(|r| r.1.niveau == n).map(|(j, r)| self.reste(r, x.coches[j], json!([i, j]))).collect() };
            let (surs, doutes) = (ceux(Niveau::Sur), ceux(Niveau::Doute));
            if surs.is_empty() && doutes.is_empty() {
                r.push(Partie::nouvelle(tf("Restes de %1", &[nom]), vec![Bloc::Texte(t("Aucun reste trouvé."), Ton::Texte)]));
            }
            if !surs.is_empty() {
                r.push(Partie::lignes(tf("Restes de %1", &[nom]), surs));
            }
            if !doutes.is_empty() {
                r.push(Partie::lignes(tf("À vérifier pour %1", &[nom]), doutes).texte(t("Opti Monor n'est pas sûr que tu veuilles les supprimer.")));
            }
            if !x.restes.laisses.is_empty() {
                let lignes = x.restes.laisses.iter().map(|(c, r)| Ligne::nouvelle(Lieux { etiquettes: self.etiquettes.clone(), ..Default::default() }.montrer(c), dire_refus(r)).signe('\u{E72E}', Ton::Discret)).collect();
                r.push(Partie::lignes(t("Laissés en place"), lignes));
            }
        }
        r
    }
    fn reste(&self, r: &Reste, coche: bool, place: Value) -> Ligne {
        let (nom, signe) = genre(r.genre);
        let titre = nommer(r, &self.etiquettes);
        let quoi = if r.droits { tf("%1 · Windows demandera l'autorisation", &[&t(nom)]) } else { t(nom) };
        let mut l = Ligne::nouvelle(titre.clone(), r.raisons.iter().map(dire_raison).collect::<Vec<_>>().join(" ")).signe(signe, Ton::Discret).note(quoi, Ton::Discret);
        if let Some(o) = r.octets {
            l = l.droite(Droite::Etat(pc::taille(o), Ton::Texte));
        }
        l.droite(Droite::Bascule(Some(coche), tf("Supprimer %1", &[&titre]), demander("voir-d-coche", place)))
    }
    pub fn parties(&self, e: &Etat) -> Vec<Partie> {
        let libre = super::libre(e);
        match &self.etape {
            Etape::Liste => self.liste(libre),
            Etape::EnCours(c) => self.en_cours(c),
            Etape::Cherche(nom) => vec![Partie::nouvelle("", vec![Bloc::Texte(tf("Recherche de ce que %1 a laissé...", &[nom]), Ton::Texte)])],
            Etape::Restes(v) => self.les_restes(v),
        }
    }
    /// Pour la recherche : la vue elle-même, puis chaque programme.
    pub fn index(&self) -> Vec<Ligne> {
        let v = Ligne::nouvelle(t(TITRE), t("Désinstaller un programme, puis voir et supprimer ce qu'il a laissé : dossiers, registre, services, tâches.")).mots("désinstaller désinstallateur supprimer enlever retirer programme logiciel application restes traces forcer uninstall uninstaller remove program software app leftovers force");
        std::iter::once(v).chain(self.dans_l_ordre().into_iter().map(|p| self.ligne(p, true))).collect()
    }

    /// Ce qui est coché, programme par programme.
    fn demandes(&self) -> Vec<Demande> {
        let Etape::Restes(v) = &self.etape else { return vec![] };
        let mut r: Vec<Demande> = vec![];
        for x in v {
            // Deux programmes peuvent partager un reste : il n'est demandé, compté et supprimé qu'une fois.
            let restes: Vec<Reste> = x.restes.trouves.iter().zip(&x.coches).filter(|c| *c.1 && !r.iter().any(|y| y.restes.iter().any(|y| y.memes(c.0)))).map(|c| c.0.clone()).collect();
            if !restes.is_empty() {
                r.push(Demande { e: x.e.clone(), forcer: x.forcer, restes });
            }
        }
        r
    }
    pub fn pied(&self, libre: bool) -> Option<Pied> {
        if let Etape::Restes(_) = &self.etape {
            let v: Vec<Reste> = self.demandes().into_iter().flat_map(|x| x.restes).collect();
            let octets: u64 = v.iter().filter_map(|r| r.octets).sum();
            let fin = (t(if v.is_empty() { "Terminer" } else { "Tout garder" }), v.is_empty(), demander("voir-d-terminer", Value::Null));
            let mut boutons = vec![fin];
            if !v.is_empty() {
                boutons.push((tf("Supprimer %1 reste%2", &[&v.len(), &s(v.len())]), true, demander("d-restes-supprimer", Value::Null)));
            }
            let texte = if v.is_empty() { t("Rien n'est coché.") } else if octets == 0 { tf("%1 reste%2 coché%2.", &[&v.len(), &s(v.len())]) } else { tf("%1 reste%2 coché%2, %3.", &[&v.len(), &s(v.len()), &pc::taille(octets)]) };
            return Some(Pied { texte, detail: String::new(), boutons, libre });
        }
        let (Etape::Liste, Some(v)) = (&self.etape, &self.choisis) else { return None };
        let n = v.len();
        (n > 0).then(|| Pied { texte: tf("%1 programme%2 choisi%2.", &[&n, &s(n)]), detail: t("Leurs désinstallateurs s'ouvriront l'un après l'autre."), boutons: vec![(t("Annuler"), false, demander("voir-d-choisir", Value::Null)), (t("Désinstaller"), true, demander("d-desinstaller-choisis", Value::Null))], libre })
    }

    // -------------------------------------------------------------- Les questions ------

    fn question(&self, v: &[&Programme]) -> Fiche {
        let [p] = v else {
            let lignes = v.iter().map(|p| Ligne::nouvelle(p.nom.clone(), attention(p).unwrap_or_default()).ton(Ton::Alerte)).collect();
            let boutique = v.iter().any(|p| p.boutique());
            let texte = t("Leurs désinstallateurs vont s'ouvrir l'un après l'autre : réponds à chacun. Opti Monor cherchera ensuite ce qu'ils ont laissé, et te le montrera avant de supprimer quoi que ce soit.");
            let texte = if boutique { format!("{texte}\n{}", t("Ceux du Microsoft Store partent tout de suite, sans fenêtre, avec leurs réglages.")) } else { texte };
            return Fiche { titre: tf("Désinstaller ces %1 programmes ?", &[&v.len()]), texte, blocs: vec![Bloc::Lignes(lignes)], boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Désinstaller"), true, demander("d-desinstaller-oui", Value::Null))], ..Default::default() };
        };
        let texte = if p.boutique() {
            t("Windows va retirer cette application de ton compte tout de suite, avec ses réglages. Elle ne passe pas par la Corbeille.")
        } else {
            t("Son propre désinstallateur va s'ouvrir : suis ce qu'il demande. Opti Monor cherchera ensuite ce qu'il a laissé, et te le montrera avant de supprimer quoi que ce soit.")
        };
        let blocs = attention(p).map(|s| Bloc::Texte(s, Ton::Alerte)).into_iter().collect();
        Fiche { titre: tf("Désinstaller %1 ?", &[&p.nom]), texte, blocs, boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Désinstaller"), true, demander("d-desinstaller-oui", p.cle.clone()))], ..Default::default() }
    }
    /// Exactement ce qui va partir, et où.
    fn confirmer(&self) -> Option<Fiche> {
        let v = self.demandes();
        let tous: Vec<&Reste> = v.iter().flat_map(|x| &x.restes).collect();
        if tous.is_empty() {
            return None;
        }
        let ceux = |g: &[Genre]| -> Vec<Ligne> { tous.iter().filter(|r| g.contains(&r.genre)).map(|r| {
            let mut l = Ligne::nouvelle(nommer(r, &self.etiquettes), t(genre(r.genre).0)).signe(genre(r.genre).1, Ton::Discret);
            if r.niveau == Niveau::Doute {
                l = l.note(r.raisons.iter().map(dire_raison).collect::<Vec<_>>().join(" "), Ton::Alerte);
            }
            r.octets.map_or(l.clone(), |o| l.droite(Droite::Etat(pc::taille(o), Ton::Texte)))
        }).collect() };
        let mut blocs: Vec<Bloc> = vec![];
        if let Etape::Restes(x) = &self.etape {
            blocs.extend(x.iter().filter(|x| x.coches.contains(&true)).filter_map(Trouve::avertir));
        }
        for (titre, g) in [("À la Corbeille", &[Genre::Dossier, Genre::Raccourci][..]), ("Supprimés, après une sauvegarde", &[Genre::Cle, Genre::Demarrage, Genre::Service, Genre::Tache][..])] {
            let l = ceux(g);
            if !l.is_empty() {
                blocs.push(Bloc::Groupe(t(titre)));
                blocs.push(Bloc::Lignes(l));
            }
        }
        let droits = tous.iter().filter(|r| r.droits).count();
        let mut texte = t("Les dossiers et les raccourcis se reprennent dans la Corbeille. Le registre, les services et les tâches se remettent avec « Remettre », en bas de la liste des programmes.");
        if droits > 0 {
            texte = format!("{texte}\n{}", if droits == tous.len() { t("Windows va te demander l'autorisation.") } else { tf("Windows va te demander l'autorisation pour %1 d'entre eux.", &[&droits]) });
        }
        Some(Fiche { titre: tf("Supprimer %1 reste%2 ?", &[&tous.len(), &s(tous.len())]), texte, blocs, boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Supprimer"), true, demander("d-restes-oui", Value::Null))], ..Default::default() })
    }

    /// À la place de la confirmation.
    fn pas_de_place(&self, p: Place) -> Fiche {
        let (texte, blocs) = match p {
            Place::Pleine(d, voulu, reste) => (tf("Ce que tu as coché sur %1 fait %2, et la Corbeille n'y a plus que %3 de libre. Au-delà, Windows effacerait pour de bon ce qu'elle garde de plus vieux. Vide-la, ou décoche un dossier.", &[&d, &pc::taille(voulu), &pc::taille(reste)]), vec![]),
            Place::Jamais(v) => (t("La Corbeille ne peut pas les garder : ils seraient effacés pour de bon. Décoche-les, ou regarde les réglages de la Corbeille."), vec![Bloc::Lignes(v.iter().map(|r| Ligne::nouvelle(nommer(r, &self.etiquettes), if r.octets.is_none() && r.genre == Genre::Dossier { t("Sa taille n'est pas connue.") } else { String::new() }).signe(genre(r.genre).1, Ton::Alerte)).collect())]),
        };
        Fiche { titre: t("Pas assez de place dans la Corbeille"), texte, blocs, boutons: vec![(t("Ouvrir la Corbeille"), false, demander("voir-d-corbeille", Value::Null)), (t("Fermer"), true, Action::FermerVolet)], ..Default::default() }
    }

    // --------------------------------------------------------------- Le déroulé ------

    /// Retour en haut, si c'est bien cette page qui est montrée : on ne l'arrache pas à une autre.
    fn en_haut(c: &mut Ctx) {
        if c.e.page == Page::Applis {
            c.aller(Page::Applis);
        }
    }
    fn occupee(&self) -> bool {
        !matches!(self.etape, Etape::Liste)
    }
    fn suivant(&mut self, c: &mut Ctx) {
        let Etape::EnCours(x) = &mut self.etape else { return };
        let Some(d) = c.dossier() else { return };
        let Some(p) = x.file.pop_front() else { return self.fini(c) };
        (x.nom, x.ouvert, x.boutique) = (p.nom.clone(), String::new(), p.boutique());
        x.arret = Arc::new(AtomicBool::new(false));
        let (arret, fenetre) = (x.arret.clone(), c.messager.fenetre().0 as isize);
        c.faire_suivi("desinstaller-retrait", move |suivi| -> Rendue {
            let l = lieux(&d);
            // Noté avant : après, le registre ne dira plus où il était.
            let e = Empreinte::de(&p, &l);
            let mut avant = String::new();
            let r = if l.faux.is_none() && a_blanc() {
                effet(&format!("désinstaller {}", p.nom), || Ok::<_, String>(())).map(|_| Fin::Parti)
            } else {
                retrait::lancer(&p, &l, fenetre, &arret, &mut |nom| {
                    if nom != avant {
                        avant = nom.into();
                        suivi.dire(avant.clone());
                    }
                })
            };
            (p, e, r)
        });
    }
    /// Tous sont passés : chercher ce qu'ont laissé ceux qui sont partis.
    fn fini(&mut self, c: &mut Ctx) {
        let Etape::EnCours(x) = std::mem::take(&mut self.etape) else { return };
        self.choisis = None;
        if let Some((p, m)) = x.restes_la.first() {
            // Un seul demandé : on propose la suite. Plusieurs : la liste de ceux qui restent.
            let seul = x.partis.is_empty() && x.restes_la.len() == 1 && !p.boutique();
            let mut boutons = vec![(t("Fermer"), !seul, Action::FermerVolet)];
            if seul {
                boutons.push((t("Voir ses restes quand même"), false, demander("d-restes-seuls", p.cle.clone())));
                boutons.push((t("Réessayer"), true, demander("d-desinstaller-oui", p.cle.clone())));
            }
            let titre = if x.restes_la.len() == 1 { tf("%1 est toujours installé", &[&p.nom]) } else { tf("%1 programmes sont toujours installés", &[&x.restes_la.len()]) };
            let texte = if x.restes_la.len() == 1 { m.clone() } else { String::new() };
            let blocs = if x.restes_la.len() == 1 { vec![] } else { vec![Bloc::Lignes(x.restes_la.iter().map(|(p, m)| Ligne::nouvelle(p.nom.clone(), m.clone())).collect())] };
            c.fiche(Fiche { titre, texte, blocs, boutons, ..Default::default() });
        }
        if x.redemarrer {
            c.dire(t("Un redémarrage de Windows finira la désinstallation."));
        }
        let (boutique, partis): (Vec<Empreinte>, Vec<Empreinte>) = x.partis.into_iter().partition(|e| e.programme.boutique());
        if partis.is_empty() {
            if let Some(e) = boutique.first() {
                c.dire(if boutique.len() == 1 { tf("%1 est désinstallé.", &[&e.programme.nom]) } else { tf("%1 programmes sont désinstallés.", &[&boutique.len()]) });
            }
            return self.relire(c);
        }
        self.chercher(partis.iter().map(|e| e.programme.nom.clone()).collect(), false, c, |_| partis);
    }
    fn chercher(&mut self, noms: Vec<String>, forcer: bool, c: &mut Ctx, lesquels: impl FnOnce(&Lieux) -> Vec<Empreinte> + Send + 'static) {
        let Some(d) = c.dossier() else { return };
        self.etape = Etape::Cherche(noms.join(", "));
        Self::en_haut(c);
        c.faire("desinstaller-restes", move || {
            let (l, non) = (lieux(&d), AtomicBool::new(false));
            // Pendant un essai sur le vrai PC, rien n'a été désinstallé : on montre quand même.
            let forcer = forcer || (a_blanc() && l.faux.is_none());
            lesquels(&l).into_iter().map(|e| (restes::chercher(&e, &l, forcer, &non), e, forcer)).collect::<Vec<_>>()
        });
    }

    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let cle = v.as_str().unwrap_or("");
        match quoi {
            "voir-d-tri" => self.tri = TRIS[(v.as_u64().unwrap_or(0) as usize).min(TRIS.len() - 1)].0,
            "voir-d-choisir" => self.choisis = if self.choisis.is_some() { None } else { Some(HashSet::new()) },
            "voir-d-choisi" => {
                if let Some(x) = &mut self.choisis {
                    if !x.remove(cle) {
                        x.insert(cle.into());
                    }
                }
            }
            "d-desinstaller" => {
                if let Some(p) = self.trouver(cle).filter(|p| p.retirable()) {
                    c.fiche(self.question(&[p]));
                }
            }
            "d-desinstaller-choisis" => {
                let ordre = self.dans_l_ordre();
                let v: Vec<&Programme> = ordre.into_iter().filter(|p| self.choisis.as_ref().is_some_and(|x| x.contains(&p.cle))).collect();
                if !v.is_empty() {
                    c.fiche(self.question(&v));
                }
            }
            "d-desinstaller-oui" => {
                c.fermer_fiche();
                if self.occupee() {
                    return;
                }
                // Une clé : celui-là. Sinon, ceux qui sont choisis.
                let voulus = |p: &&Programme| p.retirable() && if cle.is_empty() { self.choisis.as_ref().is_some_and(|x| x.contains(&p.cle)) } else { p.cle == cle };
                let file: VecDeque<Programme> = self.dans_l_ordre().into_iter().filter(voulus).cloned().collect();
                if file.is_empty() {
                    return;
                }
                self.etape = Etape::EnCours(Cours { file, nom: String::new(), boutique: false, ouvert: String::new(), arret: Default::default(), partis: vec![], restes_la: vec![], redemarrer: false });
                Self::en_haut(c);
                self.suivant(c);
            }
            "voir-d-arreter" => {
                if let Etape::EnCours(x) = &mut self.etape {
                    x.arret.store(true, Ordering::Relaxed);
                    // Ceux d'après ne partent pas non plus : elle a voulu arrêter.
                    x.file.clear();
                }
            }
            "d-restes-seuls" => {
                c.fermer_fiche();
                let Some(p) = self.trouver(cle).filter(|p| !p.boutique()).cloned() else { return };
                if !self.occupee() {
                    self.chercher(vec![p.nom.clone()], true, c, move |l| vec![Empreinte::de(&p, l)]);
                }
            }
            "voir-d-coche" => {
                let n = |i: usize| v[i].as_u64().unwrap_or(u64::MAX) as usize;
                if let Etape::Restes(x) = &mut self.etape {
                    if let Some(b) = x.get_mut(n(0)).and_then(|x| x.coches.get_mut(n(1))) {
                        *b = !*b;
                    }
                }
            }
            "voir-d-terminer" => {
                self.etape = Etape::Liste;
                Self::en_haut(c);
                self.relire(c);
            }
            // La Corbeille d'abord : si elle ne peut pas tout garder, la question ne se pose même pas.
            "d-restes-supprimer" => {
                let (v, Some(d)) = (self.demandes(), c.dossier()) else { return };
                c.faire("desinstaller-place", move || {
                    let r = place(&v.iter().flat_map(|x| &x.restes).collect::<Vec<_>>(), &lieux(&d));
                    (v, r)
                });
            }
            "d-revoir" => {
                c.fermer_fiche();
                let v = std::mem::take(&mut self.a_revoir);
                if !v.is_empty() && !self.occupee() {
                    let forcer = v.iter().any(|x| x.1);
                    self.chercher(v.iter().map(|x| x.0.programme.nom.clone()).collect(), forcer, c, move |_| v.into_iter().map(|x| x.0).collect());
                }
            }
            "d-restes-oui" => {
                c.fermer_fiche();
                let (v, Some(d)) = (self.demandes(), c.dossier()) else { return };
                if v.is_empty() {
                    return;
                }
                c.occuper(&t("Suppression des restes..."));
                c.faire_suivi("desinstaller-supprimes", move |x| {
                    let gardes = tout_supprimer(&v, &d, &mut |s| x.dire(crate::app::Phrase(s)));
                    (v, gardes)
                });
            }
            "d-remettre" => {
                if let Some(a) = self.anciennes.iter().find(|a| a.id == cle) {
                    let nom = nom_ancien(a);
                    c.fiche(Fiche {
                        titre: tf("Remettre les restes de %1 ?", &[&nom]),
                        texte: t("Le registre, les services et les tâches supprimés reviennent comme avant. Ce qui existe déjà n'est pas touché. Windows peut te demander l'autorisation. Un service ne repart qu'au prochain démarrage de Windows. Les dossiers et les raccourcis se reprennent dans la Corbeille."),
                        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Remettre"), true, demander("d-remettre-oui", a.id.clone()))],
                        ..Default::default()
                    });
                }
            }
            "d-effacer" => {
                if let Some(f) = self.effacer() {
                    c.fiche(f);
                }
            }
            "d-effacer-oui" => {
                c.fermer_fiche();
                let (v, Some(d)) = (self.vieilles().cloned().collect::<Vec<_>>(), c.dossier()) else { return };
                if !v.is_empty() {
                    c.occuper(&t("Effacement des sauvegardes..."));
                    c.faire("desinstaller-effacees", move || effacer_vieilles(&v, &d));
                }
            }
            "d-remettre-oui" => {
                c.fermer_fiche();
                let (id, Some(d)) = (cle.to_string(), c.dossier()) else { return };
                c.occuper(&t("Remise en place..."));
                c.faire("desinstaller-remis", move || tout_remettre(&id, &d));
            }
            "voir-d-corbeille" => {
                let d = c.dossier();
                c.faire("d-corbeille-ouverte", move || crate::compagnons::ouvrir_la_corbeille(d.as_ref()));
            }
            _ => {}
        }
    }
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "d-corbeille-ouverte" => {
                if let Some(Err(e)) = prendre::<Rendu<()>>(r) {
                    c.dire(tf("Impossible d'ouvrir %1 : %2", &[&t("la Corbeille"), &e]));
                }
            }
            "desinstaller-liste" => {
                let Some(l) = prendre::<Lecture>(r).filter(|l| l.numero == self.numero) else { return };
                let (lus, panne) = l.lus.map_or_else(|m| (vec![], m), |v| (v, String::new()));
                self.completer(&lus, c);
                (self.lus, self.panne, self.anciennes, self.poids, self.etiquettes) = (Some(lus), panne, l.anciennes, l.poids, l.etiquettes);
                let (n, Some(d)) = (l.numero, c.dossier()) else { return };
                c.faire("desinstaller-boutique", move || (n, if lieux(&d).faux.is_some() { vec![] } else { boutique::lire().unwrap_or_default() }));
            }
            "desinstaller-boutique" => {
                if let Some((_, v)) = prendre::<(u64, Vec<Programme>)>(r).filter(|x| x.0 == self.numero) {
                    self.completer(&v, c);
                    self.boutique = v;
                    // Ceux qui sont partis entre-temps ne sont plus choisis.
                    let la: HashSet<String> = self.tous().map(|p| p.cle.clone()).collect();
                    if let Some(x) = &mut self.choisis {
                        x.retain(|c| la.contains(c));
                    }
                }
            }
            "desinstaller-icones" => {
                if let Some(v) = prendre::<Icones>(r) {
                    garder_icones(v);
                }
            }
            "+desinstaller-tailles" => {
                if let Some((cle, n)) = prendre::<(String, u64)>(r) {
                    self.tailles.insert(cle, n);
                }
            }
            "+desinstaller-retrait" => {
                if let (Etape::EnCours(x), Some(s)) = (&mut self.etape, prendre::<String>(r)) {
                    x.ouvert = s;
                }
            }
            "desinstaller-retrait" => {
                let Etape::EnCours(x) = &mut self.etape else { return };
                match prendre::<Rendue>(r) {
                    Some((_, e, Ok(Fin::Parti))) => x.partis.push(e),
                    Some((_, e, Ok(Fin::Redemarrer))) => {
                        x.redemarrer = true;
                        x.partis.push(e);
                    }
                    Some((p, _, Ok(Fin::Encore))) => x.restes_la.push((p, t("Son désinstallateur s'est fermé sans l'enlever : annulé, ou en panne."))),
                    Some((p, _, Ok(Fin::Arrete))) => x.restes_la.push((p, t("Opti Monor n'attend plus. Si sa fenêtre est encore ouverte, tu peux finir : la liste se mettra à jour au retour sur cette page."))),
                    Some((p, _, Err(m))) => x.restes_la.push((p, tf("Son désinstallateur ne s'est pas ouvert : %1.", &[&dire_panne(&m)]))),
                    // Arrêté brusquement.
                    None => x.file.clear(),
                }
                self.suivant(c);
            }
            "desinstaller-restes" => {
                let Some(v) = prendre::<Vec<(Result<Restes, Refus>, Empreinte, bool)>>(r) else {
                    self.etape = Etape::Liste;
                    return;
                };
                let mut trouves = vec![];
                for (r, e, forcer) in v {
                    match r {
                        Ok(r) => trouves.push(Trouve::nouveau(e, forcer, r)),
                        Err(x) => c.dire(format!("{} : {}", e.programme.nom, dire_refus(&x))),
                    }
                }
                let vide = trouves.iter().all(|x| x.restes.trouves.is_empty() && x.restes.laisses.is_empty());
                if vide {
                    self.etape = Etape::Liste;
                    if let [x] = &trouves[..] {
                        c.dire(tf("%1 : aucun reste trouvé.", &[&x.e.programme.nom]));
                    } else if !trouves.is_empty() {
                        c.dire(t("Aucun reste trouvé."));
                    }
                    self.relire(c);
                } else {
                    if c.e.page != Page::Applis {
                        c.dire(t("Les restes t'attendent dans Applis, « Désinstaller »."));
                    }
                    self.etape = Etape::Restes(trouves);
                }
            }
            "desinstaller-place" => {
                let Some((v, r)) = prendre::<(Vec<Demande>, Option<Place>)>(r) else { return };
                // Une case a bougé pendant ce temps : la réponse n'est plus la bonne, et la personne redemandera.
                if v != self.demandes() {
                    return;
                }
                if let Some(f) = match r {
                    Some(p) => Some(self.pas_de_place(p)),
                    None => self.confirmer(),
                } {
                    c.fiche(f);
                }
            }
            "desinstaller-supprimes" => {
                c.liberer();
                self.etape = Etape::Liste;
                self.relire(c);
                Self::en_haut(c);
                let Some((v, gardes)) = prendre::<(Vec<Demande>, Vec<Vec<Garde>>)>(r) else { return c.dire(t(ARRETE)) };
                let faits = v.iter().map(|x| x.restes.len()).sum::<usize>().saturating_sub(gardes.iter().map(Vec::len).sum());
                let change = dire_refus(&Refus::Change);
                self.a_revoir = v.iter().zip(&gardes).filter(|x| x.1.iter().any(|g| g.1.as_ref() == Some(&change))).map(|x| (x.0.e.clone(), x.0.forcer)).collect();
                let gardes: Vec<(Reste, String)> = gardes.into_iter().flatten().filter_map(|(r, m)| Some((r, m?))).collect();
                let phrase = if faits == 0 { t("Aucun reste n'a été supprimé.") } else { tf("%1 reste%2 supprimé%2.", &[&faits, &s(faits)]) };
                if gardes.is_empty() {
                    return c.dire(phrase);
                }
                let revoir = !self.a_revoir.is_empty();
                let mut boutons = vec![(t("Fermer"), !revoir, Action::FermerVolet)];
                if revoir {
                    boutons.push((t("Regarder à nouveau"), true, demander("d-revoir", Value::Null)));
                }
                let lignes = gardes.iter().map(|(r, m)| Ligne::nouvelle(nommer(r, &self.etiquettes), m.clone()).signe(genre(r.genre).1, Ton::Discret)).collect();
                c.fiche(Fiche { titre: tf("%1 reste%2 toujours là", &[&gardes.len(), &s(gardes.len())]), texte: phrase, blocs: vec![Bloc::Lignes(lignes)], boutons, ..Default::default() });
            }
            "desinstaller-effacees" => {
                c.liberer();
                self.relire(c);
                let Some((n, panne)) = prendre::<(usize, Option<String>)>(r) else { return c.dire(t(ARRETE)) };
                let fait = if n == 0 { t("Aucune sauvegarde n'a été effacée.") } else { tf("%1 sauvegarde%2 effacée%2.", &[&n, &s(n)]) };
                c.dire(panne.map_or(fait.clone(), |m| format!("{fait} {}.", m.trim_end_matches('.'))));
            }
            "desinstaller-remis" => {
                c.liberer();
                self.relire(c);
                match prendre::<Rendu<Retour>>(r) {
                    None => c.dire(t(ARRETE)),
                    Some(Err(m)) => c.dire(format!("{} {}.", t("Tout n'a pas été remis."), phrase(&m))),
                    Some(Ok(r)) => match bilan(&r) {
                        Ok(s) => c.dire(s),
                        Err(f) => c.fiche(f),
                    },
                }
            }
            _ => {}
        }
    }
}
/// Les phrases du moteur commencent en minuscule : elles se lisent après deux points.
fn phrase(m: &str) -> String {
    let m = dire_panne(m);
    m.chars().next().into_iter().flat_map(char::to_uppercase).chain(m.chars().skip(1)).collect()
}
/// Une suppression coupée tout au début n'a pas de nom.
fn nom_ancien(a: &Ancienne) -> String {
    Some(mot(&a.infos["nom"])).filter(|n| !n.is_empty()).unwrap_or_else(|| t("Un programme"))
}
/// Ce que « Remettre » a fait : une phrase si tout est revenu, une fiche s'il y a quelque chose à savoir.
fn bilan(r: &Retour) -> Result<String, Fiche> {
    let fiche = |titre, texte, lignes: Vec<Ligne>| Fiche { titre, texte, blocs: if lignes.is_empty() { vec![] } else { vec![Bloc::Lignes(lignes)] }, boutons: vec![(t("Fermer"), true, Action::FermerVolet)], ..Default::default() };
    if r.reinstalle {
        return Err(fiche(t("Rien n'a été remis"), t("Ce programme a été réinstallé depuis. Remettre ses anciens restes par-dessus pourrait l'abîmer."), vec![]));
    }
    let lignes: Vec<Ligne> = r.rates.iter().map(|(n, m)| {
        let m = format!("{}.", phrase(m).trim_end_matches('.'));
        // Une panne de toute une moitié n'a pas de nom : la phrase se suffit.
        if n.is_empty() { Ligne::nouvelle(m, String::new()) } else { Ligne::nouvelle(n.clone(), m) }.signe('\u{E7BA}', Ton::Alerte)
    }).chain(r.laisses.iter().map(|n| Ligne::nouvelle(n.clone(), t("Déjà là, et différent : laissé tel quel.")).signe('\u{E72E}', Ton::Discret))).collect();
    if !r.rates.is_empty() {
        return Err(fiche(t("Tout n'a pas été remis."), t("Tu peux recommencer avec « Remettre » : ce qui est déjà revenu n'est pas touché."), lignes));
    }
    if !lignes.is_empty() {
        return Err(fiche(t("Remis, sauf ce qui existait déjà"), t("Le reste est dans la Corbeille."), lignes));
    }
    Ok(t("Le registre, les services et les tâches sont remis. Le reste est dans la Corbeille."))
}
/// Pourquoi la Corbeille ne peut pas tout garder.
#[derive(Debug, PartialEq)]
enum Place {
    /// Le disque, ce qu'il faudrait, et ce qui reste.
    Pleine(String, u64, u64),
    /// Ceux-là ne peuvent pas y aller du tout.
    Jamais(Vec<Reste>),
}
/// À part : Windows met parfois un moment à compter ce que contient la Corbeille.
fn place(v: &[&Reste], l: &Lieux) -> Option<Place> {
    let tous: Vec<(&Path, Option<u64>)> = v.iter().filter_map(|r| match r.genre {
        Genre::Dossier => Some((Path::new(&r.chemin), r.octets)),
        Genre::Raccourci => Some((Path::new(&r.chemin), Some(0))),
        _ => None,
    }).collect();
    let sur = |d: &str, p: &Path| p.to_string_lossy().get(..d.len()).is_some_and(|x| x.eq_ignore_ascii_case(d));
    match corbeille::prete(&tous, l) {
        Ok(()) => None,
        Err(Refus::Place(d)) => {
            let voulu: u64 = tous.iter().filter(|x| sur(&d, x.0)).filter_map(|x| x.1).sum();
            let reste = tous.iter().find(|x| sur(&d, x.0)).and_then(|x| corbeille::place(x.0, l).ok()).map_or(0, |p| p.capacite.saturating_sub(p.pris));
            Some(Place::Pleine(d, voulu, reste))
        }
        Err(_) => Some(Place::Jamais(v.iter().filter(|r| tous.iter().any(|x| x.0 == Path::new(&r.chemin) && corbeille::prete(&[*x], l) == Err(Refus::Corbeille))).map(|r| (*r).clone()).collect())),
    }
}
/// Le titre de la recherche qui emmène à cette vue.
pub const TITRE: &str = "Désinstaller un programme";

pub const TEXTES: &[(&str, &str)] = &[
    ("%1 (%2 raccourcis)", "%1 (%2 shortcuts)"),
    ("%1 : aucun reste trouvé.", "%1: no leftovers found."),
    ("%1 dans le registre", "%1 in the registry"),
    ("%1 est désinstallé.", "%1 is uninstalled."),
    ("%1 est ouvert et s'y trouve : ferme-le d'abord.", "%1 is open and lives there: close it first."),
    ("%1 est toujours installé", "%1 is still installed"),
    ("%1 et %2 du Microsoft Store", "%1 and %2 from the Microsoft Store"),
    ("%1 programme%2", "%1 program%2"),
    ("%1 programme%2 choisi%2.", "%1 program%2 chosen."),
    ("%1 programmes sont désinstallés.", "%1 programs are uninstalled."),
    ("%1 programmes sont toujours installés", "%1 programs are still installed"),
    ("%1 reste%2 coché%2.", "%1 leftover%2 ticked."),
    ("%1 reste%2 coché%2, %3.", "%1 leftover%2 ticked, %3."),
    ("%1 reste%2 supprimé%2.", "%1 leftover%2 deleted."),
    ("%1 reste%2 toujours là", "%1 leftover%2 still there"),
    ("%1 service%2", "%1 service%2"),
    ("%1 tâche%2", "%1 task%2"),
    ("%1 · Windows demandera l'autorisation", "%1 · Windows will ask for permission"),
    ("%1 à la Corbeille", "%1 in the Recycle Bin"),
    ("%1, encore installé, porte presque le même nom.", "%1, still installed, has almost the same name."),
    ("%1, encore installé, s'en sert.", "%1, still installed, uses it."),
    ("Aucun reste n'a été supprimé.", "No leftovers were deleted."),
    ("Aucun reste trouvé.", "No leftovers found."),
    ("C'est Opti Monor.", "This is Opti Monor."),
    ("C'est son lanceur de jeux qui le désinstalle.", "Its game launcher uninstalls it."),
    ("C'est un lien vers un autre endroit.", "It is a link to another place."),
    ("Ce chemin n'est pas un dossier ordinaire de ce PC.", "This path is not an ordinary folder on this PC."),
    ("Ce qu'il ouvre est encore là.", "What it opens is still there."),
    ("Ce qui est sûr est coché. Le reste ne l'est pas : regarde avant de le cocher. Rien ne part tant que tu n'as pas confirmé, en bas.", "What is certain is ticked. The rest is not: look before you tick it. Nothing goes until you confirm, at the bottom."),
    ("Cette sauvegarde n'est plus là.", "This backup is no longer there."),
    ("Ceux du Microsoft Store partent tout de suite, sans fenêtre, avec leurs réglages.", "Those from the Microsoft Store go right away, without a window, along with their settings."),
    ("Choisir %1", "Choose %1"),
    ("Contient l'adresse de son dossier.", "Contains the address of its folder."),
    ("D'autres programmes en ont peut-être besoin pour s'ouvrir.", "Other programs may need it to open."),
    ("D'autres programmes peuvent en avoir besoin.", "Other programs may need it."),
    ("Date", "Date"),
    ("Dossier", "Folder"),
    ("Démarrage automatique", "Automatic startup"),
    ("Désinstallation de %1...", "Uninstalling %1..."),
    ("Désinstaller %1", "Uninstall %1"),
    ("Désinstaller ces %1 programmes ?", "Uninstall these %1 programs?"),
    ("Désinstaller un programme", "Uninstall a program"),
    ("Désinstaller un programme, puis voir et supprimer ce qu'il a laissé : dossiers, registre, services, tâches.", "Uninstall a program, then see and delete what it left behind: folders, registry, services, tasks."),
    ("En choisir plusieurs", "Choose several"),
    ("Encore %1 programmes après celui-ci.", "%1 more programs after this one."),
    ("Encore ouvert : %1", "Still open: %1"),
    ("Encore un programme après celui-ci.", "One more program after this one."),
    ("Il contient peut-être quelque chose à toi (%1).", "It may contain something of yours (%1)."),
    ("Il contient un fichier de pilote.", "It contains a driver file."),
    ("Il contient un lien vers un autre endroit.", "It contains a link to another place."),
    ("Il contient une bibliothèque de jeux.", "It contains a game library."),
    ("Il est dans tes dossiers à toi.", "It is in your own folders."),
    ("Il est encore installé.", "It is still installed."),
    ("Il fait partie de Windows.", "It is part of Windows."),
    ("Il n'est plus là, ou plus rien ne prouve que c'est à ce programme.", "It is gone, or nothing proves any more that it belongs to this program."),
    ("Il va avec un appareil de ton PC : sans lui, l'appareil peut moins bien marcher.", "It goes with a device on your PC: without it, the device may not work as well."),
    ("L'autorisation vient d'un autre compte que le tien : ce qui est à tout le PC a été laissé en place.", "The permission comes from an account other than yours: what belongs to the whole PC was left in place."),
    ("La Corbeille ne peut pas le garder : il serait effacé pour de bon.", "The Recycle Bin cannot hold it: it would be erased for good."),
    ("Laissés en place", "Left in place"),
    ("Le dossier de son éditeur, vide.", "Its publisher's folder, empty."),
    ("Le programme a dit à Windows qu'il était installé ici.", "The program told Windows it was installed here."),
    ("Le programme se désinstalle avec son propre outil, puis Opti Monor cherche ce qu'il a laissé et te le montre. Aucun reste n'est supprimé sans ton accord.", "The program is uninstalled with its own tool, then Opti Monor looks for what it left behind and shows you. No leftover is deleted without your agreement."),
    ("Le registre, les services et les tâches sont remis. Le reste est dans la Corbeille.", "The registry, services and tasks are back. The rest is in the Recycle Bin."),
    ("Le registre, les services et les tâches supprimés reviennent comme avant. Ce qui existe déjà n'est pas touché. Windows peut te demander l'autorisation. Un service ne repart qu'au prochain démarrage de Windows. Les dossiers et les raccourcis se reprennent dans la Corbeille.", "The deleted registry entries, services and tasks come back as before. What already exists is not touched. Windows may ask for permission. A service only starts again the next time Windows starts. Folders and shortcuts can be taken back from the Recycle Bin."),
    ("Les dossiers et les raccourcis se reprennent dans la Corbeille. Le registre, les services et les tâches se remettent avec « Remettre », en bas de la liste des programmes.", "Folders and shortcuts can be taken back from the Recycle Bin. The registry, services and tasks can be restored with \"Restore\", at the bottom of the program list."),
    ("Les restes t'attendent dans Applis, « Désinstaller ».", "The leftovers are waiting for you in Apps, \"Uninstall\"."),
    ("Leurs désinstallateurs s'ouvriront l'un après l'autre.", "Their uninstallers will open one after the other."),
    ("Leurs désinstallateurs vont s'ouvrir l'un après l'autre : réponds à chacun. Opti Monor cherchera ensuite ce qu'ils ont laissé, et te le montrera avant de supprimer quoi que ce soit.", "Their uninstallers will open one after the other: answer each one. Opti Monor will then look for what they left behind, and show you before deleting any of it."),
    ("Mène à son dossier.", "Leads to its folder."),
    ("Ne plus attendre", "Stop waiting"),
    ("Ne plus choisir", "Stop choosing"),
    ("Nom", "Name"),
    ("Opti Monor n'a pas pu tout y regarder.", "Opti Monor could not look at everything in it."),
    ("Opti Monor n'attend plus. Si sa fenêtre est encore ouverte, tu peux finir : la liste se mettra à jour au retour sur cette page.", "Opti Monor is no longer waiting. If its window is still open, you can finish: the list will update when you come back to this page."),
    ("Opti Monor n'est pas sûr que tu veuilles les supprimer.", "Opti Monor is not sure you want to delete them."),
    ("Opti Monor ne supprime pas ce genre de chose.", "Opti Monor does not delete this kind of thing."),
    ("Ouvrir la Corbeille", "Open the Recycle Bin"),
    ("Plusieurs programmes s'en servent.", "Several programs use it."),
    ("Porte exactement son nom.", "Has exactly its name."),
    ("Porte son nom, chez son éditeur.", "Has its name, under its publisher."),
    ("Porte un nom qui ressemble au sien.", "Has a name similar to its own."),
    ("Raccourci", "Shortcut"),
    ("Ranger par", "Sort by"),
    (OU, "Searched in: Program Files, ProgramData, AppData, temporary files, the Start menu, the desktop, the registry, services and tasks."),
    ("Recherche de ce que %1 a laissé...", "Looking for what %1 left behind..."),
    ("Remettre les restes de %1", "Restore the leftovers of %1"),
    ("Remettre les restes de %1 ?", "Restore the leftovers of %1?"),
    ("Remis %1", "Restored %1"),
    ("Remise en place...", "Restoring..."),
    ("Restes de %1", "Leftovers of %1"),
    ("Restes déjà supprimés", "Leftovers already deleted"),
    ("Rien n'a été supprimé : %1.", "Nothing was deleted: %1."),
    ("Rien n'est coché.", "Nothing is ticked."),
    ("Rien n'est fermé : Opti Monor arrête seulement d'attendre.", "Nothing is closed: Opti Monor only stops waiting."),
    ("Sa ligne dans la liste des programmes de Windows.", "Its line in the Windows list of programs."),
    ("Service", "Service"),
    ("Son désinstallateur n'est plus là.", "Its uninstaller is gone."),
    ("Son désinstallateur ne s'est pas ouvert : %1.", "Its uninstaller did not open: %1."),
    ("Son désinstallateur s'est fermé sans l'enlever : annulé, ou en panne.", "Its uninstaller closed without removing it: cancelled, or broken."),
    ("Son icône ou son désinstallateur était ici.", "Its icon or uninstaller was here."),
    ("Son propre désinstallateur va s'ouvrir : suis ce qu'il demande. Opti Monor cherchera ensuite ce qu'il a laissé, et te le montrera avant de supprimer quoi que ce soit.", "Its own uninstaller will open: follow what it asks. Opti Monor will then look for what it left behind, and show you before deleting any of it."),
    ("Son éditeur a demandé à Windows de ne pas le laisser partir d'ici.", "Its publisher asked Windows not to let it be removed from here."),
    ("Suis ce que demande sa fenêtre. Elle est peut-être derrière une autre.", "Follow what its window asks. It may be behind another one."),
    ("Suppression des restes...", "Deleting leftovers..."),
    ("Supprimer %1", "Delete %1"),
    ("Supprimer %1 reste%2", "Delete %1 leftover%2"),
    ("Supprimer %1 reste%2 ?", "Delete %1 leftover%2?"),
    ("Supprimés, après une sauvegarde", "Deleted, after a backup"),
    ("Taille", "Size"),
    ("Terminer", "Finish"),
    ("Tes réglages de ce programme y sont peut-être.", "Your settings for this program may be in it."),
    ("Tout garder", "Keep everything"),
    ("Tout le PC s'en sert.", "The whole PC uses it."),
    ("Tout n'a pas été remis.", "Not everything was restored."),
    ("Tu as refusé l'autorisation de Windows : seul ce qui est à ton compte est remis.", "You refused the Windows permission: only what belongs to your account was restored."),
    ("%1 est encore installé, et son désinstallateur est là : mieux vaut passer par lui. Ce que tu cocherais ici est le programme lui-même.", "%1 is still installed, and its uninstaller is there: better to use it. What you would tick here is the program itself."),
    ("%1 est encore dans la liste de Windows : ce qui est montré ici est le programme lui-même, pas seulement des restes.", "%1 is still in the Windows list: what is shown here is the program itself, not only leftovers."),
    ("Regarde bien avant de cocher. Rien ne part tant que tu n'as pas confirmé, en bas.", "Look carefully before you tick. Nothing goes until you confirm, at the bottom."),
    ("Tu as refusé l'autorisation de Windows.", "You refused the Windows permission."),
    ("Tâche planifiée", "Scheduled task"),
    ("Un lanceur de jeux s'en occupe.", "A game launcher takes care of it."),
    ("Un pilote : mieux vaut le laisser à Windows.", "A driver: better left to Windows."),
    ("Un redémarrage de Windows finira la désinstallation.", "Restarting Windows will finish the uninstall."),
    ("Voir les restes de %1", "See the leftovers of %1"),
    ("Voir ses restes", "See its leftovers"),
    ("Voir ses restes quand même", "See its leftovers anyway"),
    ("Windows a refusé : %1.", "Windows refused: %1."),
    ("Windows se sert encore de ce pilote : le retirer d'ici pourrait l'empêcher de démarrer.", "Windows still uses this driver: removing it from here could stop Windows from starting."),
    ("Windows va retirer cette application de ton compte tout de suite, avec ses réglages. Elle ne passe pas par la Corbeille.", "Windows will remove this app from your account right away, along with its settings. It does not go through the Recycle Bin."),
    ("Windows va te demander l'autorisation pour %1 d'entre eux.", "Windows will ask for permission for %1 of them."),
    ("Windows va te demander l'autorisation.", "Windows will ask for permission."),
    ("la Corbeille", "the Recycle Bin"),
    ("« Remettre » rend le registre, les services et les tâches. Les dossiers et les raccourcis se reprennent dans la Corbeille.", "\"Restore\" brings back the registry, services and tasks. Folders and shortcuts can be taken back from the Recycle Bin."),
    ("À la Corbeille", "To the Recycle Bin"),
    ("À vérifier pour %1", "To check for %1"),
    ("Windows retire cette application.", "Windows is removing this app."),
    ("un lien sur le chemin", "a link on the way there"),
    ("Windows ne l'a pas mis à la Corbeille", "Windows did not put it in the Recycle Bin"),
    ("refusé", "refused"),
    ("la sauvegarde du registre ne se relit pas", "the registry backup cannot be read back"),
    ("la sauvegarde des tâches ne se relit pas", "the task backup cannot be read back"),
    ("la sauvegarde du registre est abîmée", "the registry backup is damaged"),
    ("la sauvegarde du registre a été changée", "the registry backup was changed"),
    ("la sauvegarde des tâches a été changée", "the task backup was changed"),
    ("trop de clés", "too many keys"),
    ("un lien vers une autre clé", "a link to another key"),
    ("absente", "missing"),
    ("clé refusée", "key refused"),
    ("impossible à sauvegarder", "impossible to back up"),
    ("chemin refusé", "path refused"),
    ("La Corbeille de %1 n'a plus assez de place : vide-la, puis recommence.", "The Recycle Bin of %1 is out of room: empty it, then try again."),
    ("Windows n'a pas donné la liste de ce qui est installé ou ouvert : dans le doute, rien n'est touché.", "Windows did not give the list of what is installed or open: to be safe, nothing is touched."),
    ("Il a changé depuis la recherche : regarde-le à nouveau avant de dire oui.", "It has changed since the search: look at it again before you say yes."),
    ("Il porte le nom de l'éditeur, et %1 est du même éditeur.", "It has the publisher's name, and %1 is from the same publisher."),
    ("Ce dossier ne porte pas son nom : d'autres programmes y sont peut-être.", "This folder does not have its name: other programs may be in it."),
    ("Ce dossier n'est peut-être pas qu'à lui.", "This folder may not be only its own."),
    ("Il s'ouvre avec le mot de passe d'un compte : « Remettre » ne pourrait pas le rendre.", "It opens with an account password: \"Restore\" could not bring it back."),
    ("La demande a été changée après ton accord : rien n'a été supprimé avec l'autorisation de Windows.", "The request was changed after you agreed: nothing was deleted with the Windows permission."),
    ("suppression arrêtée avant la fin", "deletion stopped before the end"),
    ("Windows n'a pas donné la liste des programmes : %1. Rien ne peut être désinstallé d'ici pour le moment.", "Windows did not give the list of programs: %1. Nothing can be uninstalled from here for now."),
    ("Un programme", "A program"),
    ("Regarder à nouveau", "Look again"),
    ("Rien n'a été remis", "Nothing was restored"),
    ("Ce programme a été réinstallé depuis. Remettre ses anciens restes par-dessus pourrait l'abîmer.", "This program has been reinstalled since. Restoring its old leftovers over it could break it."),
    ("Déjà là, et différent : laissé tel quel.", "Already there, and different: left as it is."),
    ("Tu peux recommencer avec « Remettre » : ce qui est déjà revenu n'est pas touché.", "You can try again with \"Restore\": what is already back is not touched."),
    ("Remis, sauf ce qui existait déjà", "Restored, except what already existed"),
    ("Le reste est dans la Corbeille.", "The rest is in the Recycle Bin."),
    ("Pas assez de place dans la Corbeille", "Not enough room in the Recycle Bin"),
    ("Ce que tu as coché sur %1 fait %2, et la Corbeille n'y a plus que %3 de libre. Au-delà, Windows effacerait pour de bon ce qu'elle garde de plus vieux. Vide-la, ou décoche un dossier.", "What you ticked on %1 is %2, and the Recycle Bin only has %3 left there. Beyond that, Windows would erase for good the oldest things it holds. Empty it, or untick a folder."),
    ("La Corbeille ne peut pas les garder : ils seraient effacés pour de bon. Décoche-les, ou regarde les réglages de la Corbeille.", "The Recycle Bin cannot hold them: they would be erased for good. Untick them, or check the Recycle Bin settings."),
    ("Sa taille n'est pas connue.", "Its size is not known."),
    ("Son dossier est encore là : sans cette ligne, Windows ne saurait plus le désinstaller.", "Its folder is still there: without this entry, Windows could no longer uninstall it."),
    ("Sauvegardes gardées : %1, %2.", "Backups kept: %1, %2."),
    ("Effacer les anciennes", "Erase the old ones"),
    ("Effacer %1 sauvegarde%2 ?", "Erase %1 backup%2?"),
    ("Effacer pour de bon", "Erase for good"),
    ("Elles ont plus de 30 jours et prennent %1. « Remettre » ne pourra plus rien rendre de ces suppressions-là. Elles ne passent pas par la Corbeille : c'est définitif.", "They are over 30 days old and take up %1. \"Restore\" will no longer bring anything back from those deletions. They do not go through the Recycle Bin: this cannot be undone."),
    ("Certaines viennent peut-être d'un autre compte de ce PC.", "Some may come from another account on this PC."),
    ("Effacement des sauvegardes...", "Erasing the backups..."),
    ("Aucune sauvegarde n'a été effacée.", "No backups were erased."),
    ("%1 sauvegarde%2 effacée%2.", "%1 backup%2 erased."),
    ("il est relancé", "it has been restarted"),
    ("il est arrêté jusqu'au prochain démarrage", "it is stopped until the next startup"),
    ("il est revenu, mais pas ses droits d'avant", "it is back, but without its previous permissions"),
    ("la liste des tâches ne se lit pas", "the list of tasks cannot be read"),
    ("la liste des programmes ne se lit pas", "the list of programs cannot be read"),
    ("le dossier protégé des sauvegardes n'est pas à nous", "the protected backup folder is not ours"),
    ("cette sauvegarde n'est pas dans le dossier protégé", "this backup is not in the protected folder"),
    ("compte inconnu", "unknown account"),
    ("nom de sauvegarde refusé", "backup name refused"),
    ("il ne s'arrête pas", "it does not stop"),
    ("Windows n'a pas fini de l'enlever : redémarre le PC, puis recommence", "Windows has not finished removing it: restart the PC, then try again"),
    ("il n'est pas revenu en entier", "it did not come back completely"),
    ("la sauvegarde des tâches est abîmée", "the task backup is damaged"),
    ("la sauvegarde est abîmée", "the backup is damaged"),
    ("la sauvegarde ne s'écrit pas", "the backup cannot be written"),
    ("la sauvegarde ne se lit pas", "the backup cannot be read"),
    ("la Corbeille ne répond pas", "the Recycle Bin does not answer"),
    ("son désinstallateur n'est plus là", "its uninstaller is gone"),
    ("l'autorisation de Windows a été refusée", "the Windows permission was refused"),
];

#[cfg(test)]
mod essais {
    use super::*;
    fn reste(genre: Genre, chemin: &str, droits: bool) -> Reste {
        Reste { genre, chemin: chemin.into(), valeur: String::new(), octets: Some(7), fichiers: 0, niveau: Niveau::Doute, raisons: vec![], droits }
    }
    #[test]
    fn aller_retour() {
        for (moyen, nature) in [(Moyen::Aucun, Nature::Normal), (Moyen::Programme("C:\\a b\\x.exe".into(), "/u \"é\"".into()), Nature::Partage), (Moyen::Perdu("C:\\x".into()), Nature::Pilote), (Moyen::Msi("{1}".into()), Nature::Windows), (Moyen::Lanceur("C:\\x".into(), "a://b".into()), Nature::Normal), (Moyen::Boutique("x_1".into()), Nature::Normal)] {
            let e = Empreinte { programme: Programme { cle: "HKLM\\x".into(), nom: "Truc".into(), editeur: "É".into(), moyen, nature, garde: true, ..Default::default() }, dossiers: vec![("C:\\d".into(), Origine::Declare), ("C:\\e".into(), Origine::Deduit)] };
            let lu: Value = serde_json::from_str(&en_json(&e).to_string()).unwrap();
            assert_eq!(de_json(&lu), Some(e));
        }
        assert_eq!((de_json(&Value::Null), de_json(&json!({ "nom": "x", "moyen": ["autre"], "nature": 0 }))), (None, None));
        for g in GENRES {
            // Les raisons voyagent aussi : sans elles, un doute déjà accepté passerait pour un nouveau.
            let r = Reste { raisons: RAISONS.into_iter().chain([Raison::Homonyme("Un".into()), Raison::Personnel("été.sav".into()), Raison::ChezEditeur("Deux".into())]).collect(), ..reste(g, "C:\\x", true) };
            assert_eq!(json_reste(&reste_json(&r)), Some(r));
        }
        let r = Retour { remis: 3, laisses: vec!["a".into()], rates: vec![("b".into(), "c".into())], reinstalle: true };
        assert_eq!(json_retour(&retour_json(&r)), r);
        assert!(json_reste(&json!([9, "x"])).is_none() && json_reste(&json!([0])).is_none());
    }
    /// Le nom arrive par la ligne de commande, avec les droits : il ne peut pas sortir du dossier des sauvegardes.
    #[test]
    fn noms_des_sauvegardes() {
        let d = Dossier("C:\\Opti".into());
        assert!(sauvegarde(&d, "1798565476-0").is_some_and(|f| f.starts_with(sauvegardes(&d))));
        for n in ["", "..", "..\\..\\Windows", "C:\\x", "a", "1/2", "1:2", &"1".repeat(50)] {
            assert!(sauvegarde(&d, n).is_none(), "{n}");
        }
    }
    /// On ne compte que ce qui est parti.
    #[test]
    fn comptes() {
        let (a, b, k) = (reste(Genre::Dossier, "C:\\a", false), reste(Genre::Dossier, "C:\\b", true), reste(Genre::Cle, "HKCU\\a", false));
        let x = Demande { e: Default::default(), forcer: false, restes: vec![a, b.clone(), k] };
        let i = infos(&x, &[(b, Some(String::new()))]);
        assert_eq!((i["corbeille"].as_u64(), i["registre"].as_u64(), i["taches"].as_u64()), (Some(1), Some(1), Some(0)));
    }
    /// Tout ce que le moteur peut répondre a sa phrase, en deux langues.
    #[test]
    fn phrases() {
        let dans = |s: String| assert!(TEXTES.iter().any(|x| x.0 == s && !x.1.is_empty()), "{s}");
        for r in [Refus::Absent, Refus::Chemin, Refus::Racine, Refus::Windows, Refus::Garde, Refus::Partage, Refus::Lien, Refus::ANous, Refus::Bibliotheque, Refus::Pilote, Refus::Inconnu, Refus::Installe, Refus::Corbeille, Refus::Illisible, Refus::Change, Refus::DossierReste, Refus::Place("%1".into()), Refus::Utilise("%1".into()), Refus::Ouvert("%1".into())] {
            dans(dire_refus(&r));
        }
        for r in RAISONS.into_iter().chain([Raison::Homonyme("%1".into()), Raison::Personnel("%1".into()), Raison::ChezEditeur("%1".into())]) {
            dans(dire_raison(&r));
        }
        assert_eq!(dire_panne("Accès refusé ; il est relancé"), "Accès refusé ; il est relancé");
        for m in ["il est relancé", "il est arrêté jusqu'au prochain démarrage", "il est revenu, mais pas ses droits d'avant", "la liste des tâches ne se lit pas", "le dossier protégé des sauvegardes n'est pas à nous"] {
            dans(m.into());
        }
        assert_eq!(dire_panne("la sauvegarde ne s'écrit pas (Accès refusé. (os error 5))"), "la sauvegarde ne s'écrit pas (Accès refusé. (os error 5))");
    }
    /// Un programme qui marche encore : rien n'est coché d'avance, et la question le dit.
    #[test]
    fn encore_installe() {
        let p = |moyen| Empreinte { programme: Programme { nom: "Truc".into(), moyen, ..Default::default() }, ..Default::default() };
        let r = || Restes { trouves: vec![Reste { niveau: Niveau::Sur, ..reste(Genre::Dossier, "C:\\Program Files\\Truc", true) }], laisses: vec![] };
        let (marche, perdu) = (Moyen::Programme("C:\\x.exe".into(), String::new()), Moyen::Perdu("C:\\x.exe".into()));
        for (moyen, forcer, coche) in [(marche.clone(), true, false), (marche, false, true), (perdu, true, true)] {
            let x = Trouve::nouveau(p(moyen), forcer, r());
            assert_eq!((x.coches[0], x.avertir().is_some()), (coche, forcer));
            let v = Vue { etape: Etape::Restes(vec![x]), ..Default::default() };
            assert_eq!(v.confirmer().map(|f| f.blocs.len()), coche.then_some(2 + forcer as usize));
        }
    }
    /// Une fenêtre qui n'a rien coché ne demande rien, et ne propose pas de supprimer.
    #[test]
    fn rien_de_coche() {
        let e = Empreinte { programme: Programme { nom: "Truc".into(), ..Default::default() }, ..Default::default() };
        let r = vec![reste(Genre::Dossier, "C:\\Program Files\\Truc", true), reste(Genre::Raccourci, "C:\\x.lnk", false)];
        let mut v = Vue { etape: Etape::Restes(vec![Trouve { e, forcer: false, restes: Restes { trouves: r, laisses: vec![] }, coches: vec![false, false] }]), ..Default::default() };
        assert!(v.demandes().is_empty() && v.confirmer().is_none() && v.pied(true).is_some_and(|p| p.boutons.len() == 1));
        if let Etape::Restes(x) = &mut v.etape {
            x[0].coches[1] = true;
        }
        let f = v.confirmer().unwrap();
        assert_eq!((v.demandes()[0].restes.len(), f.blocs.len()), (1, 2));
        assert!(!f.texte.contains("autorisation"), "rien n'y demande de droits");
    }

    // ------------------------------------------- Avec un faux PC, à blanc ------

    const PF: &str = "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
    /// Un faux PC et un faux dossier d'Opti Monor. Tout est à blanc : jamais une demande d'autorisation, jamais un vrai fichier.
    struct Essai {
        base: PathBuf,
        cle: String,
        l: Lieux,
        d: Dossier,
    }
    impl Essai {
        fn neuf() -> Essai {
            static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
            let n = format!("{}-{}", std::process::id(), N.fetch_add(1, Ordering::Relaxed));
            let temp = std::env::temp_dir().canonicalize().unwrap();
            let base = PathBuf::from(temp.to_string_lossy().trim_start_matches("\\\\?\\")).join(format!("EssaiDesinstaller-appli-{n}"));
            // À part de la clé commune : un autre essai de l'application l'efface en entier.
            let cle = format!("Software\\OptiMonorEssai-appli-{n}");
            let l = Lieux::essai(&base, &cle);
            l.racines.iter().chain(&l.temporaires).for_each(|r| std::fs::create_dir_all(r).unwrap());
            std::fs::create_dir_all(base.join("Corbeille")).unwrap();
            let d = Dossier(base.join("Opti"));
            std::fs::create_dir_all(d.donnee(SAUVEGARDES)).unwrap();
            let e = Essai { base, cle, l, d };
            e.place(100);
            FAUX.set(Some(e.l.clone()));
            e
        }
        fn place(&self, mo: u32) {
            self.l.registre.ecrire_nombre_essai("HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\faux", "MaxCapacity", mo).unwrap();
        }
        fn installer(&self, nom: &str, d: &Path) {
            std::fs::create_dir_all(d).unwrap();
            std::fs::write(d.join("x.exe"), [0; 600_000]).unwrap();
            for (n, v) in [("DisplayName", nom), ("Publisher", "Studio Essai"), ("InstallLocation", &d.display().to_string())] {
                self.l.registre.ecrire_texte_essai(&format!("{PF}\\{nom}"), n, v).unwrap();
            }
        }
        /// Tout ce qui est trouvé, coché.
        fn demande(&self, nom: &str) -> Demande {
            let p = moteur_programmes::lire(&self.l).unwrap().into_iter().find(|p| p.nom == nom).unwrap();
            let e = Empreinte::de(&p, &self.l);
            Demande { restes: restes::chercher(&e, &self.l, true, &AtomicBool::new(false)).unwrap().trouves, e, forcer: true }
        }
    }
    impl Drop for Essai {
        fn drop(&mut self) {
            FAUX.set(None);
            let _ = std::fs::remove_dir_all(&self.base);
            ::desinstaller::lieux::effacer_essai(&self.cle);
        }
    }
    /// Supprimer puis remettre, à blanc : la vraie liste des sauvegardes ne bouge pas, et la moitié de tout le PC passe par le coffre.
    #[test]
    fn a_blanc_rien_de_vrai() {
        let x = Essai::neuf();
        let vraie = x.d.donnee(SAUVEGARDES).join("1-0");
        std::fs::create_dir(&vraie).unwrap();
        std::fs::write(vraie.join("infos.json"), "{\"nom\":\"Une vraie\",\"corbeille\":1}").unwrap();
        x.installer("Fauxprog", &x.l.programmes[0].join("Fauxprog"));
        let v = [x.demande("Fauxprog")];
        assert!(v[0].restes.len() >= 2 && v[0].restes.iter().all(|r| r.droits));
        let g = tout_supprimer(&v, &x.d, &mut |_| {});
        assert!(g[0].is_empty() && moteur_programmes::lire(&x.l).unwrap().is_empty(), "{g:?}");
        let siennes = anciennes(&x.d, &x.l);
        let a = siennes.iter().find(|a| x.l.coffre.join(&a.id).is_dir()).unwrap();
        assert!(a.a_remettre && a.infos["registre"] == 1 && a.infos["corbeille"] == 1 && !sauvegardes(&x.d).starts_with(&x.d.0));
        let r = tout_remettre(&a.id, &x.d).unwrap();
        assert!(r.remis == 1 && bilan(&r).is_ok() && moteur_programmes::lire(&x.l).unwrap().len() == 1, "{r:?}");
        assert!(!lire_infos(&sauvegarde(&x.d, &a.id).unwrap())["remis"].is_null());
        assert_eq!((std::fs::read_dir(x.d.donnee(SAUVEGARDES)).unwrap().count(), lire_infos(&vraie)["remis"].is_null()), (1, true));
        assert!(tout_remettre("1-0", &x.d).is_err(), "une vraie sauvegarde n'existe pas pour un essai");
    }
    /// Le fichier de la demande, changé entre le « oui » et l'autorisation.
    #[test]
    fn demande_changee() {
        let x = Essai::neuf();
        let d = x.l.programmes[0].join("Fauxprog");
        x.installer("Fauxprog", &d);
        let v = x.demande("Fauxprog");
        let texte = json!({ "programme": en_json(&v.e), "forcer": true, "restes": v.restes.iter().map(reste_json).collect::<Vec<_>>() }).to_string();
        let id = "77-0".to_string();
        let ici = sauvegarde(&x.d, &id).unwrap();
        std::fs::create_dir_all(&ici).unwrap();
        let demande = |o: &str, sha: Value| {
            std::fs::write(ici.join("demande.json"), o).unwrap();
            regler_admin(&json!({ "supprimer": [[id, sha]] }), &x.d)
        };
        for sha in [json!(empreinte(b"autre chose")), json!(""), Value::Null] {
            assert!(demande(&texte, sha).is_err() && d.exists() && !x.l.coffre.exists());
        }
        // Une bonne demande suivie d'une changée : la bonne n'a pas commencé.
        let deux = sauvegarde(&x.d, "77-1").unwrap();
        std::fs::create_dir_all(&deux).unwrap();
        std::fs::write(deux.join("demande.json"), "{}").unwrap();
        assert!(regler_admin(&json!({ "supprimer": [[id, empreinte(texte.as_bytes())], ["77-1", "0"]] }), &x.d).is_err() && d.exists());
        // Personne n'y écrit pendant qu'elle est tenue.
        let tenu = lire_tenu(&deux.join("demande.json")).unwrap();
        assert!(std::fs::write(deux.join("demande.json"), "x").is_err());
        drop(tenu);
        assert!(demande(&texte, json!(empreinte(texte.as_bytes()))).unwrap()[&id].as_array().unwrap().is_empty() && !d.exists());
        // « Remettre » avec les droits ne lit que le coffre.
        assert!(regler_admin(&json!({ "remettre": "123-4" }), &x.d).is_err() && regler_admin(&json!({ "remettre": "..\\x" }), &x.d).is_err());
    }
    /// Deux programmes, un même reste : demandé une fois, compté une fois, et jamais « toujours là ».
    #[test]
    fn reste_partage() {
        let x = Essai::neuf();
        let commun = x.l.programmes[0].join("Fauxprog");
        x.installer("Fauxprog", &commun);
        let a = x.demande("Fauxprog");
        x.l.registre.ecrire_texte_essai(&format!("{PF}\\Fauxprog"), "DisplayName", "").unwrap();
        let b = Demande { e: Empreinte { programme: Programme { cle: format!("{PF}\\Autre"), ..a.e.programme.clone() }, ..a.e.clone() }, ..a.clone() };
        let trouve = |x: &Demande| Trouve { e: x.e.clone(), forcer: true, coches: vec![true; x.restes.len()], restes: Restes { trouves: x.restes.clone(), laisses: vec![] } };
        let vue = Vue { etape: Etape::Restes(vec![trouve(&a), trouve(&b)]), ..Default::default() };
        assert_eq!(vue.demandes().iter().map(|x| x.restes.len()).collect::<Vec<_>>(), [a.restes.len()]);
        // Et même demandé deux fois : le deuxième le trouve déjà parti.
        let dossier = |x: &Demande| Demande { restes: x.restes.iter().filter(|r| r.genre == Genre::Dossier).cloned().collect(), ..x.clone() };
        let v = [dossier(&a), dossier(&b)];
        let g = tout_supprimer(&v, &x.d, &mut |_| {});
        assert!(!commun.exists() && g[0].is_empty() && g[1].len() == 1 && g[1][0].1.is_none(), "{g:?}");
        assert_eq!((infos(&v[0], &g[0])["corbeille"].as_u64(), infos(&v[1], &g[1])["corbeille"].as_u64()), (Some(1), Some(0)));
    }
    /// Coupée au milieu, ou ratée : ce qui est sauvegardé se remet quand même.
    #[test]
    fn suppression_ratee_se_remet() {
        let x = Essai::neuf();
        let id = "88-0".to_string();
        let ici = sauvegarde(&x.d, &id).unwrap();
        std::fs::create_dir_all(&ici).unwrap();
        noter(&ici, &json!({ "nom": "Truc", "quand": 1, "registre": 0, "services": 0, "taches": 0, "corbeille": 0 })).unwrap();
        let vue = |x: &Essai| anciennes(&x.d, &x.l).into_iter().find(|a| a.id == id);
        assert!(vue(&x).is_none(), "rien n'est parti, rien n'est sauvegardé");
        std::fs::write(ici.join("registre-compte.reg"), "coupé").unwrap();
        let a = vue(&x).unwrap();
        let v = Vue::default();
        assert!(a.a_remettre && !v.ancienne(&a, true).droite.is_empty());
        // Abîmée, elle n'est pas « remise » : le bouton reste, et la fiche le dit.
        let r = tout_remettre(&id, &x.d).unwrap();
        assert!(r.rates.len() == 1 && lire_infos(&ici)["remis"].is_null() && bilan(&r).is_err_and(|f| f.blocs.len() == 1));
        assert!(bilan(&Retour { reinstalle: true, ..Default::default() }).is_err() && bilan(&Retour { laisses: vec!["x".into()], ..Default::default() }).is_err());
    }
    /// Dit avant la question, avec les chiffres.
    #[test]
    fn corbeille_trop_petite() {
        let x = Essai::neuf();
        let (un, deux) = (x.l.programmes[0].join("Fauxprog"), x.l.programmes[1].join("Fauxprog"));
        x.installer("Fauxprog", &un);
        std::fs::create_dir_all(&deux).unwrap();
        std::fs::write(deux.join("y.exe"), [0; 600_000]).unwrap();
        let v = x.demande("Fauxprog").restes;
        let tous: Vec<&Reste> = v.iter().collect();
        assert_eq!(place(&tous, &x.l), None);
        x.place(1);
        let Some(p @ Place::Pleine(..)) = place(&tous, &x.l) else { panic!() };
        assert!(matches!(&p, Place::Pleine(_, 1_200_000, r) if *r == 1 << 20));
        assert!(Vue::default().pas_de_place(p).boutons.iter().all(|b| b.0 != t("Supprimer")));
        let sans: Vec<Reste> = v.iter().map(|r| Reste { octets: None, ..r.clone() }).collect();
        x.place(100);
        assert!(matches!(place(&sans.iter().collect::<Vec<_>>(), &x.l), Some(Place::Jamais(v)) if v.len() == 2));
    }

    /// Un programme installé pour un seul compte, dans Program Files : sa ligne est au compte, son dossier demande l'autorisation.
    #[test]
    fn sa_ligne_apres_son_dossier() {
        let x = Essai::neuf();
        let d = x.l.programmes[0].join("Fauxprog");
        x.installer("Fauxprog", &d);
        let k = PF.replace("HKLM\\SOFTWARE", "HKCU\\Software") + "\\Fauxprog";
        for (n, v) in [("DisplayName", "Fauxprog"), ("Publisher", "Studio Essai"), ("InstallLocation", &d.display().to_string())] {
            x.l.registre.ecrire_texte_essai(&k, n, v).unwrap();
        }
        x.l.registre.supprimer_cle(&format!("{PF}\\Fauxprog")).unwrap();
        // Un fichier ouvert : le dossier reste, donc la ligne aussi, et la raison est dite.
        let v = [x.demande("Fauxprog")];
        assert!(v[0].e.programme.cle.starts_with("HKCU") && v[0].restes.len() == 2);
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(1).open(d.join("x.exe")).unwrap();
        let g = tout_supprimer(&v, &x.d, &mut |_| {});
        assert!(g[0].len() == 2 && g[0].iter().any(|g| g.1 == Some(dire_refus(&Refus::DossierReste))) && x.l.registre.existe(&k), "{g:?}");
        drop(tenu);
        let g = tout_supprimer(&[x.demande("Fauxprog")], &x.d, &mut |_| {});
        assert!(g[0].is_empty() && !x.l.registre.existe(&k) && !d.exists(), "{g:?}");
    }
    /// Seulement les vieilles, les deux moitiés ensemble, et jamais autre chose que nos fichiers.
    #[test]
    fn vieilles_sauvegardes() {
        let x = Essai::neuf();
        let ici = crate::donnees::maintenant();
        let noms: Vec<String> = [60, 45, 40, 31, 2].iter().map(|j| format!("{}-0", ici - j * 24 * 3600)).collect();
        for (i, id) in noms.iter().enumerate() {
            // La deuxième n'est que dans le coffre, la troisième que dans le compte.
            if i != 2 {
                let c = coffre::neuf(id, &x.l).unwrap();
                std::fs::write(c.dossier.join("registre-pc.reg"), [0; 1000]).unwrap();
            }
            if i != 1 {
                let f = sauvegarde(&x.d, id).unwrap();
                std::fs::create_dir_all(&f).unwrap();
                std::fs::write(f.join("infos.json"), "{\"nom\":\"Truc\",\"registre\":1}").unwrap();
            }
        }
        // À la personne, on ne sait pourquoi : il y reste.
        std::fs::write(sauvegarde(&x.d, &noms[3]).unwrap().join("note.txt"), "x").unwrap();
        let v = Vue { poids: poids(&x.d, &x.l), lus: Some(vec![]), ..Default::default() };
        assert_eq!((v.poids.len(), v.vieilles().count(), v.vieilles().filter(|x| x.ailleurs).count(), v.vieilles().filter(|x| x.coffre).count()), (5, 4, 1, 3));
        let f = v.effacer().unwrap();
        assert!(f.titre.contains('4') && f.texte.contains("définitif") && f.texte.contains("autre compte") && f.texte.contains("autorisation"));
        // La ligne de commande ne peut pas en faire effacer une récente.
        assert_eq!(regler_admin(&json!({ "effacer": [noms[4], "..\\x"] }), &x.d).unwrap(), json!([]));
        let (n, panne) = effacer_vieilles(&v.poids, &x.d);
        assert!(n == 3 && panne.is_some(), "{n} {panne:?}");
        assert!(sauvegarde(&x.d, &noms[3]).unwrap().join("note.txt").exists());
        assert_eq!(coffre::liste(&x.l), [(noms[4].clone(), 1000)]);
        assert!(sauvegarde(&x.d, &noms[4]).unwrap().join("infos.json").exists() && !sauvegarde(&x.d, &noms[0]).unwrap().exists());
        assert!(Vue { poids: vec![Poids { id: noms[4].clone(), octets: 1, coffre: true, ailleurs: false }], ..Default::default() }.effacer().is_none());
    }
}
