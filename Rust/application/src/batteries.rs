//! Les batteries et leurs logos. La lecture et les logos restent dans `Batteries.exe`, le programme de la 1.11.3 ; ici, les règles d'affichage et les choix.
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::systeme;
use serde_json::{json, Value};
use std::path::PathBuf;
use windows::Win32::System::Registry::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Batterie {
    pub nom: String,
    pub genre: String,
    pub pourcent: i32,
    pub charge: bool,
    pub minutes: i32,
    pub source: String,
    /// En minutes, 0 si on ne sait pas : jusqu'à la batterie vide, ou pleine si elle se charge.
    pub reste: i32,
    pub veille: bool,
    pub environ: bool,
}

/// Les mêmes couleurs que dans la barre des tâches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Teinte {
    Charge,
    Critique,
    Basse,
    Moyenne,
    Haute,
    Texte,
}

impl Batterie {
    /// Le pourcentage : vert en charge, rouge sous 15 %, orange sous 30 %, jaune jusqu'à 50 %.
    pub fn teinte(&self) -> Teinte {
        match self.pourcent {
            _ if self.charge && !self.veille => Teinte::Charge,
            ..15 => Teinte::Critique,
            15..30 => Teinte::Basse,
            30..=50 => Teinte::Moyenne,
            _ => Teinte::Texte,
        }
    }
    /// Au-dessus de 50 %, la jauge est bleue.
    pub fn jauge(&self) -> Teinte {
        if self.teinte() == Teinte::Texte { Teinte::Haute } else { self.teinte() }
    }
    /// Le dessin aussi, et il reste bleu en charge.
    pub fn dessin(&self) -> Teinte {
        if self.jauge() == Teinte::Charge { Teinte::Haute } else { self.jauge() }
    }
    pub fn source(&self) -> String {
        let environ = if self.environ { t(", niveau approximatif") } else { String::new() };
        tf("Lu par %1 %2%3.", &[&self.source, &age(self.minutes), &environ])
    }
    pub fn en_charge(&self) -> bool {
        self.charge && !self.veille
    }
    /// Le temps qui reste, à lire juste sous le nom. Vide : rien à dire.
    pub fn reste(&self) -> String {
        match (self.en_charge(), self.reste > 0) {
            (true, true) if self.pourcent < 100 => tf("Pleine dans %1 environ", &[&duree(self.reste)]),
            (true, _) => String::new(),
            (false, true) => tf("Encore %1 environ", &[&duree(self.reste)]),
            // Un modèle que personne n'annonce : il faut d'abord l'avoir vu baisser un peu.
            (false, false) if !self.veille && self.pourcent > 0 => t("Temps restant : mesure en cours"),
            _ => String::new(),
        }
    }
    /// Tout, sur une ligne : le temps qui reste d'abord.
    pub fn detail(&self) -> String {
        let reste = self.reste();
        if reste.is_empty() { self.mesure() } else { format!("{reste}. {}", self.mesure()) }
    }
    /// Ce qu'il fait, et d'où vient la mesure.
    pub fn mesure(&self) -> String {
        let etat = if self.veille {
            t("Éteint ou en veille.")
        } else if self.charge {
            t(if self.pourcent >= 100 { "Chargé, sur son câble." } else { "En charge." })
        } else {
            String::new()
        };
        format!("{etat} {}", self.source()).trim().to_string()
    }
}
/// « 40 min », « 1 h 30 », « 12 h » : une estimation, donc sans fausse précision. Comme au survol des logos.
pub fn duree(minutes: i32) -> String {
    let arrondi = |n: i32| ((minutes as f32 / n as f32).round() as i32 * n).max(n);
    match minutes {
        ..58 => tf("%1 min", &[&arrondi(5)]),
        58..173 if arrondi(15) % 60 != 0 => tf("%1 h %2", &[&(arrondi(15) / 60), &format!("{:02}", arrondi(15) % 60)]),
        58..173 => tf("%1 h", &[&(arrondi(15) / 60)]),
        _ => tf("%1 h", &[&(arrondi(60) / 60)]),
    }
}
pub fn age(m: i32) -> String {
    match m {
        ..2 => t("à l'instant"),
        2..90 => tf("il y a %1 min", &[&m]),
        90..2880 => tf("il y a %1 h", &[&(m as f64 / 60.0).round_ties_even()]),
        _ => tf("il y a %1 jours", &[&(m as f64 / 1440.0).round_ties_even()]),
    }
}
pub fn pourcent(n: i32) -> String {
    tf("%1 %", &[&n])
}

/// Une ligne par appareil : nom, genre, niveau, en charge, minutes, source, heures restantes, en veille, niveau approximatif, minutes restantes. Un ancien Batteries.exe ne donne que les heures.
pub fn comprendre(texte: &str) -> Vec<Batterie> {
    texte
        .trim_start_matches('\u{feff}')
        .lines()
        .filter_map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            let n = |i: usize| c.get(i).and_then(|x| x.trim().parse::<i32>().ok()).unwrap_or(0);
            let oui = |i: usize| c.get(i).is_some_and(|x| x.trim() == "1");
            (c.len() >= 3 && !c[0].is_empty()).then(|| Batterie { nom: c[0].into(), genre: c[1].into(), pourcent: n(2), charge: oui(3), minutes: n(4), source: c.get(5).copied().unwrap_or("").into(), reste: if c.len() > 9 { n(9) } else { n(6) * 60 }, veille: oui(7), environ: oui(8) })
        })
        .collect()
}

