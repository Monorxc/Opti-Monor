//! Ce qui remplit un disque. La lecture, la carte et la Corbeille sont dans la bibliothèque `espace` (Rust/espace), qui ne dépend pas d'Opti Monor : ici, seulement ce qui les relie à lui.
mod canal;

use crate::donnees::{effet, Dossier, Value};
use crate::langue::{t, tf};
use crate::pc::Rendu;
pub use espace::corbeille::Contenu;
use espace::corbeille::{Garde, Refus};
use espace::mft::Erreur;
use serde_json::json;
pub use espace::lire::ecart_normal;
pub use espace::{carte, chercher, Arbre, Lecture, Objet};
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub const TEXTES: &[(&str, &str)] = &[
    ("C'est un disque entier.", "This is a whole drive."),
    ("Windows en a besoin.", "Windows needs it."),
    ("C'est un jeu ou un logiciel installé : désinstalle-le plutôt, pour ne rien laisser derrière.", "This is an installed game or program: uninstall it instead, so nothing is left behind."),
    ("C'est un dossier de ton compte, ou celui d'une autre personne.", "This is one of your account's folders, or someone else's."),
    ("Opti Monor s'en sert.", "Opti Monor is using it."),
    ("C'est un raccourci vers un autre endroit.", "This is a shortcut to another place."),
    ("Son contenu est sur Internet : il ne prend pas de place ici.", "Its content is on the Internet: it takes no space here."),
    ("Une partie de ce qu'il contient n'est que sur Internet : la jeter d'ici pourrait l'effacer pour de bon.", "Part of what it contains is only on the Internet: throwing it away from here could delete it for good."),
    ("C'est un dossier partagé avec Internet, comme OneDrive, ou il en contient un : le jeter viderait aussi ton compte et tes autres appareils.", "This is a folder shared with the Internet, like OneDrive, or it contains one: throwing it away would also empty your account and your other devices."),
    ("Windows ne laisse pas voir tout ce qu'il contient : impossible de savoir s'il tient dans la Corbeille.", "Windows does not show everything it contains: there is no way to know whether it fits in the Recycle Bin."),
    ("Il n'est plus là, ou Windows ne laisse pas y toucher.", "It is no longer there, or Windows does not let it be touched."),
    ("Ce disque n'a pas de Corbeille : l'effacement serait définitif.", "This drive has no Recycle Bin: deleting would be permanent."),
    ("Il est plus gros que la Corbeille : l'effacement serait définitif.", "It is larger than the Recycle Bin: deleting would be permanent."),
    ("La Corbeille n'a plus assez de place : Windows effacerait pour de bon ce qu'elle contient déjà. Vide-la d'abord, ou agrandis-la.", "The Recycle Bin does not have enough room left: Windows would permanently delete what it already contains. Empty it first, or make it larger."),
    ("Windows ne dit pas combien la Corbeille de ce disque peut contenir : l'effacement pourrait être définitif.", "Windows does not say how much this drive's Recycle Bin can hold: deleting could be permanent."),
    ("Il n'est plus à sa place, et Windows ne l'a pas mis dans la Corbeille : il a sans doute été effacé pour de bon.", "It is no longer in its place, and Windows did not put it in the Recycle Bin: it was probably deleted for good."),
    ("Arrêté avant la fin : rien n'a été touché.", "Stopped before the end: nothing was touched."),
    ("Son chemin est trop long pour la Corbeille.", "Its path is too long for the Recycle Bin."),
    ("Windows a refusé : il est peut-être ouvert dans un logiciel.", "Windows refused: it may be open in a program."),
    ("Windows a refusé : %1", "Windows refused: %1"),
    ("Windows n'a pas laissé lire ce disque en entier.", "Windows did not let this drive be read in full."),
    ("Ce disque n'est pas au format NTFS : ce qui est resté fermé ne peut pas être lu.", "This drive is not in NTFS format: what stayed closed cannot be read."),
    ("La lecture complète trouve %1, et Windows en compte %2 : elle n'est pas gardée.", "The full reading finds %1, and Windows counts %2: it is not kept."),
    ("La table de ce disque ne se lit pas comme prévu : la carte reste celle de la lecture ordinaire.", "The table of this drive does not read as expected: the map stays the one from the ordinary reading."),
    ("Avec --a-blanc, le disque n'est pas lu en entier.", "With --a-blanc, the drive is not read in full."),
];

