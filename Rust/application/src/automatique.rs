//! Changer de profil tout seul : quand un jeu s'ouvre, son profil s'applique ; quand il se ferme, la Bureautique revient. Même façon de faire qu'Automatique.ps1.
//! Batteries.exe voit les jeux s'ouvrir et laisse une demande dans un fichier. L'application ouverte s'en charge ; sinon il la lance sans fenêtre, le temps d'appliquer.
//! Seule l'application principale répond aux jeux : tant que cette version-ci est à côté de la 1.11.3, c'est la 1.11.3 qui s'en occupe.
use crate::donnees::{date_ici, lire_json, mot, vrai, Dossier, Value};
use crate::langue::t;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
use windows::Win32::System::Threading::CreateMutexW;

const DEMANDE: &str = "demande.json";
const PARTIE: &str = "partie.json";
const ANNONCE: &str = "annonce.json";
const RACCOURCI: &str = "raccourci.json";
/// Tant que partie.json est là, Batteries.exe redemande le retour : au bout d'une minute, puis de deux.
pub const ESSAIS: i64 = 3;

static PRINCIPALE: AtomicBool = AtomicBool::new(false);
static SANS_FENETRE: AtomicBool = AtomicBool::new(false);
static INSCRITE: AtomicBool = AtomicBool::new(false);

/// Cette version tient la place d'Opti Monor.exe : c'est elle qui répond aux jeux et à l'icône près de l'horloge.
pub fn principale() -> bool {
    PRINCIPALE.load(Relaxed)
}
/// À côté de la 1.11.3 : c'est elle qu'ouvrent les logos et le menu de l'icône, mais pas les jeux.
pub fn inscrite() -> bool {
    INSCRITE.load(Relaxed)
}
/// Lancée par Batteries.exe : rien ne s'affiche, et elle s'arrête dès que c'est fait.
pub fn sans_fenetre() -> bool {
    SANS_FENETRE.load(Relaxed)
}
/// À l'ouverture. Elle est principale quand elle est lancée à la place de la 1.11.3, dans son dossier et sous son nom.
pub fn commencer(args: &[String], d: Option<&Dossier>) {
    SANS_FENETRE.store(args.first().is_some_and(|a| a == "automatique"), Relaxed);
    if cfg!(feature = "scenario") && args.iter().any(|a| a == "--principale") {
        return PRINCIPALE.store(true, Relaxed);
    }
    if cfg!(feature = "scenario") && args.iter().any(|a| a == "--a-cote") {
        return INSCRITE.store(true, Relaxed);
    }
    let chez_elle = d.zip(std::env::current_exe().ok()).is_some_and(|(d, moi)| d.exe().to_string_lossy().eq_ignore_ascii_case(&moi.to_string_lossy()));
    if crate::pc::a_blanc() {
        return;
    }
    if let Some(d) = d.filter(|_| !sans_fenetre() && !cfg!(feature = "scenario")) {
        s_inscrire(d, chez_elle);
    }
    if !chez_elle {
        return;
    }
    // Le verrou que regarde Batteries.exe pour savoir si l'application est ouverte.
    unsafe {
        let h = CreateMutexW(None, true, w!("Local\\OptiMonor.Application"));
        let deja = GetLastError() == ERROR_ALREADY_EXISTS;
        std::mem::forget(h);
        PRINCIPALE.store(!deja, Relaxed);
    }
}

/// Un clic sur les logos des batteries rouvre cette version-ci, tant qu'elle est à côté de la 1.11.3 : Batteries.exe lit son chemin ici.
fn s_inscrire(d: &Dossier, chez_elle: bool) {
    let f = d.donnee("fenetre.txt");
    if chez_elle {
        let _ = std::fs::remove_file(f);
    } else if let Ok(moi) = std::env::current_exe() {
        INSCRITE.store(true, Relaxed);
        let moi = moi.display().to_string();
        if std::fs::read_to_string(&f).ok().as_deref() != Some(&moi) {
            let _ = std::fs::write(f, moi);
        }
    }
}

// ------------------------------------------------------------------ La partie ------