/// Lance `Batteries.exe` et attend sa réponse. Hors du fil de la fenêtre.
pub fn demander(d: &Dossier, mot: &str, secondes: u64) -> Result<String, String> {
    if A_BLANC.load(std::sync::atomic::Ordering::Relaxed) {
        if let Ok(t) = std::fs::read_to_string(d.donnee(&format!("essai-{mot}.txt"))) {
            return Ok(t);
        }
    }
    let exe = d.batteries_exe();
    if !exe.is_file() {
        return Err(t("Il manque le fichier Application\\Lanceur\\Batteries.exe."));
    }
    crate::pc::commande(&exe.display().to_string(), &[mot], secondes).map(|s| s.texte).map_err(|_| t("La lecture des batteries n'a pas répondu."))
}
pub fn lire(d: &Dossier) -> Result<Vec<Batterie>, String> {
    demander(d, "lire", 8).map(|t| comprendre(&t))
}

// ----------------------------------------------------------------- Choix ------

pub const TAILLE: (i64, i64, i64) = (14, 32, 20);

/// Où se mettent les logos sur un écran.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Debut,
    /// Contre le bouton Démarrer, qui bouge à chaque application ouverte quand la barre est centrée.
    Demarrer,
    Horloge,
}
impl Place {
    pub fn mot(self) -> &'static str {
        match self {
            Place::Debut => "debut",
            Place::Demarrer => "demarrer",
            Place::Horloge => "horloge",
        }
    }
}
/// Le Batteries.exe de ce dossier sait mettre les logos ailleurs sur chaque écran.
pub fn par_ecran(d: &Dossier) -> bool {
    version(d) >= [1, 1]
}
/// Il sait déconnecter une manette, et cacher la barre des tâches d'un écran.
pub fn sait_couper(d: &Dossier) -> bool {
    version(d) >= [1, 3]
}
/// Il sait régler la souris sans G HUB.
pub fn sait_souris(d: &Dossier) -> bool {
    version(d) >= [1, 5]
}
/// Il sait ouvrir la recherche d'Opti Monor quand on tape dans le menu Démarrer.
pub fn sait_recherche(d: &Dossier) -> bool {
    version(d) >= [1, 6]
}
/// Les deux premiers nombres de sa version. Relue seulement quand le fichier change.
fn version(d: &Dossier) -> [u32; 2] {
    type Vu = (PathBuf, Option<std::time::SystemTime>, [u32; 2]);
    static VU: std::sync::Mutex<Option<Vu>> = std::sync::Mutex::new(None);
    let exe = d.batteries_exe();
    let date = std::fs::metadata(&exe).and_then(|m| m.modified()).ok();
    let mut vu = VU.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(v) = vu.as_ref().filter(|v| v.0 == exe && v.1 == date) {
        return v.2;
    }
    let lue = systeme::fiche_fichier(&exe, "FileVersion").unwrap_or_default();
    let mut n = lue.split('.').map(|x| x.trim().parse().unwrap_or(0));
    let v = [n.next().unwrap_or(0), n.next().unwrap_or(0)];
    *vu = Some((exe, date, v));
    v
}
/// Un choix à la fois : chacun relit le fichier avant d'y écrire.
static ECRITURE: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// `batteries.json`, avec les valeurs de départ de la 1.11.3.
#[derive(Clone, Debug, PartialEq)]
pub struct Logos(pub Value);
impl Logos {
    pub fn lire(d: &Dossier) -> Logos {
        let mut v = d.lire("batteries.json");
        if !v.is_object() {
            v = json!({});
        }
        for (k, x) in [("Masques", json!([])), ("BarresCachees", json!([])), ("Actif", json!(false)), ("Rig", json!(false)), ("Icones", json!(false)), ("Jeux", json!(false)), ("Souris", json!(false)), ("Recherche", json!(false)), ("Gauche", json!(false)), ("Taille", Value::Null), ("Demarrage", json!(true)), ("Prevenir", json!(true)), ("Raccourcis", Value::Null)] {
            if v.get(k).is_none() {
                v[k] = x;
            }
        }
        Logos(v)
    }
    pub fn oui(&self, k: &str) -> bool {
        vrai(&self.0[k])
    }
    pub fn masque(&self, id: &str) -> bool {
        liste(&self.0["Masques"]).into_iter().any(|m| mot(m) == id)
    }
    /// La barre des tâches est cachée sur cet écran.
    pub fn sans_barre(&self, id: &str) -> bool {
        liste(&self.0["BarresCachees"]).into_iter().any(|m| mot(m) == id)
    }
    /// Il n'y a plus de barre nulle part, et c'est voulu. Sinon Batteries.exe en laisse toujours une, par exemple quand un écran est débranché.
    pub fn sans_aucune_barre(&self, ecrans: &[crate::affichage::Ecran], partout: bool) -> bool {
        let mut v = ecrans.iter().filter(|e| partout || e.principal).peekable();
        v.peek().is_some() && v.all(|e| self.sans_barre(&e.id))
    }
    /// Met un écran dans une liste, ou l'en retire.
    pub fn lister(&mut self, table: &str, id: &str, oui: bool) {
        let mut m: Vec<Value> = liste(&self.0[table]).into_iter().filter(|m| mot(m) != id).cloned().collect();
        if oui {
            m.push(json!(id));
        }
        self.0[table] = Value::Array(m);
    }
    /// Un écran sans choix à lui suit celui de la 1.11.3, le même pour tous.
    pub fn place(&self, id: &str) -> Place {
        match self.0["Places"][id].as_str() {
            Some("debut") => Place::Debut,
            Some("demarrer") => Place::Demarrer,
            Some(_) => Place::Horloge,
            None if self.oui("Gauche") => Place::Debut,
            None => Place::Horloge,
        }
    }
    pub fn decalage(&self, id: &str) -> i64 {
        self.0["Decalages"][id].as_i64().unwrap_or(0).max(0)
    }
    /// Une nouvelle place part de zéro : l'ancien décalage n'y voudrait plus rien dire.
    pub fn placer(&mut self, id: &str, p: Place) {
        self.ranger("Places", id, json!(p.mot()));
        self.ranger("Decalages", id, json!(0));
    }
    pub fn decaler(&mut self, id: &str, n: i64) {
        self.ranger("Decalages", id, json!(n));
    }
    fn ranger(&mut self, table: &str, id: &str, v: Value) {
        if !self.0[table].is_object() {
            self.0[table] = json!({});
        }
        self.0[table][id] = v;
    }
    /// 0 : la taille des icônes à côté de l'horloge. Tant que rien n'est choisi, seulement si TrayCompact est ouvert.
    pub fn taille(&self) -> i64 {
        self.0["Taille"].as_i64().unwrap_or_else(|| if systeme::processus(&["TrayCompact"]).is_empty() { TAILLE.2 } else { 0 })
    }
    /// L'icône d'Opti Monor vient avec le reste, tant que personne ne l'a coupée.
    pub fn raccourcis(&self) -> bool {
        if self.0["Raccourcis"].is_null() { self.oui("Actif") || self.oui("Jeux") || self.oui("Icones") || self.oui("Souris") || self.oui("Recherche") } else { self.oui("Raccourcis") }
    }
    /// Le même programme affiche les logos, voit les jeux s'ouvrir, garde les icônes visibles, montre celle d'Opti Monor, cache des barres, surveille les manettes coupées et redonne ses réglages à la souris.
    pub fn avec_windows(&self, d: &Dossier) -> bool {
        (self.oui("Actif") && self.oui("Demarrage")) || self.oui("Jeux") || self.oui("Icones") || self.oui("Raccourcis") || self.oui("Souris") || self.oui("Recherche") || self.barres_cachees() || crate::manettes::gardees(d)
    }
    pub fn barres_cachees(&self) -> bool {
        !liste(&self.0["BarresCachees"]).is_empty()
    }
}