/// Les disques du PC et les clés USB. Jamais un disque en ligne : il faudrait tout demander à Internet.
pub fn lecteurs() -> Vec<crate::disque::Lecteur> {
    #[cfg(feature = "scenario")]
    if let Some(v) = faux::lecteurs() {
        return v;
    }
    crate::disque::tous_les_lecteurs()
}
/// Les mêmes, et ceux qui peuvent être lus d'un trait, avec l'autorisation.
pub fn disques() -> (Vec<crate::disque::Lecteur>, Vec<String>) {
    let v = lecteurs();
    let tables = v.iter().map(|l| l.racine.clone()).filter(|r| espace::mft::possible(r)).collect();
    (v, tables)
}
/// Lit tout un disque. `None` : interrompu.
pub fn lire(l: &Lecture) -> Option<Arbre> {
    #[cfg(feature = "scenario")]
    if let Some(mut a) = faux::arbre(&l.racine) {
        a.date = crate::dates::ici();
        return Some(a);
    }
    let mut a = l.faire()?;
    a.date = crate::dates::ici();
    Some(a)
}

// ------------------------------------------------------------ La Corbeille ------

/// Pourquoi ceci ne se jette pas, en une phrase.
fn dire(r: Refus) -> String {
    match r {
        Refus::Racine => t("C'est un disque entier."),
        Refus::Systeme => t("Windows en a besoin."),
        Refus::Programmes => t("C'est un jeu ou un logiciel installé : désinstalle-le plutôt, pour ne rien laisser derrière."),
        Refus::Profil => t("C'est un dossier de ton compte, ou celui d'une autre personne."),
        Refus::Protege => t("Opti Monor s'en sert."),
        Refus::Lien => t("C'est un raccourci vers un autre endroit."),
        Refus::EnLigne => t("Son contenu est sur Internet : il ne prend pas de place ici."),
        Refus::ContientEnLigne => t("Une partie de ce qu'il contient n'est que sur Internet : la jeter d'ici pourrait l'effacer pour de bon."),
        Refus::Synchronise => t("C'est un dossier partagé avec Internet, comme OneDrive, ou il en contient un : le jeter viderait aussi ton compte et tes autres appareils."),
        Refus::Cache => t("Windows ne laisse pas voir tout ce qu'il contient : impossible de savoir s'il tient dans la Corbeille."),
        Refus::Pleine => t("La Corbeille n'a plus assez de place : Windows effacerait pour de bon ce qu'elle contient déjà. Vide-la d'abord, ou agrandis-la."),
        Refus::LimiteInconnue => t("Windows ne dit pas combien la Corbeille de ce disque peut contenir : l'effacement pourrait être définitif."),
        Refus::Parti => t("Il n'est plus à sa place, et Windows ne l'a pas mis dans la Corbeille : il a sans doute été effacé pour de bon."),
        Refus::Arrete => t("Arrêté avant la fin : rien n'a été touché."),
        Refus::Introuvable => t("Il n'est plus là, ou Windows ne laisse pas y toucher."),
        Refus::SansCorbeille => t("Ce disque n'a pas de Corbeille : l'effacement serait définitif."),
        Refus::TropGros => t("Il est plus gros que la Corbeille : l'effacement serait définitif."),
        Refus::TropLong => t("Son chemin est trop long pour la Corbeille."),
        Refus::Windows(s) if s.is_empty() => t("Windows a refusé : il est peut-être ouvert dans un logiciel."),
        Refus::Windows(s) => tf("Windows a refusé : %1", &[&s]),
    }
}
/// Ce qui ne se jette jamais, Opti Monor compris : son dossier, et celui de ce programme.
fn garde(d: Option<&Dossier>) -> Garde {
    let ici = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.display().to_string()));
    d.map(|d| d.0.display().to_string()).into_iter().chain(ici).fold(Garde::new(), |g, c| g.aussi(&c))
}
/// Peut-il aller à la Corbeille, et que contient-il à l'instant ? Tout est relu sur le disque : la carte peut dater d'un moment. Rien n'est touché. `Err(None)` : arrêté.
pub fn examiner(d: Option<&Dossier>, chemin: &str, arret: &Arc<AtomicBool>, _vu: Contenu) -> Result<Contenu, Option<String>> {
    #[cfg(feature = "scenario")]
    if faux::lecteurs().is_some() {
        // Le faux disque n'a pas de fichiers : seules les règles qui ne regardent pas le disque valent.
        let g = garde(d);
        return g.refuse(chemin).filter(|r| *r != Refus::Introuvable).map_or(Ok(Contenu { partage: g.partage(chemin), .._vu }), |r| Err(Some(dire(r))));
    }
    garde(d).examiner(chemin, arret).map_err(|r| (r != Refus::Arrete).then(|| dire(r)))
}
/// Le même arbre, une fois ces dossiers relus : quelque chose vient d'en partir pour la Corbeille. `None` : arrêté.
pub fn relire(a: &Arbre, dossiers: &[String], arret: &AtomicBool) -> Option<Arbre> {
    let mut b = a.clone();
    #[cfg(feature = "scenario")]
    if faux::lecteurs().is_some() {
        // Rien du vrai disque ne doit entrer dans le faux.
        return Some(b);
    }
    b.apres_corbeille(dossiers, arret).then_some(b)
}
/// `arret` : possible tant que le compte n'est pas fini. Ensuite, Windows va au bout.
pub fn jeter(d: Option<&Dossier>, chemin: &str, arret: &Arc<AtomicBool>) -> Rendu<()> {
    effet(&format!("corbeille {chemin}"), || jeter_par(d, chemin, |g, c| espace::corbeille::jeter(g, c, arret)))
}
/// `faire` : ce qui jette vraiment. Un essai en donne un qui ne sait que noter.
fn jeter_par(d: Option<&Dossier>, chemin: &str, faire: impl Fn(&Garde, &str) -> Result<(), Refus>) -> Rendu<()> {
    let g = garde(d);
    g.refuse(chemin).map_or(Ok(()), Err).and_then(|_| faire(&g, chemin)).map_err(dire)
}