/// Un profil appliqué tout seul, à défaire quand le jeu se ferme.
#[derive(Clone, Debug, PartialEq)]
pub struct Partie {
    pub nom: String,
    pub profil: String,
    pub date: String,
    pub essais: i64,
}
/// Abîmée par un arrêt brusque du PC : il reste quand même la Bureautique à remettre, une fois.
pub fn partie(d: &Dossier) -> Option<Partie> {
    let f = d.donnee(PARTIE);
    if !f.is_file() {
        return None;
    }
    let v = lire_json(&f).unwrap_or(Value::Null);
    Some(if vrai(&v["Nom"]) {
        Partie { nom: mot(&v["Nom"]), profil: mot(&v["Profil"]), date: mot(&v["Date"]), essais: v["Essais"].as_i64().unwrap_or(0) }
    } else {
        Partie { nom: t("Le jeu"), profil: t("Jeu"), date: date_ici(), essais: ESSAIS - 1 }
    })
}
pub fn retenir(d: &Dossier, p: &Partie) -> std::io::Result<()> {
    let mut v = json!({ "Nom": p.nom, "Profil": p.profil, "Date": p.date });
    if p.essais > 0 {
        v["Essais"] = json!(p.essais);
    }
    d.ecrire(PARTIE, &v)
}
pub fn effacer(d: &Dossier) {
    let _ = std::fs::remove_file(d.donnee(PARTIE));
}

// ---------------------------------------------------------------- Les demandes ------

/// Un jeu vient de s'ouvrir, avec le profil qu'il appelle, ou de se fermer.
#[derive(Clone, Debug, PartialEq)]
pub enum Demande {
    Jeu { nom: String, profil: String },
    Fin { nom: String },
}
pub fn attend(d: &Dossier) -> bool {
    d.donnee(DEMANDE).is_file()
}
/// Prend la demande laissée par Batteries.exe.
pub fn prendre(d: &Dossier) -> Option<Demande> {
    let f = d.donnee(DEMANDE);
    let v = lire_json(&f);
    let _ = std::fs::remove_file(&f);
    let v = v?;
    let nom = Some(mot(&v["Nom"])).filter(|n| !n.is_empty())?;
    match mot(&v["Sens"]).as_str() {
        "Jeu" => Some(Demande::Jeu { nom, profil: mot(&v["Profil"]) }),
        "Fin" => Some(Demande::Fin { nom }),
        _ => None,
    }
}
/// Ce que Batteries.exe montrera à côté de l'horloge.
pub fn annoncer(d: &Dossier, titre: &str, texte: &str) {
    let _ = d.ecrire(ANNONCE, &json!({ "Titre": titre, "Texte": texte }));
}
/// Ce qui a été choisi dans le menu de l'icône d'Opti Monor : « Jeu », « Bureau », « MisesAJour » ou « Icone ». Oublié au bout de deux minutes : personne ne s'y attend plus.
/// `libre` : sinon il attend.
pub fn raccourci(d: &Dossier, libre: bool) -> Option<String> {
    let f = d.donnee(RACCOURCI);
    let age = std::fs::metadata(&f).ok()?.modified().ok()?.elapsed().unwrap_or_default();
    let vieux = age > Duration::from_secs(120);
    if !vieux && !libre {
        return None;
    }
    let v = lire_json(&f);
    let _ = std::fs::remove_file(&f);
    v.filter(|_| !vieux).map(|v| mot(&v["Action"]))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn demandes_et_partie() {
        crate::langue::forcer(None);
        let d = Dossier(std::env::temp_dir().join(format!("opti-auto-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("x").parent().unwrap()).unwrap();
        assert!(!attend(&d) && prendre(&d).is_none() && partie(&d).is_none() && raccourci(&d, true).is_none());
        d.ecrire(DEMANDE, &json!({ "Sens": "Jeu", "Nom": "Fortnite", "Profil": "ab" })).unwrap();
        assert!(attend(&d));
        assert_eq!(prendre(&d), Some(Demande::Jeu { nom: "Fortnite".into(), profil: "ab".into() }));
        assert!(!attend(&d));
        d.ecrire(DEMANDE, &json!({ "Sens": "Fin" })).unwrap();
        assert!(prendre(&d).is_none() && !attend(&d));
        let p = Partie { nom: "Fortnite".into(), profil: "Jeu".into(), date: "2026-12-27T14:03:00".into(), essais: 1 };
        retenir(&d, &p).unwrap();
        assert_eq!(partie(&d), Some(p));
        std::fs::write(d.donnee(PARTIE), "{ab").unwrap();
        assert_eq!(partie(&d).map(|p| (p.nom, p.essais)), Some(("Le jeu".into(), 2)));
        effacer(&d);
        assert!(partie(&d).is_none());
        // À côté, elle laisse son chemin aux logos ; à la place de la 1.11.3, elle le reprend.
        s_inscrire(&d, false);
        assert_eq!(std::fs::read_to_string(d.donnee("fenetre.txt")).unwrap(), std::env::current_exe().unwrap().display().to_string());
        assert!(inscrite());
        s_inscrire(&d, true);
        assert!(!d.donnee("fenetre.txt").exists());
        d.ecrire(RACCOURCI, &json!({ "Action": "Jeu" })).unwrap();
        assert_eq!((raccourci(&d, false), raccourci(&d, true), raccourci(&d, true)), (None, Some("Jeu".into()), None));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