const DEMARRAGE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTORISE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const NOM_TACHE: &str = "Opti Monor Batteries";

fn echapper(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}
/// La même tâche que celle de la 1.11.3 : elle lance le même programme.
pub fn tache(exe: &str, moi: &str) -> String {
    let (exe, moi) = (echapper(exe), echapper(moi));
    format!(
        r#"<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Author>Opti Monor</Author><Description>Affiche les batteries et l'icône d'Opti Monor dans la barre des tâches, et applique le profil des jeux. Se règle dans Opti Monor, onglets Batteries, Barre des tâches et Profils.</Description></RegistrationInfo>
  <Triggers><LogonTrigger><Enabled>true</Enabled><UserId>{moi}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="Author"><UserId>{moi}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings><MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy><DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries><StopIfGoingOnBatteries>false</StopIfGoingOnBatteries><ExecutionTimeLimit>PT0S</ExecutionTimeLimit><Priority>5</Priority></Settings>
  <Actions Context="Author"><Exec><Command>{exe}</Command><Arguments>demarrage</Arguments></Exec></Actions>
</Task>
"#
    )
}
fn regler_demarrage(d: &Dossier, actif: bool) -> Result<(), String> {
    let exe = d.batteries_exe().display().to_string();
    effet(&format!("démarrage avec Windows : {actif}"), || {
        systeme::reg_enlever(DEMARRAGE, NOM_TACHE); // l'ancienne façon de faire
        if !actif {
            systeme::tache_enlever(NOM_TACHE);
            return Ok(());
        }
        systeme::tache_ecrire(NOM_TACHE, &tache(&exe, &systeme::moi()), false).or_else(|_| {
            // Si Windows refuse la tâche, les logos passent par la liste « Applications de démarrage ».
            systeme::reg_ecrire(DEMARRAGE, NOM_TACHE, REG_SZ, &systeme::utf16(&format!("\"{exe}\" demarrage")))?;
            systeme::reg_enlever(AUTORISE, NOM_TACHE);
            windows::core::Result::Ok(())
        })
    })
}
/// Ce que Windows lance au démarrage pour les logos : de ce dossier, ou d'un ancien.
pub fn programme_de_windows() -> String {
    systeme::tache_commande(NOM_TACHE)
}
/// Des logos lancés par une autre copie de l'application suivraient ses réglages à elle : ils laissent la place.
fn arreter_anciens(d: &Dossier) -> windows::core::Result<()> {
    let ici = d.batteries_exe().display().to_string();
    for p in systeme::processus(&["Batteries"]) {
        let Some(c) = p.chemin().filter(|c| !c.eq_ignore_ascii_case(&ici)) else { continue };
        if systeme::fiche_fichier(&PathBuf::from(&c), "ProductName").as_deref() == Some("Opti Monor") {
            p.arreter()?;
            // Arrêté de force, il peut laisser une barre des tâches cachée : lui-même sait la remettre. Son gardien vient peut-être d'être arrêté aussi.
            if PathBuf::from(&c).ancestors().nth(2).is_some_and(|a| a.join("Donnees\\barres.txt").is_file()) {
                let _ = crate::pc::commande(&c, &["gardien", "2147483646"], 5); // un numéro que personne ne porte : il remet tout de suite
            }
        }
    }
    Ok(())
}