// ------------------------------------------------------------ Tout lire, avec l'autorisation ------

/// Le travail que Windows réserve à l'administrateur : la table du disque, lue d'un trait.
pub const LECTURE_COMPLETE: &str = "fichiers-table";
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[(LECTURE_COMPLETE, travail)];
/// Le temps laissé à celui qui a demandé pour se brancher.
const ACCUEIL: u64 = 15_000;
/// Ce qui passe par le canal : où en est la lecture, autant de fois qu'il faut, puis l'arbre.
const AVANCE: u8 = 1;
const ARBRE: u8 = 2;
/// « C:\ », et rien d'autre.
fn racine_juste(r: &str) -> bool {
    matches!(r.as_bytes(), [l, b':', b'\\'] if l.is_ascii_alphabetic())
}
fn incomplet() -> String {
    t("Windows n'a pas laissé lire ce disque en entier.")
}
/// Du côté qui a les droits. Rien n'est écrit sur le disque : l'arbre passe par le canal, ou disparaît avec ce programme.
fn travail(v: &Value, _: &Dossier, suivre: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let racine = v["racine"].as_str().unwrap_or_default();
    // À blanc, aucun vrai disque n'est ouvert directement, même par quelqu'un qui en aurait déjà les droits.
    if crate::pc::a_blanc() || !racine_juste(racine) {
        return Err(incomplet());
    }
    let s = canal::Sortie::ouvrir(&crate::admin::compte()).map_err(|e| e.to_string())?;
    suivre(json!({ "canal": s.nom }));
    envoyer(s, crate::admin::qui_demande(), |arret, dire| espace::mft::disque(racine, arret, dire))?;
    Ok(Value::Null)
}
fn envoyer(s: canal::Sortie, client: u32, lire: impl FnOnce(&AtomicBool, &(dyn Fn(u64, u64) + Sync)) -> Result<Arbre, Erreur>) -> Rendu<()> {
    if !s.attendre(ACCUEIL, client) {
        return Err(incomplet());
    }
    let (s, arret) = (Mutex::new(s), AtomicBool::new(false));
    let a = lire(&arret, &|lu, total| {
        let mut o = [AVANCE; 17];
        o[1..9].copy_from_slice(&lu.to_le_bytes());
        o[9..].copy_from_slice(&total.to_le_bytes());
        // Il ne répond plus : la personne a quitté l'onglet, ou fermé Opti Monor.
        if s.lock().unwrap_or_else(|e| e.into_inner()).write_all(&o).is_err() {
            arret.store(true, Ordering::Relaxed);
        }
    }).map_err(|e| match e {
        Erreur::PasNtfs => t("Ce disque n'est pas au format NTFS : ce qui est resté fermé ne peut pas être lu."),
        Erreur::Illisible => t("La table de ce disque ne se lit pas comme prévu : la carte reste celle de la lecture ordinaire."),
        Erreur::Total(lu, utilise) => tf("La lecture complète trouve %1, et Windows en compte %2 : elle n'est pas gardée.", &[&crate::pc::taille(lu), &crate::pc::taille(utilise)]),
        Erreur::Droits | Erreur::Arretee => incomplet(),
    })?;
    let mut f = std::io::BufWriter::with_capacity(1 << 18, s.into_inner().unwrap_or_else(|e| e.into_inner()));
    f.write_all(&[ARBRE]).and_then(|_| a.ecrire(&mut f)).and_then(|_| f.flush()).map_err(|_| incomplet())
}
/// De l'autre côté du canal. Rien de ce qui arrive n'est cru sans être vérifié.
fn recevoir(nom: &str, serveur: u32, racine: &str, arret: &AtomicBool, suivre: &dyn Fn(u64, u64)) -> std::io::Result<Arbre> {
    let mut f = std::io::BufReader::with_capacity(1 << 18, canal::Entree::ouvrir(nom, serveur, arret)?);
    loop {
        let mut genre = [0];
        f.read_exact(&mut genre)?;
        match genre[0] {
            AVANCE => {
                let mut o = [[0u8; 8]; 2];
                f.read_exact(&mut o[0])?;
                f.read_exact(&mut o[1])?;
                suivre(u64::from_le_bytes(o[0]), u64::from_le_bytes(o[1]));
            }
            ARBRE => return Arbre::reprendre(&mut f).and_then(|a| if a.racine == racine { Ok(a) } else { Err(std::io::ErrorKind::InvalidData.into()) }),
            _ => return Err(std::io::ErrorKind::InvalidData.into()),
        }
    }
}
/// Lit la table d'un disque, avec l'autorisation de Windows. `Ok(None)` : arrêté avant la fin. `suivre(None)` : l'autorisation est donnée ; puis la part déjà lue.
pub fn tout_lire(d: &Dossier, racine: &str, arret: &AtomicBool, suivre: &(dyn Fn(Option<f32>) + Sync)) -> Rendu<Option<Arbre>> {
    if crate::pc::a_blanc() {
        let _ = effet(&format!("lecture complète de {racine}"), || Ok::<(), String>(()));
        return Err(t("Avec --a-blanc, le disque n'est pas lu en entier."));
    }
    let (fait, recu) = std::thread::scope(|s| {
        let mut lecteur = None;
        let fait = crate::admin::demander_si(LECTURE_COMPLETE, json!({ "racine": racine }), d, &|| !arret.load(Ordering::Relaxed), &mut |x| match x.as_ref().map(|v| &v["canal"]) {
            None => suivre(None),
            Some(Value::String(nom)) if lecteur.is_none() => {
                let (nom, serveur) = (nom.clone(), crate::admin::lance());
                lecteur = Some(s.spawn(move || recevoir(&nom, serveur, racine, arret, &|lu, total| suivre(Some((lu as f32 / total.max(1) as f32).min(1.0))))));
            }
            _ => {}
        });
        (fait, lecteur.map(|l| l.join()))
    });
    if arret.load(Ordering::Relaxed) {
        return Ok(None);
    }
    fait?;
    let Some(Ok(Ok(mut a))) = recu else { return Err(incomplet()) };
    a.date = crate::dates::ici();
    Ok(Some(a))
}