/// Le programme des logos d'un autre dossier tourne : il redonne à la souris ses réglages à lui, une fois par minute.
pub fn autre_ouvert(d: &Dossier) -> bool {
    let ici = d.batteries_exe().display().to_string();
    systeme::processus(&["Batteries"]).iter().filter_map(|p| p.chemin()).any(|c| !c.eq_ignore_ascii_case(&ici) && systeme::fiche_fichier(&PathBuf::from(&c), "ProductName").as_deref() == Some("Opti Monor"))
}
/// La personne repart à zéro ici : celui de l'ancien dossier s'arrête, et Windows ne le lance plus.
pub fn ecarter_anciens(d: &Dossier) -> Result<(), String> {
    effet("ancien programme des logos arrêté", || arreter_anciens(d).map_err(|e| e.to_string()))?;
    let exe = systeme::tache_commande(NOM_TACHE);
    if exe.is_empty() || exe.trim_matches('"').eq_ignore_ascii_case(&d.batteries_exe().display().to_string()) { Ok(()) } else { regler_demarrage(d, false) }
}

/// À l'ouverture : les logos reviennent s'ils s'étaient arrêtés (« Quitter Opti Monor », par exemple). Déjà là, un second départ ne fait rien.
/// Si le dossier de l'application a été déplacé, Windows les cherche encore à l'ancien endroit : c'est corrigé aussi.
pub fn revenir(d: &Dossier) {
    let l = Logos::lire(d);
    if !["Actif", "Jeux", "Icones", "Souris", "Recherche"].iter().any(|c| l.oui(c)) && !l.raccourcis() && !l.barres_cachees() && !crate::manettes::gardees(d) || !d.batteries_exe().is_file() {
        return;
    }
    let exe = d.batteries_exe().display().to_string();
    let fait = effet("logos rallumés", || {
        arreter_anciens(d).map_err(|e| e.to_string())?;
        systeme::ouvrir(&exe, "")
    });
    let fait = fait.and_then(|_| if l.avec_windows(d) && !systeme::tache_commande(NOM_TACHE).eq_ignore_ascii_case(&exe) { regler_demarrage(d, true) } else { Ok(()) });
    if let Err(e) = fait {
        crate::fenetre::noter(&format!("les logos ne sont pas revenus : {e}"));
    }
}

/// Un choix fait dans l'onglet.
#[derive(Clone, Debug, PartialEq)]
pub enum Choix {
    Afficher(bool),
    Demarrage(bool),
    Gauche(bool),
    /// L'écran, son titre, et la place des logos dessus.
    Place(String, String, Place),
    Ecran(String, String, bool),
    /// La barre des tâches elle-même, sur cet écran.
    Barre(String, String, bool),
    Taille(i64),
    Prevenir(bool),
    Rig(bool),
    /// Changer de profil tout seul au lancement d'un jeu : le même programme voit les jeux s'ouvrir.
    Jeux(bool),
    /// Toutes les icônes à côté de l'horloge restent visibles : il s'occupe aussi des prochaines.
    Icones(bool),
    /// L'icône d'Opti Monor à côté de l'horloge.
    Raccourcis(bool),
    /// Redonner ses réglages à la souris quand elle se rallume.
    Souris(bool),
    /// Notre recherche à la place de celle de Windows.
    Recherche(bool),
}

/// Batteries.exe part avec Windows s'il a quelque chose à faire, et tout de suite si on vient de le lui demander.
pub fn suivre_windows(d: &Dossier, l: &Logos, lancer: bool) -> Result<(), String> {
    regler_demarrage(d, l.avec_windows(d))?;
    if lancer { effet("Batteries.exe lancé", || systeme::ouvrir(&d.batteries_exe().display().to_string(), "")) } else { Ok(()) }
}
/// Toutes visibles, ou comme avant.
fn regler_icones(d: &Dossier, montrer: bool) -> Result<(), String> {
    let exe = d.batteries_exe();
    if !exe.is_file() {
        return Err(t("Il manque le fichier Application\\Lanceur\\Batteries.exe."));
    }
    let sujet = t("Le réglage des icônes");
    let r = crate::pc::faire_commande(&exe.display().to_string(), &["icones", if montrer { "montrer" } else { "rendre" }], 6).map_err(|_| tf("%1 ne répond pas.", &[&sujet]))?;
    match r.code {
        0 => Ok(()),
        1 if !r.texte.trim().is_empty() => Err(crate::langue::lire(r.texte.trim().trim_start_matches("ERREUR\t"))),
        _ => Err(tf("%1 a eu un problème. Redémarre le PC puis réessaie.", &[&sujet])),
    }
}

/// Les logos déjà affichés relisent leurs choix tout de suite, au lieu d'attendre leur prochaine seconde.
fn prevenir_logos() {
    use windows::Win32::Foundation::{LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW};
    if A_BLANC.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    unsafe {
        if let Ok(f) = FindWindowW(None, windows::core::w!("Opti Monor Batteries Ecoute")) {
            let _ = PostMessageW(Some(f), 0x8001, WPARAM(0), LPARAM(0));
        }
    }
}
/// Déplace les logos d'un écran, en pixels à 100 %. Pendant qu'on glisse le curseur, ils suivent.
pub fn decaler(d: &Dossier, id: &str, n: i64) -> Result<(), String> {
    {
        let _seul = ECRITURE.lock();
        let mut l = Logos::lire(d);
        if l.decalage(id) != n {
            l.decaler(id, n);
            d.ecrire("batteries.json", &l.0).map_err(|e| e.to_string())?;
        }
    }
    prevenir_logos();
    Ok(())
}
/// Garde le choix, fait ce qu'il demande, et rend la phrase à montrer. Hors du fil de la fenêtre.
pub fn appliquer(d: &Dossier, c: &Choix) -> String {
    if let Choix::Icones(a) = c {
        if let Err(e) = regler_icones(d, *a) {
            return tf("Les icônes n'ont pas pu être changées : %1", &[&e]);
        }
    }
    let seul = ECRITURE.lock();
    let mut l = Logos::lire(d);
    match c {
        Choix::Afficher(a) => l.0["Actif"] = json!(a),
        Choix::Demarrage(a) => l.0["Demarrage"] = json!(a),
        Choix::Gauche(a) => l.0["Gauche"] = json!(a),
        Choix::Place(id, _, p) => l.placer(id, *p),
        Choix::Ecran(id, _, a) => l.lister("Masques", id, !a),
        Choix::Barre(id, _, a) => {
            l.lister("BarresCachees", id, !a);
            l.0["ToutesCachees"] = json!(!a && l.sans_aucune_barre(&crate::affichage::lire(), systeme::barre_partout()));
        }
        Choix::Taille(n) => l.0["Taille"] = json!(n),
        Choix::Prevenir(a) => l.0["Prevenir"] = json!(a),
        Choix::Rig(a) => l.0["Rig"] = json!(a),
        Choix::Jeux(a) => l.0["Jeux"] = json!(a),
        Choix::Icones(a) => l.0["Icones"] = json!(a),
        Choix::Raccourcis(a) => l.0["Raccourcis"] = json!(a),
        Choix::Souris(a) => l.0["Souris"] = json!(a),
        Choix::Recherche(a) => l.0["Recherche"] = json!(a),
    }
    if let Err(e) = d.ecrire("batteries.json", &l.0) {
        return tf("Ce choix n'a pas pu être gardé : %1", &[&e]);
    }
    drop(seul);
    prevenir_logos();
    match c {
        Choix::Afficher(a) => {
            let fait = regler_demarrage(d, l.avec_windows(d)).and_then(|_| {
                effet(if *a { "logos lancés" } else { "logos des autres copies arrêtés" }, || {
                    arreter_anciens(d).map_err(|e| e.to_string())?;
                    // Ceux de cette copie s'arrêtent tout seuls, en lisant le fichier ; déjà ouverts, un second départ ne fait rien.
                    if *a { systeme::ouvrir(&d.batteries_exe().display().to_string(), "") } else { Ok(()) }
                })
            });
            match fait {
                Err(e) => tf("Les logos n'ont pas pu être changés : %1", &[&e]),
                _ if !a => t("Logos retirés de la barre des tâches."),
                _ if l.oui("Demarrage") => t("Les logos arrivent dans la barre des tâches. Ils reviendront à chaque démarrage de Windows."),
                _ => t("Les logos arrivent dans la barre des tâches."),
            }
        }
        Choix::Jeux(a) => match regler_demarrage(d, l.avec_windows(d)).and_then(|_| if *a { effet("Batteries.exe lancé", || systeme::ouvrir(&d.batteries_exe().display().to_string(), "")) } else { Ok(()) }) {
            Err(e) => tf("Ce choix n'a pas pu être enregistré : %1", &[&e]),
            _ => t(if *a { "Le profil d'un jeu s'appliquera à son ouverture, même quand Opti Monor est fermé." } else { "Les profils ne changent plus tout seuls." }),
        },
        Choix::Icones(a) => match suivre_windows(d, &l, *a) {
            Err(e) => tf("Les icônes n'ont pas pu être changées : %1", &[&e]),
            _ if !a => t("Les icônes redeviennent comme avant, visibles ou derrière la flèche."),
            _ if crate::pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber").parse::<u32>().unwrap_or(0) < 22000 => t("Toutes les icônes seront visibles à la prochaine ouverture de session."),
            _ => t("Toutes les icônes restent visibles, même celles des prochains programmes."),
        },
        Choix::Raccourcis(a) => match suivre_windows(d, &l, *a) {
            Err(e) => tf("L'icône n'a pas pu être changée : %1", &[&e]),
            _ => t(if *a { "L'icône d'Opti Monor arrive à côté de l'horloge. Fais un clic droit dessus." } else { "L'icône d'Opti Monor est retirée." }),
        },
        Choix::Souris(a) => match suivre_windows(d, &l, *a) {
            Err(e) => tf("Ce choix n'a pas pu être enregistré : %1", &[&e]),
            _ => t(if *a { "Ta souris retrouvera ses réglages chaque fois qu'elle se rallume." } else { "Opti Monor ne redonne plus ses réglages à la souris." }),
        },
        Choix::Recherche(a) => match suivre_windows(d, &l, *a) {
            Err(e) => tf("Ce choix n'a pas pu être enregistré : %1", &[&e]),
            _ => t(if *a { "Taper dans le menu Démarrer ouvrira la recherche d'Opti Monor." } else { "Opti Monor n'écoute plus le menu Démarrer." }),
        },
        Choix::Demarrage(a) => match regler_demarrage(d, l.avec_windows(d)) {
            Err(e) => tf("Le démarrage des logos n'a pas pu être changé : %1", &[&e]),
            _ => t(if *a { "Les logos s'afficheront dès l'ouverture de Windows." } else { "Les logos ne s'afficheront plus tout seuls au démarrage de Windows." }),
        },
        Choix::Gauche(a) => t(if *a { "Logos au début de la barre des tâches." } else { "Logos à côté de l'horloge." }),
        Choix::Place(_, titre, p) => tf(match p {
            Place::Debut => "Sur %1 : logos au début de la barre des tâches.",
            Place::Demarrer => "Sur %1 : logos à côté du logo Windows. Ils le suivent quand il bouge.",
            Place::Horloge => "Sur %1 : logos à côté de l'horloge.",
        }, &[titre]),
        Choix::Ecran(_, titre, a) => tf(if *a { "Logos affichés sur %1." } else { "Logos masqués sur %1." }, &[titre]),
        // Remise alors que le programme s'est arrêté : il repart pour rendre celles qu'il a cachées.
        Choix::Barre(_, titre, a) => match suivre_windows(d, &l, !a || d.donnee("barres.txt").is_file()) {
            Err(e) => tf("La barre des tâches n'a pas pu être changée : %1", &[&e]),
            _ => tf(if *a { "Barre des tâches affichée sur %1." } else { "Barre des tâches cachée sur %1. Les fenêtres agrandies prennent sa place." }, &[titre]),
        },
        Choix::Taille(0) => t("Logos à la même taille que les icônes de la barre des tâches."),
        Choix::Taille(n) => tf("Logos en %1 pixels.", &[n]),
        Choix::Prevenir(a) => t(if *a { "Windows te préviendra quand une batterie passe sous 15 %." } else { "Plus de message quand une batterie est faible." }),
        Choix::Rig(a) => t(if *a { "La batterie du casque RIG est affichée." } else { "Plus rien n'est demandé au casque RIG." }),
    }
}