/// Un disque inventé, pour les photos : aucun vrai nom de fichier n'y paraît. Une ligne par fichier, son chemin et sa place en mégaoctets ; la première, la taille du disque et ce qui est utilisé.
#[cfg(feature = "scenario")]
mod faux {
    use super::*;
    fn texte() -> Option<String> {
        std::fs::read_to_string(std::env::var("OPTI_FAUX_DISQUE").ok()?).ok()
    }
    pub fn lecteurs() -> Option<Vec<crate::disque::Lecteur>> {
        let s = texte()?;
        let (total, utilise) = s.lines().next()?.split_once('\t')?;
        let (total, utilise) = (total.parse::<u64>().ok()? << 20, utilise.parse::<u64>().ok()? << 20);
        let l = |racine: &str, nom: &str, windows, total: u64, utilise: u64| crate::disque::Lecteur { racine: racine.into(), nom: nom.into(), total, libre: total - utilise, windows, ..Default::default() };
        Some(vec![l("C:\\", "", true, total, utilise), l("D:\\", "Sauvegardes", false, total / 2, utilise / 5)])
    }
    pub fn arbre(racine: &str) -> Option<Arbre> {
        let s = texte()?;
        let v: Vec<(&str, u64)> = s.lines().skip(1).filter_map(|l| l.split_once('\t')).filter_map(|(c, n)| Some((c, (n.parse::<f64>().ok()? * 1048576.0) as u64))).collect();
        Some(Arbre::inventer(racine, &v))
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::cell::Cell;
    #[test]
    fn seulement_un_disque() {
        crate::langue::forcer(None);
        assert!(racine_juste("C:\\") && !["", "C:", "C:\\Windows", "\\\\.\\C:", "..\\", "\\\\x\\y\\"].iter().any(|r| racine_juste(r)));
        let d = Dossier(std::env::temp_dir().join("opti-rien"));
        assert!(travail(&json!({ "racine": "C:\\Windows" }), &d, &mut |_| panic!("rien ne commence")).is_err());
    }
    /// D'un bout à l'autre, avec un disque inventé : l'avancement, l'arbre, puis plus rien.
    #[test]
    fn par_le_canal() {
        crate::langue::forcer(None);
        let faux = || Arbre::inventer("Q:\\", &[("a\\é.bin", 70_000), ("b.bin", 9000)]);
        let essai = |racine: &str, lire: &(dyn Fn(&AtomicBool, &(dyn Fn(u64, u64) + Sync)) -> Result<Arbre, Erreur> + Sync), arreter_a: u64| {
            let s = canal::Sortie::ouvrir(&crate::pc::sid()).unwrap();
            let (nom, arret, plus) = (s.nom.clone(), AtomicBool::new(false), Cell::new(0));
            std::thread::scope(|t| {
                let e = t.spawn(move || envoyer(s, std::process::id(), lire));
                let r = recevoir(&nom, std::process::id(), racine, &arret, &|lu, _| {
                    plus.set(lu);
                    arret.fetch_or(lu == arreter_a, Ordering::Relaxed);
                });
                (e.join().unwrap(), r.ok().map(|a| a.compte()), plus.get())
            })
        };
        let avance = |_: &AtomicBool, dire: &(dyn Fn(u64, u64) + Sync)| {
            (1..=500).for_each(|n| dire(n, 500));
            Ok(faux())
        };
        assert_eq!(essai("Q:\\", &avance, 0), (Ok(()), Some((79_000, 2)), 500));
        assert_eq!(essai("C:\\", &avance, 0).1, None, "ce n'est pas le disque demandé");
        // La personne quitte l'onglet : la lecture du disque s'arrête elle aussi, au lieu d'aller au bout.
        let sans_fin = |arret: &AtomicBool, dire: &(dyn Fn(u64, u64) + Sync)| {
            let t = std::time::Instant::now();
            for n in 1.. {
                dire(n, u64::MAX);
                if arret.load(Ordering::Relaxed) {
                    return Err(Erreur::Arretee);
                }
                assert!(t.elapsed().as_secs() < 10, "la lecture ne s'arrête pas");
            }
            unreachable!()
        };
        // Ce qui était déjà arrivé se lit encore : l'arrêt compte au morceau suivant.
        let (fait, recu, plus) = essai("Q:\\", &sans_fin, 40);
        assert!(fait == Err(incomplet()) && recu.is_none() && plus >= 40, "{plus}");
        assert!(essai("Q:\\", &|_, _| Err(Erreur::PasNtfs), 0).0.unwrap_err().contains("NTFS"));
    }
    #[test]
    fn examine_ce_qui_n_existe_pas() {
        crate::langue::forcer(None);
        let c = std::env::temp_dir().join(format!("opti-examiner-{}", std::process::id())).display().to_string();
        assert_eq!(examiner(None, &c, &Arc::default(), Contenu::default()), Err(Some("Il n'est plus là, ou Windows ne laisse pas y toucher.".into())));
    }
    /// Chaque refus a sa phrase, et sa traduction.
    #[test]
    fn les_refus() {
        crate::langue::forcer(None);
        for r in [Refus::Racine, Refus::Systeme, Refus::Programmes, Refus::Profil, Refus::Protege, Refus::Lien, Refus::EnLigne, Refus::ContientEnLigne, Refus::Synchronise, Refus::Cache, Refus::Introuvable, Refus::SansCorbeille, Refus::TropGros, Refus::Pleine, Refus::LimiteInconnue, Refus::TropLong, Refus::Parti, Refus::Arrete, Refus::Windows(String::new())] {
            assert!(TEXTES.iter().any(|x| x.0 == dire(r.clone())), "{r:?}");
        }
        let w = std::env::var("SystemRoot").unwrap();
        let exe = std::env::current_exe().unwrap().display().to_string();
        // Ce qui jetterait ne sait ici que noter : même si un refus manquait, rien ne pourrait partir.
        let vus = Cell::new(0);
        let noter = |_: &Garde, _: &str| {
            vus.set(vus.get() + 1);
            Ok(())
        };
        assert_eq!(jeter_par(None, &format!("{w}\\System32"), noter).err().as_deref(), Some("Windows en a besoin."));
        assert!(jeter_par(None, &w, noter).is_err() && jeter_par(None, &exe, noter).is_err());
        assert_eq!(vus.get(), 0);
        // Ce qui n'est pas gardé arrive bien jusque-là, et ce que répond la bibliothèque est dit en clair.
        let f = std::env::temp_dir().join(format!("opti-noter-{}.txt", std::process::id()));
        std::fs::write(&f, "x").unwrap();
        let c = f.display().to_string();
        let r = (jeter_par(None, &c, noter), jeter_par(None, &c, |_, _| Err(Refus::Parti)), f.exists());
        std::fs::remove_file(&f).unwrap();
        assert!(r.0.is_ok() && vus.get() == 1 && r.1.unwrap_err().contains("effacé pour de bon") && r.2);
    }
}