// ------------------------------------------------------ Casque RIG ------

pub fn rig_connu() -> bool {
    systeme::reg_existe(HKEY_LOCAL_MACHINE, "SYSTEM\\CurrentControlSet\\Enum\\USB\\VID_3285&PID_0A75")
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EssaiRig {
    /// Rien, attente, faux, ou le résultat de Rig.cs.
    pub etat: String,
    pub pourcent: i32,
    pub charge: bool,
    pub environ: bool,
}
const MOTS_RIG: &[(&str, &str)] = &[
    ("", "Son récepteur USB devrait pouvoir donner le niveau de la batterie, mais cette lecture n'a pas encore été essayée sur un vrai casque RIG. Allume ton casque, puis clique sur « Essayer » : son niveau est demandé, aucun réglage n'est changé."),
    ("attente", "Question posée au casque..."),
    ("absent", "Son récepteur USB n'est pas branché. Branche-le, allume le casque, puis réessaie."),
    ("occupe", "Un autre logiciel se sert du récepteur. Ferme-le, puis réessaie."),
    ("eteint", "Le récepteur répond, mais le casque est éteint. Allume-le, puis réessaie."),
    ("muet", "Le récepteur n'a pas répondu comme prévu, alors rien d'autre n'a été demandé. Le détail peut aider à comprendre pourquoi."),
    ("sans", "Le casque répond, mais il ne donne pas son niveau. Le détail peut aider à comprendre pourquoi."),
    ("faux", "Rien n'est affiché, puisque ce niveau n'était pas le bon. Le détail peut aider à comprendre pourquoi."),
];
impl EssaiRig {
    pub fn phrase(&self) -> String {
        t(MOTS_RIG.iter().find(|m| m.0 == self.etat).map_or("", |m| m.1))
    }
    pub fn comprendre(sortie: &str) -> EssaiRig {
        let c: Vec<&str> = sortie.lines().rfind(|l| !l.trim().is_empty()).unwrap_or("").split('\t').map(str::trim).collect();
        if c.len() == 4 && (c[0] == "lu" || MOTS_RIG.iter().any(|m| m.0 == c[0])) {
            return EssaiRig { etat: c[0].into(), pourcent: c[1].parse().unwrap_or(0), charge: c[2] == "1", environ: c[3] == "1" };
        }
        EssaiRig { etat: "muet".into(), ..Default::default() }
    }
}
pub fn essayer_rig(d: &Dossier) -> EssaiRig {
    demander(d, "rig", 30).map_or_else(|_| EssaiRig { etat: "muet".into(), ..Default::default() }, |t| EssaiRig::comprendre(&t))
}

// -------------------------------------- Les autres logiciels de batterie ------

#[derive(Clone, Debug, PartialEq)]
pub struct Autre {
    pub processus: &'static str,
    pub nom: &'static str,
    cle: &'static str,
    commande: String,
    exe: String,
    pub ouvert: bool,
    pub demarre: bool,
}

pub fn autres() -> Vec<Autre> {
    let v = |n: &str| std::env::var(n).unwrap_or_default();
    let hub = [format!("{}\\Programs\\battery-hub\\Battery Hub.exe", v("LOCALAPPDATA")), format!("{}\\Programs\\Battery Hub\\Battery Hub.exe", v("LOCALAPPDATA"))];
    let connus = [
        ("BatteryHub", "BatteryHub", "WirelessBattery", vec![format!("{}\\BatteryHub\\BatteryHub.exe", v("ProgramFiles"))]),
        ("Battery Hub", "Battery Hub", "electron.app.Battery Hub", hub.to_vec()),
        ("Cloud2BatteryMonitorUI", "HyperX Cloud 2 Battery Monitor", "Cloud2BatteryMonitor", vec![]),
    ];
    let ouverts = systeme::processus(&connus.iter().map(|c| c.0).collect::<Vec<_>>());
    connus
        .into_iter()
        .filter_map(|(processus, nom, cle, places)| {
            let commande = systeme::reg_texte(HKEY_CURRENT_USER, DEMARRAGE, cle).unwrap_or_default();
            let ici = ouverts.iter().find(|p| p.nom.eq_ignore_ascii_case(processus));
            let exe = programme(&commande).or_else(|| ici.and_then(|p| p.chemin())).or_else(|| places.into_iter().find(|f| std::path::Path::new(f).is_file())).unwrap_or_default();
            if ici.is_none() && !std::path::Path::new(&exe).is_file() {
                return None; // pas sur ce PC
            }
            let coupe = systeme::reg_octets(HKEY_CURRENT_USER, AUTORISE, cle).and_then(|o| o.first().copied()).is_some_and(|o| o % 2 == 1);
            Some(Autre { processus, nom, cle, demarre: !commande.is_empty() && !coupe, commande, exe, ouvert: ici.is_some() })
        })
        .collect()
}
/// Le programme d'une ligne de démarrage : entre guillemets, ou jusqu'à « .exe ».
fn programme(c: &str) -> Option<String> {
    let c = c.trim();
    if let Some(r) = c.strip_prefix('"') {
        return r.split_once('"').map(|x| x.0.to_string()).filter(|x| !x.is_empty());
    }
    c.to_lowercase().find(".exe").map(|i| c[..i + 4].to_string())
}
impl Autre {
    #[cfg(feature = "scenario")]
    pub fn faux(ouvert: bool) -> Autre {
        Autre { processus: "rien", nom: "DSX", cle: "rien", commande: String::new(), exe: String::new(), ouvert, demarre: false }
    }
    pub fn ouvrir(&self, oui: bool) -> String {
        let fait = effet(&format!("{} ouvert : {oui}", self.nom), || {
            if !oui {
                return systeme::processus(&[self.processus]).iter().try_for_each(|p| p.arreter()).map_err(|e| e.to_string());
            }
            let suite = self.commande.to_lowercase().find(".exe").map(|i| self.commande[i + 4..].trim_start_matches('"').trim()).unwrap_or("");
            systeme::ouvrir(&self.exe, suite)
        });
        match fait {
            Err(e) => tf("%1 n'a pas pu être changé : %2", &[&self.nom, &e]),
            _ if oui => tf("%1 est ouvert.", &[&self.nom]),
            _ if self.demarre => tf("%1 est fermé. Il se rouvrira au prochain démarrage de Windows, sauf si tu coupes la ligne du dessous.", &[&self.nom]),
            _ => tf("%1 est fermé.", &[&self.nom]),
        }
    }
    /// Comme le Gestionnaire des tâches : sa ligne de démarrage reste en place, elle est seulement mise en pause.
    pub fn demarrer(&self, oui: bool) -> String {
        let fait = effet(&format!("{} avec Windows : {oui}", self.nom), || -> windows::core::Result<()> {
            if self.commande.is_empty() {
                if !oui {
                    return Ok(());
                }
                systeme::reg_ecrire(DEMARRAGE, self.cle, REG_SZ, &systeme::utf16(&format!("\"{}\"", self.exe)))?;
            }
            let mut o = [0u8; 12];
            o[0] = if oui { 2 } else { 3 };
            if !oui {
                o[4..].copy_from_slice(&((maintenant() + 11_644_473_600) * 10_000_000).to_le_bytes());
            }
            systeme::reg_ecrire(AUTORISE, self.cle, REG_BINARY, &o)
        });
        match fait {
            Err(e) => tf("%1 n'a pas pu être changé : %2", &[&self.nom, &e]),
            _ => tf(if oui { "%1 s'ouvrira avec Windows." } else { "%1 ne s'ouvrira plus avec Windows." }, &[&self.nom]),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn b(pourcent: i32, charge: bool, veille: bool) -> Batterie {
        Batterie { nom: "x".into(), genre: "souris".into(), pourcent, charge, minutes: 0, source: "G HUB".into(), reste: 0, veille, environ: false }
    }
    #[test]
    fn plus_aucune_barre() {
        let e = |id: &str, principal| crate::affichage::Ecran { id: id.into(), principal, ..Default::default() };
        let deux = [e("a", true), e("b", false)];
        let mut l = Logos(json!({}));
        assert!(!l.sans_aucune_barre(&deux, true));
        l.lister("BarresCachees", "a", true);
        assert_eq!((l.sans_aucune_barre(&deux, true), l.sans_aucune_barre(&deux, false), l.sans_aucune_barre(&[], true)), (false, true, false));
        l.lister("BarresCachees", "b", true);
        assert!(l.sans_aucune_barre(&deux, true));
    }
    #[test]
    fn couleurs() {
        use Teinte::*;
        assert_eq!([14, 15, 29, 30, 50, 51].map(|p| b(p, false, false).teinte()), [Critique, Basse, Basse, Moyenne, Moyenne, Texte]);
        assert_eq!((b(5, true, false).teinte(), b(5, true, true).teinte()), (Charge, Critique), "en veille, la charge ne compte pas");
        assert_eq!((b(80, true, false).jauge(), b(80, true, false).dessin(), b(80, false, false).jauge()), (Charge, Haute, Haute));
    }
    #[test]
    fn phrases() {
        crate::langue::forcer(None);
        let mut x = comprendre("PRO X2\tsouris\t74\t0\t0\tG HUB\t66\t0\t0\r\n\r\nVieux\tcasque\t12\t0\t200\tOpti Monor\t0\t1\t1\r\n");
        assert_eq!(x.len(), 2);
        assert_eq!((x[0].reste(), x[0].mesure()), ("Encore 66 h environ".into(), "Lu par G HUB à l'instant.".into()));
        assert_eq!(x[1].reste(), "", "éteint, et jamais mesuré");
        let y = comprendre("A\tsouris\t65\t0\t0\tOpti Monor\t58\t0\t0\t3510\r\nB\tmanette\t45\t1\t0\tOpti Monor\t0\t0\t0\t85\r\nC\tcasque\t41\t0\t9\tOpti Monor\t12\t1\t0\t738\r\nD\tautre\t41\t0\t0\tWindows\t0\t0\t0\t0\r\nE\tmanette\t100\t1\t0\tOpti Monor\t0\t0\t0\t0");
        assert_eq!(y.iter().map(|b| b.reste()).collect::<Vec<_>>(), ["Encore 59 h environ", "Pleine dans 1 h 30 environ", "Encore 12 h environ", "Temps restant : mesure en cours", ""]);
        assert_eq!([1, 38, 57, 58, 60, 85, 118, 170, 176, 738, 3510].map(duree), ["5 min", "40 min", "55 min", "1 h", "1 h", "1 h 30", "2 h", "2 h 45", "3 h", "12 h", "59 h"], "comme au survol des logos");
        assert_eq!(x[1].mesure(), "Éteint ou en veille. Lu par Opti Monor il y a 3 h, niveau approximatif.");
        x[0].charge = true;
        assert!(x[0].mesure().starts_with("En charge. "));
        assert_eq!([1, 2, 89, 90, 150, 2879, 2880].map(age), ["à l'instant", "il y a 2 min", "il y a 89 min", "il y a 2 h", "il y a 2 h", "il y a 48 h", "il y a 2 jours"]);
    }
    #[test]
    fn rig() {
        assert_eq!(EssaiRig::comprendre("bla\nlu\t80\t1\t0\n"), EssaiRig { etat: "lu".into(), pourcent: 80, charge: true, environ: false });
        assert_eq!(EssaiRig::comprendre("n'importe\tquoi").etat, "muet");
    }
    #[test]
    fn lignes_de_demarrage() {
        assert_eq!(programme("\"C:\\A B\\x.exe\" --cache").unwrap(), "C:\\A B\\x.exe");
        assert_eq!(programme("C:\\A B\\x.exe -y").unwrap(), "C:\\A B\\x.exe");
        assert_eq!(programme(""), None);
    }
    #[test]
    fn windows_accepte_la_tache() {
        // À blanc : Windows lit la tâche et la juge, sans rien créer.
        systeme::tache_ecrire("Opti Monor Batteries", &tache("C:\\Chemin d'essai & co\\Batteries.exe", &systeme::moi()), true).unwrap();
        assert!(systeme::tache_ecrire("x", "<Task>non", true).is_err());
    }
}
