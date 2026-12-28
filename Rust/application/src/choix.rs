//! Le profil affiché, et ce qui attend « Appliquer les paramètres ». Même logique que `Vue.ps1` et `Profils.ps1` de la 1.11.3 ; rien ici ne touche au PC.
use crate::affichage::{couper, format_mode, format_taille, meme, voisine, Demande, Ecran};
use crate::app::Action;
use crate::donnees::*;
use crate::energie::{self, Alimentation};
use crate::etat::Etat;
use crate::langue::{lire, t, tf};
use crate::moteur::{self, Effet, Genre, Reglages, Voulu};
use crate::onglets::{Bloc, Ton};
use crate::souris::{self, Modele, Souris};
use serde_json::json;

/// Dans l'ordre où ce sera fait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Partie {
    Souris,
    Dpi,
    /// L'extinction de l'écran, la mise en veille ou le mode : voir `energie::CLES`.
    Alimentation,
    Hdr,
    Resolution,
    Frequence,
    /// Un réglage de Windows, par son nom dans le catalogue.
    Reglage,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Valeur {
    Nombre(i64),
    Taille(String),
    Oui(bool),
    /// Pour l'alimentation et les réglages de Windows : écrit comme dans les fichiers.
    Texte(String),
}
impl Valeur {
    pub fn nombre(&self) -> i64 {
        if let Valeur::Nombre(n) = self { *n } else { 0 }
    }
    fn json(&self) -> Value {
        match self {
            Valeur::Nombre(n) => json!(n),
            Valeur::Taille(s) | Valeur::Texte(s) => json!(s),
            Valeur::Oui(o) => json!(o),
        }
    }
    pub fn texte(&self) -> &str {
        if let Valeur::Texte(s) | Valeur::Taille(s) = self { s } else { "" }
    }
    pub fn dire(&self, p: Partie, id: &str) -> String {
        match self {
            Valeur::Texte(s) if p == Partie::Alimentation => energie::dire(id, s),
            Valeur::Texte(s) => moteur::dire_etat(s),
            Valeur::Nombre(n) if p == Partie::Dpi => format!("{n} DPI"),
            Valeur::Nombre(n) => format!("{n} Hz"),
            Valeur::Taille(s) => format_taille(s),
            Valeur::Oui(o) => t(if *o { "HDR activé" } else { "HDR désactivé" }),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Changement {
    pub partie: Partie,
    /// L'écran ; vide pour la souris.
    pub id: String,
    pub titre: String,
    pub depart: Option<Valeur>,
    /// `None` : le profil n'y touchera plus.
    pub valeur: Option<Valeur>,
    /// La fréquence suit la résolution choisie : ce n'est pas la personne qui l'a demandée.
    pub suivie: bool,
}
impl Changement {
    pub fn nom(&self) -> String {
        match self.partie {
            Partie::Souris => t("Souris"),
            Partie::Dpi => t("DPI de la souris"),
            Partie::Hdr => format!("{}, HDR", self.titre),
            Partie::Resolution => tf("%1, résolution", &[&self.titre]),
            Partie::Alimentation => energie::nom(&self.id),
            Partie::Frequence | Partie::Reglage => self.titre.clone(),
        }
    }
    pub fn ligne(&self) -> Ligne {
        let dire = |v: &Option<Valeur>, sinon: &str| v.as_ref().map_or_else(|| t(sinon), |v| v.dire(self.partie, &self.id));
        Ligne { nom: self.nom(), avant: dire(&self.depart, "pas réglé"), apres: dire(&self.valeur, "retiré du profil"), souci: String::new() }
    }
}

/// Ce qui a changé, ou ce qui l'a empêché.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ligne {
    pub nom: String,
    pub avant: String,
    pub apres: String,
    pub souci: String,
}
impl Ligne {
    pub fn souci(nom: String, souci: String) -> Ligne {
        Ligne { nom, souci, ..Default::default() }
    }
    /// « Souris : 1000 Hz → 4000 Hz »
    pub fn phrase(&self) -> String {
        tf("%1 : %2 → %3", &[&self.nom, &self.avant, &self.apres])
    }
}

impl From<&Ligne> for crate::onglets::Ligne {
    fn from(l: &Ligne) -> Self {
        let x = crate::onglets::Ligne::nouvelle(l.nom.clone(), l.souci.clone()).ton(Ton::Alerte);
        if l.apres.is_empty() { x } else { x.droite(crate::onglets::Droite::Change(l.avant.clone(), l.apres.clone())) }
    }
}

/// Une petite fenêtre par-dessus tout le reste : ce qui va changer, ce qui a changé, une question.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Fiche {
    pub titre: String,
    pub texte: String,
    pub lignes: Vec<Ligne>,
    /// N'importe quoi d'autre, sous les lignes. Ce qui dépasse défile.
    pub blocs: Vec<Bloc>,
    /// Plusieurs feuilles, une seule montrée : un petit onglet pour chacune.
    pub feuilles: Vec<Feuille>,
    pub ouverte: usize,
    /// Échap ne la ferme pas : il faut répondre, ou attendre.
    pub fixe: bool,
    /// Texte, plein (le choix conseillé), action. Le dernier est à droite.
    pub boutons: Vec<(String, bool, Action)>,
    /// Montre les profils où garder ce qui vient de changer.
    pub sauver: bool,
    /// Le bouton plein ne répond pas encore : il manque quelque chose.
    pub attend: bool,
}
/// Une feuille d'une petite fenêtre.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feuille {
    pub nom: String,
    pub icone: Option<char>,
    pub blocs: Vec<Bloc>,
    /// Ce qui est dit quand il n'y a rien.
    pub vide: String,
}
impl Feuille {
    pub fn lignes(nom: String, icone: Option<char>, lignes: Vec<crate::onglets::Ligne>, vide: String) -> Feuille {
        Feuille { nom, icone, blocs: if lignes.is_empty() { vec![] } else { vec![Bloc::Lignes(lignes)] }, vide }
    }
    /// Combien de lignes, et s'il y en a une à regarder.
    pub fn compte(&self) -> (usize, bool) {
        let v = || self.blocs.iter().filter_map(|b| if let Bloc::Lignes(v) = b { Some(v) } else { None }).flatten();
        (v().filter(|l| !l.hors_compte).count(), v().any(|l| l.ton == Ton::Alerte && !l.detail.is_empty()))
    }
}
/// Le bandeau du bas.
#[derive(Clone, Debug, PartialEq)]
pub struct Pied {
    pub texte: String,
    pub detail: String,
    pub boutons: Vec<(String, bool, Action)>,
    pub libre: bool,
}
/// Un nouveau mode d'écran, le temps de dire s'il se voit bien.
#[derive(Clone, Debug, PartialEq)]
pub struct Essai {
    pub id: String,
    pub titre: String,
    pub avant: String,
    pub apres: String,
    pub ancienne: Demande,
    pub nouvelle: Demande,
    pub lignes: Vec<Ligne>,
    pub secondes: u32,
}
pub const DUREE_ESSAI: u32 = 15;

/// Ce qu'un profil retient. `None` : rien, il n'y touche pas.
pub fn valeur_profil(p: &Value, partie: Partie, id: &str) -> Option<Valeur> {
    let nombre = |v: &Value| v.as_i64().or_else(|| mot(v).parse().ok()).filter(|n| *n != 0).map(Valeur::Nombre);
    match partie {
        Partie::Souris => nombre(&p["Souris"]["Frequence"]),
        Partie::Dpi => nombre(&p["Souris"]["Dpi"]),
        Partie::Alimentation => Some(mot(&p["Alimentation"][id])).filter(|s| !s.is_empty()).map(Valeur::Texte),
        Partie::Reglage => Some(mot(&p["Reglages"]["Etats"][id])).filter(|s| !s.is_empty() && vrai(&p["Reglages"]["Inclus"])).map(Valeur::Texte),
        _ => {
            let e = liste(&p["Ecrans"]["Liste"]).into_iter().find(|e| mot(&e["Id"]) == id)?;
            match partie {
                Partie::Hdr => e["Hdr"].as_bool().map(Valeur::Oui),
                Partie::Resolution => vrai(&e["Resolution"]).then(|| Valeur::Taille(mot(&e["Resolution"]))),
                _ => nombre(&e["Frequence"]),
            }
        }
    }
}
/// Une case d'un fichier, créée si elle manque, même quand le fichier est abîmé à cet endroit.
fn case<'a>(v: &'a mut Value, k: &str) -> &'a mut Value {
    if !v.is_object() {
        *v = json!({});
    }
    &mut v[k]
}
fn poser_ou_retirer(v: &mut Value, k: &str, x: Option<Value>) {
    match x {
        Some(x) => *case(v, k) = x,
        None => drop(v.as_object_mut().map(|o| o.remove(k))),
    }
}
/// Écrit un choix dans un profil. Une fréquence retirée vaut 0, le reste rien : comme la 1.11.3.
pub fn poser_valeur(p: &mut Value, c: &Changement) {
    let v = c.valeur.as_ref().map(Valeur::json);
    match c.partie {
        Partie::Souris => *case(case(p, "Souris"), "Frequence") = v.unwrap_or(json!(0)),
        Partie::Dpi => *case(case(p, "Souris"), "Dpi") = v.unwrap_or(Value::Null),
        Partie::Alimentation => poser_ou_retirer(case(p, "Alimentation"), &c.id, v),
        Partie::Reglage => {
            let r = case(p, "Reglages");
            // Le profil n'en suivait aucun : les anciens ne doivent pas revenir avec lui.
            if v.is_some() && !vrai(&r["Inclus"]) {
                *case(r, "Inclus") = json!(true);
                *case(r, "Etats") = json!({});
            }
            poser_ou_retirer(case(r, "Etats"), &c.id, v);
        }
        _ => {
            let mut l: Vec<Value> = liste(&p["Ecrans"]["Liste"]).into_iter().cloned().collect();
            let n = l.iter().position(|e| mot(&e["Id"]) == c.id).unwrap_or_else(|| {
                l.push(json!({ "Id": c.id, "Titre": c.titre, "Resolution": null, "Frequence": 0, "Hdr": null }));
                l.len() - 1
            });
            match c.partie {
                Partie::Hdr => l[n]["Hdr"] = v.unwrap_or(Value::Null),
                Partie::Resolution => l[n]["Resolution"] = v.unwrap_or(Value::Null),
                _ => l[n]["Frequence"] = v.unwrap_or(json!(0)),
            }
            *case(case(p, "Ecrans"), "Liste") = json!(l);
        }
    }
}
/// Dans l'ordre où ce sera fait.
pub fn ranger(v: &mut [Changement]) {
    v.sort_by_key(|c| c.partie);
}
/// Garde des changements dans un profil. Rend faux si le profil n'existe plus.
pub fn garder(p: &mut Profils, id: &str, c: &[Changement], date: &str) -> bool {
    let Some(profil) = p.trouver(id) else { return false };
    c.iter().for_each(|c| poser_valeur(profil, c));
    profil["Date"] = json!(date);
    true
}
/// En jeu : retient une seule fois la valeur d'avant, pour la remettre au retour en Bureautique.
pub fn noter_avant(p: &mut Profils, c: &[Changement], souris: Option<&Modele>, ecrans: &[Ecran], alimentation: Option<&Alimentation>, reglages: Option<&Reglages>) {
    let a = case(&mut p.0, "Avant");
    let mut noter = |ou: &[&str], v: Value| {
        let x = ou.iter().fold(&mut *a, |x, k| case(x, k));
        if x.is_null() || (!x.is_boolean() && !vrai(x)) {
            *x = v;
        }
    };
    for c in c {
        match c.partie {
            Partie::Souris | Partie::Dpi => {
                let Some(s) = souris else { continue };
                if c.partie == Partie::Souris { noter(&["Souris"], json!(s.frequence)) } else if s.dpi > 0 { noter(&["Dpi"], json!(s.dpi)) }
            }
            Partie::Alimentation => {
                let Some(a) = alimentation.filter(|a| !a.valeur(&c.id).is_empty()) else { continue };
                // Un portable a un mode pour le secteur et un pour la batterie : il faut savoir lequel remettre.
                if c.id == "Mode" {
                    noter(&["Alimentation", "Secteur"], json!(a.secteur));
                }
                noter(&["Alimentation", &c.id], json!(a.valeur(&c.id)));
            }
            Partie::Reglage => {
                if let Some(l) = reglages.map(|r| r.lu(&c.id)).filter(|l| l.net()) {
                    noter(&["Reglages", &c.id], json!(l.cle()));
                }
            }
            _ => {
                // Un écran que le jeu a déjà changé lui-même n'est pas touché, donc pas noté.
                let Some(e) = ecrans.iter().find(|e| e.id == c.id && !e.temporaire) else { continue };
                match c.partie {
                    Partie::Hdr if !e.hdr_possible || c.valeur == Some(Valeur::Oui(e.hdr)) => continue,
                    Partie::Hdr => noter(&["Hdr", &c.id], json!(e.hdr)),
                    Partie::Resolution => noter(&["Resolutions", &c.id], json!(e.ici())),
                    _ => {}
                }
                // Changer le HDR ou la résolution peut faire baisser la fréquence : elle est notée aussi.
                noter(&["Ecrans", &c.id], json!(e.frequence));
            }
        }
    }
}

// ------------------------------------------------------------ Faire ------

#[derive(Clone, Debug, PartialEq)]
pub enum Tache {
    Souris { hz: Option<i64>, dpi: Option<i64> },
    /// Ecran, Veille ou Mode, et sa valeur.
    Alimentation(Vec<(String, String)>),
    Hdr { id: String, oui: bool },
    Ecran { id: String, taille: Option<String>, hz: Option<u32> },
    Reglages(Vec<moteur::Demande>),
    /// Ne laisser en marche que les services de ce lanceur de jeux.
    Lanceur(String),
}
/// La souris, l'alimentation, puis le HDR (l'activer peut changer les fréquences acceptées), puis la résolution et la fréquence de chaque écran, en une seule fois, et les réglages de Windows à la fin.
pub fn taches(c: &[Changement]) -> Vec<Tache> {
    let nombre = |p: Partie| c.iter().find(|c| c.partie == p).and_then(|c| c.valeur.as_ref()).map(Valeur::nombre);
    let mut v = vec![];
    let (hz, dpi) = (nombre(Partie::Souris), nombre(Partie::Dpi));
    if hz.is_some() || dpi.is_some() {
        v.push(Tache::Souris { hz, dpi });
    }
    let textes = |p: Partie| c.iter().filter(move |c| c.partie == p).filter_map(|c| Some((c.id.clone(), c.valeur.as_ref()?.texte().to_string())));
    let a: Vec<(String, String)> = textes(Partie::Alimentation).collect();
    if !a.is_empty() {
        v.push(Tache::Alimentation(a));
    }
    for c in c {
        if let (Partie::Hdr, Some(Valeur::Oui(oui))) = (c.partie, &c.valeur) {
            v.push(Tache::Hdr { id: c.id.clone(), oui: *oui });
        }
    }
    for c in c.iter().filter(|c| matches!(c.partie, Partie::Resolution | Partie::Frequence)) {
        if v.iter().any(|t| matches!(t, Tache::Ecran { id, .. } if *id == c.id)) {
            continue;
        }
        v.push(Tache::Ecran { id: c.id.clone(), taille: None, hz: None });
    }
    for t in &mut v {
        let Tache::Ecran { id, taille, hz } = t else { continue };
        for c in c.iter().filter(|c| c.id == *id) {
            match (&c.valeur, c.partie) {
                (Some(Valeur::Taille(s)), _) => *taille = Some(s.clone()),
                (Some(Valeur::Nombre(n)), Partie::Frequence) => *hz = Some(*n as u32),
                _ => {}
            }
        }
    }
    let r: Vec<moteur::Demande> = textes(Partie::Reglage).filter_map(|(id, v)| Some((id, Voulu::de(&v)?))).collect();
    if !r.is_empty() {
        v.push(Tache::Reglages(r));
    }
    v
}

/// Ce qu'il faut demander à Windows pour un écran.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    Rien,
    Hdr(bool, Ligne),
    /// Le mode est déjà connu pour marcher : pas d'essai.
    Direct(Demande, Vec<Ligne>),
    Essayer(Essai),
}
/// Rend aussi ce qui n'a pas pu être suivi.
pub fn prevoir(tache: &Tache, e: &Ecran, habituelle: Option<u32>) -> (Vec<Ligne>, Plan) {
    let (voulue, hz) = match tache {
        Tache::Souris { .. } | Tache::Alimentation(_) | Tache::Reglages(_) | Tache::Lanceur(_) => return (vec![], Plan::Rien),
        Tache::Hdr { oui, .. } => {
            let dire = |o: bool| Valeur::Oui(o).dire(Partie::Hdr, "");
            let l = Ligne { nom: format!("{}, HDR", e.titre), avant: dire(e.hdr), apres: dire(*oui), souci: String::new() };
            return (vec![], if !e.hdr_possible || e.hdr == *oui { Plan::Rien } else { Plan::Hdr(*oui, l) });
        }
        Tache::Ecran { taille, hz, .. } => (taille.clone(), *hz),
    };
    let ici = e.ici();
    let nom_taille = tf("%1, résolution", &[&e.titre]);
    let mut taille = voulue.filter(|t| *t != ici);
    let mut proposees = e.frequences_a(taille.as_ref().unwrap_or(&ici)).unwrap_or_default().to_vec();
    let mut soucis = vec![];
    if let Some(x) = taille.clone().filter(|_| proposees.is_empty()) {
        soucis.push(Ligne::souci(nom_taille.clone(), tf("%1 n'est plus proposé par cet écran.", &[&format_taille(&x)])));
        (taille, proposees) = (None, e.frequences.clone());
    }
    if taille.is_none() && hz.is_none_or(|h| meme(e.frequence, h)) {
        return (soucis, Plan::Rien);
    }
    let voulue = hz.unwrap_or(e.frequence);
    let Some(f) = voisine(&proposees, voulue).filter(|f| taille.is_some() || meme(*f, voulue)) else {
        soucis.push(Ligne::souci(e.titre.clone(), tf("%1 Hz n'est pas proposé à cette résolution.", &[&voulue])));
        return (soucis, Plan::Rien);
    };
    let en_hz = Ligne { nom: e.titre.clone(), avant: format!("{} Hz", e.frequence), apres: format!("{f} Hz"), souci: String::new() };
    let mut lignes = vec![];
    if let Some(x) = &taille {
        lignes.push(Ligne { nom: nom_taille, avant: format_taille(&ici), apres: format_taille(x), souci: String::new() });
    }
    if taille.is_none() || !meme(f, e.frequence) {
        lignes.push(en_hz);
    }
    let nouvelle = Demande { sortie: e.sortie.clone(), taille: taille.as_deref().and_then(couper), hz: f, garder: true };
    if habituelle == Some(f) && taille.as_ref().is_none_or(|x| *x == e.native) {
        return (soucis, Plan::Direct(nouvelle, lignes));
    }
    let ancienne = Demande { sortie: e.sortie.clone(), taille: taille.as_ref().map(|_| (e.largeur, e.hauteur)), hz: e.frequence, garder: false };
    let avant = format_mode(if taille.is_some() { &ici } else { "" }, e.frequence);
    let apres = format_mode(taille.as_deref().unwrap_or(""), f);
    (soucis, Plan::Essayer(Essai { id: e.id.clone(), titre: e.titre.clone(), avant, apres, ancienne, nouvelle, lignes, secondes: DUREE_ESSAI }))
}

/// Ce qu'a donné la souris.
pub struct SourisFaite {
    pub lignes: Vec<Ligne>,
    pub lue: Souris,
    /// À remettre une autre fois : elle dormait, ou G HUB était fermé.
    pub refaire: Vec<Partie>,
}
/// Règle la vraie souris ; à lancer à part.
pub fn regler_souris(hz: Option<i64>, dpi: Option<i64>) -> SourisFaite {
    let lue = souris::lire();
    let (nom, nom_dpi) = (t("Souris"), t("DPI de la souris"));
    let demandees: Vec<Partie> = [(Partie::Souris, hz), (Partie::Dpi, dpi)].into_iter().filter(|x| x.1.is_some()).map(|x| x.0).collect();
    let Souris::Prete(s) = &lue else {
        // Sans G HUB, elle ne pourra jamais l'être.
        let refaire = if matches!(lue, Souris::SansGHub | Souris::Aucune) { vec![] } else { demandees };
        return SourisFaite { lignes: vec![Ligne::souci(nom, texte_sans_souris(&lue))], lue, refaire };
    };
    let s = s.clone();
    if s.integree {
        return SourisFaite { lignes: vec![Ligne::souci(nom, t("Mode mémoire intégrée : désactive-le dans G HUB."))], lue, refaire: demandees };
    }
    let mut f = SourisFaite { lignes: vec![], lue, refaire: vec![] };
    let mut change = false;
    if let Some(hz) = hz.filter(|h| *h != s.frequence) {
        if !s.frequences.contains(&hz) {
            f.lignes.push(Ligne::souci(nom, tf("%1 Hz n'existe pas sur %2.", &[&hz, &s.nom])));
        } else {
            change = true;
            f.lignes.push(match souris::regler_frequence(&s, hz) {
                Ok(souci) => Ligne { nom, avant: format!("{} Hz", s.frequence), apres: format!("{hz} Hz"), souci },
                Err(e) => {
                    f.refaire.push(Partie::Souris);
                    Ligne::souci(nom, e)
                }
            });
        }
    }
    if let Some(d) = dpi.filter(|_| s.dpi > 0).map(|d| s.dpi_proche(d)).filter(|d| *d != s.dpi) {
        change = true;
        f.lignes.push(match souris::regler_dpi(&s, d) {
            Ok(()) => Ligne { nom: nom_dpi, avant: format!("{} DPI", s.dpi), apres: format!("{d} DPI"), souci: String::new() },
            Err(e) => {
                f.refaire.push(Partie::Dpi);
                Ligne::souci(nom_dpi, e)
            }
        });
    }
    if change {
        f.lue = souris::lire();
    }
    f
}
pub fn texte_sans_souris(s: &Souris) -> String {
    match s {
        Souris::Ferme => t("G HUB est fermé. C'est lui qui parle à la souris : démarre-le pour la régler ici."),
        Souris::SansGHub => t("Logitech G HUB n'est pas installé. Ce réglage ne marche qu'avec une souris Logitech et G HUB."),
        Souris::Aucune => t("Aucune souris Logitech n'est branchée. Ce réglage ne marche qu'avec elles."),
        Souris::Absente => t("Aucune souris Logitech détectée. Bouge-la pour la réveiller : elle apparaîtra ici toute seule."),
        Souris::Muette(e) => tf("Souris illisible : %1", &[e]),
        Souris::Inconnue => t("Souris : lecture..."),
        Souris::Prete(_) => String::new(),
    }
}

/// Ce que « Appliquer les paramètres » a donné.
pub struct Bilan<'a> {
    pub demandes: usize,
    pub faits: usize,
    /// Combien sont gardés dans le profil : un réglage qui demande un redémarrage ne l'est pas.
    pub gardes: usize,
    pub lignes: &'a [Ligne],
    pub effets: &'a [Effet],
    pub profil: &'a str,
    /// Les réglages qui attendent un redémarrage.
    pub redemarrer: &'a str,
}
impl Bilan<'_> {
    /// Ce qui est dit à la fin, et la petite fenêtre s'il y a plus d'une chose à dire.
    pub fn dire(&self) -> (String, Option<Fiche>) {
        let (lignes, faits) = (self.lignes, self.faits);
        let garde = if self.gardes > 0 { tf(" Gardé dans « %1 ».", &[&self.profil]) } else { String::new() };
        let en_partie = self.effets.iter().any(Effet::change);
        let texte = match (lignes, faits) {
            ([l], 1..) => format!("{}.{garde}", l.phrase()),
            ([l], 0) => tf("%1 : %2", &[&l.nom, &l.souci]),
            (_, 2..) => tf("%1 changements appliqués.%2", &[&faits, &garde]),
            (_, 1) => tf("1 changement appliqué.%1", &[&garde]),
            _ => t(if en_partie { "Appliqué en partie." } else { "Rien n'a été changé." }),
        };
        // Un service ou une tâche a changé : la fenêtre montre ce que Windows répond maintenant.
        let details = self.effets.iter().any(|e| e.genre != Genre::Registre || !e.souci.is_empty());
        if lignes.len() < 2 && !details && !(faits > 0 && lignes.first().is_some_and(|l| !l.souci.is_empty())) {
            return (texte, None);
        }
        let titre = t(if faits == self.demandes { "Paramètres appliqués" } else if faits > 0 || en_partie { "Une partie des paramètres est appliquée" } else { "Rien n'a été changé" });
        let mut sous = if faits > 1 { tf("%1 changements.%2", &[&faits, &garde]) } else if faits == 1 { tf("1 changement.%1", &[&garde]) } else { String::new() };
        if !self.redemarrer.is_empty() {
            sous += &tf(" Redémarre le PC pour finir : %1.", &[&self.redemarrer]);
        }
        let feuilles = moteur::feuilles(lignes, self.effets);
        let lignes = if feuilles.is_empty() { lignes.to_vec() } else { vec![] };
        (texte, Some(Fiche { titre, texte: sous.trim().into(), lignes, feuilles, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], sauver: self.gardes > 0, ..Default::default() }))
    }
}

#[derive(Default)]
struct Avant {
    lignes: Vec<Ligne>,
    feuilles: Vec<Feuille>,
    /// « 2 services et 3 valeurs du registre »
    compte: String,
    admin: bool,
}

// ---------------------------------------------------- Ce qui est affiché ------

impl Etat {
    pub fn profil_actif(&self) -> &Value {
        self.profils.choisi(self.mode())
    }
    pub fn profil_vu(&self) -> &Value {
        self.vu.as_ref().and_then(|id| liste(&self.profils.0["Liste"]).into_iter().find(|p| mot(&p["Id"]) == *id)).unwrap_or_else(|| self.profil_actif())
    }
    pub fn vue_active(&self) -> bool {
        self.profil_vu()["Id"] == self.profil_actif()["Id"]
    }
    pub fn mode_vu(&self) -> Mode {
        if self.profil_vu()["Mode"] == "Jeu" { Mode::Jeu } else { Mode::Bureau }
    }
    pub fn nom_vu(&self) -> String {
        lire(&mot(&self.profil_vu()["Nom"]))
    }
    pub fn nom_actif(&self) -> String {
        lire(&mot(&self.profil_actif()["Nom"]))
    }
    /// Rien n'est en train de changer : les boutons répondent.
    pub fn libre(&self) -> bool {
        !self.occupe && self.essai.is_none()
    }
    pub fn ecran(&self, id: &str) -> Option<&Ecran> {
        self.ecrans.iter().find(|e| e.id == id)
    }
    /// Ce que le PC a en ce moment.
    pub fn actuelle(&self, p: Partie, id: &str) -> Option<Valeur> {
        match p {
            Partie::Souris => self.souris.modele().map(|s| Valeur::Nombre(s.frequence)),
            Partie::Dpi => self.souris.modele().map(|s| Valeur::Nombre(s.dpi)),
            Partie::Alimentation => self.lu::<Alimentation>().map(|a| a.valeur(id)).filter(|v| !v.is_empty()).map(|v| Valeur::Texte(v.into())),
            Partie::Reglage => self.lu::<Reglages>().map(|r| Valeur::Texte(r.lu(id).cle().into())),
            Partie::Hdr => self.ecran(id).map(|e| Valeur::Oui(e.hdr)),
            Partie::Resolution => self.ecran(id).map(|e| Valeur::Taille(e.ici())),
            Partie::Frequence => self.ecran(id).map(|e| Valeur::Nombre(e.frequence as i64)),
        }
    }
    /// L'état du PC pour le profil actif, ce que retient le profil pour un autre.
    fn depart(&self, p: Partie, id: &str) -> Option<Valeur> {
        if self.vue_active() { self.actuelle(p, id) } else { valeur_profil(self.profil_vu(), p, id) }
    }
    fn attend(&self, p: Partie, id: &str) -> Option<&Changement> {
        self.attente.iter().find(|c| c.partie == p && c.id == id)
    }
    /// Ce qu'un onglet montre : le choix en attente, sinon la valeur de départ.
    pub fn valeur(&self, p: Partie, id: &str) -> Option<Valeur> {
        self.attend(p, id).map_or_else(|| self.depart(p, id), |c| c.valeur.clone())
    }
    /// Le nom de l'écran, ou du réglage de Windows.
    pub fn titre_de(&self, p: Partie, id: &str) -> Option<String> {
        if p == Partie::Reglage { self.lu::<Reglages>()?.catalogue.trouver(id).map(|r| r.nom_affiche()) } else { self.ecran(id).map(|e| e.titre.clone()) }
    }
    /// Retient un changement. Revenir à la valeur de départ l'annule.
    pub fn mettre(&mut self, p: Partie, id: &str, valeur: Option<Valeur>) {
        let depart = self.depart(p, id);
        let titre = self.titre_de(p, id).unwrap_or_default();
        self.attente.retain(|c| c.partie != p || c.id != id);
        if depart != valeur {
            self.attente.push(Changement { partie: p, id: id.into(), titre, depart, valeur, suivie: false });
        }
        self.resultat.clear();
        self.tenir();
    }
    /// Un deuxième clic sur le choix qui attend l'annule.
    pub fn basculer(&mut self, p: Partie, id: &str, valeur: Valeur) {
        let encore = self.attend(p, id).is_some_and(|c| c.valeur.as_ref() == Some(&valeur));
        let v = if encore { self.depart(p, id) } else { Some(valeur) };
        self.mettre(p, id, v);
    }
    /// La fréquence choisie n'existe pas toujours dans la résolution choisie : la plus proche la remplace, et ça se voit avant d'appliquer.
    pub fn suivre(&mut self, id: &str) {
        let voulue = self.attend(Partie::Frequence, id).filter(|c| !c.suivie).map_or_else(|| self.depart(Partie::Frequence, id), |c| c.valeur.clone());
        let Some(voulue) = voulue.map(|v| v.nombre() as u32).filter(|v| *v > 0) else { return };
        let Some(e) = self.ecran(id) else { return };
        let taille = match self.valeur(Partie::Resolution, id) {
            Some(Valeur::Taille(s)) => s,
            _ => return,
        };
        let Some(f) = e.frequences_a(&taille).and_then(|f| voisine(f, voulue)) else { return };
        let f = if meme(f, voulue) { voulue } else { f };
        self.mettre(Partie::Frequence, id, Some(Valeur::Nombre(f as i64)));
        if f != voulue {
            if let Some(c) = self.attente.iter_mut().find(|c| c.partie == Partie::Frequence && c.id == id) {
                c.suivie = true;
            }
        }
    }
    /// Tant qu'un changement attend, le profil affiché ne bouge plus, même si un jeu change de mode entre-temps.
    pub fn tenir(&mut self) {
        if !self.attente.is_empty() {
            if self.vu.is_none() {
                self.vu = Some(mot(&self.profil_actif()["Id"]));
            }
        } else if self.vue_active() {
            self.vu = None;
        }
    }
    pub fn oublier(&mut self) {
        self.attente.clear();
        self.tenir();
    }
    /// Tout ce qui attend, dans l'ordre où ce sera fait.
    pub fn changements(&self) -> Vec<Changement> {
        let mut v = self.attente.clone();
        ranger(&mut v);
        v
    }
    /// Ce changement est-il vraiment en place sur le PC ?
    pub fn en_place(&self, c: &Changement) -> bool {
        match (&c.valeur, self.actuelle(c.partie, &c.id)) {
            (Some(Valeur::Nombre(a)), Some(Valeur::Nombre(b))) if c.partie == Partie::Frequence => meme(*a as u32, b as u32),
            (a, b) => a.is_some() && *a == b,
        }
    }
    pub fn habituelle(&self, id: &str) -> Option<u32> {
        self.habituelles.get(id).copied()
    }
    /// Les écrans qui ne sont pas à leur fréquence habituelle. Dans une autre résolution, elle n'existe pas forcément : rien à remettre alors.
    pub fn a_remettre(&self) -> Vec<(String, String, Demande)> {
        let un = |e: &Ecran| {
            let h = self.habituelle(&e.id)?;
            (e.frequence != h && e.frequences.iter().any(|f| meme(*f, h))).then(|| (e.id.clone(), e.titre.clone(), Demande { sortie: e.sortie.clone(), taille: None, hz: h, garder: true }))
        };
        self.ecrans.iter().filter_map(un).collect()
    }

    /// Le bandeau du bas : l'essai d'un écran, ce qui attend, ce qui vient de changer, ou le profil regardé.
    pub fn pied(&self) -> Option<Pied> {
        if let Some(x) = &self.essai {
            return Some(Pied {
                texte: tf("Garder %1 sur %2 ?", &[&x.apres, &x.titre]),
                detail: tf("Retour à %1 dans %2 s", &[&x.avant, &x.secondes]),
                boutons: vec![(tf("Revenir à %1", &[&x.avant]), false, Action::RevenirEssai), (tf("Garder %1", &[&x.apres]), true, Action::GarderEssai)],
                libre: !self.occupe,
            });
        }
        let pied = |texte: String, boutons| Some(Pied { texte, detail: String::new(), boutons, libre: !self.occupe });
        if self.occupe {
            return (!self.phrase_occupe.is_empty()).then(|| Pied { texte: self.phrase_occupe.clone(), detail: String::new(), boutons: vec![], libre: false });
        }
        if !self.page.a_profil() {
            return self.onglet(self.page).and_then(|o| o.pied(self));
        }
        let v = self.changements();
        if let Some(c) = v.first() {
            let quoi = if v.len() > 1 { tf("%1 changements", &[&v.len()]) } else { c.ligne().phrase() };
            let texte = match (self.vue_active(), v.len()) {
                (true, 1) => format!("{quoi}."),
                (true, _) => format!("{quoi}{}.", t(" pas encore appliqués")),
                _ => tf("%1, dans « %2 » seulement : ton PC ne change pas.", &[&quoi, &self.nom_vu()]),
            };
            return pied(texte, vec![(t("Annuler"), false, Action::AnnulerAttente), (t("Appliquer les paramètres"), true, Action::Appliquer(None))]);
        }
        if !self.resultat.is_empty() {
            return pied(self.resultat.clone(), vec![(t("Sauvegarder dans un profil…"), false, Action::Sauver), (t("Fermer"), false, Action::OublierResultat)]);
        }
        if let Some(p) = self.onglet(self.page).and_then(|o| o.pied(self)) {
            return Some(p);
        }
        if !self.vue_active() {
            let texte = tf("Tu regardes « %1 », en mode %2. Ton PC ne change pas.", &[&self.nom_vu(), &self.mode_vu().nom()]);
            return pied(texte, vec![(tf("Revenir à « %1 »", &[&self.nom_actif()]), false, Action::RetourVue), (t("Utiliser ce profil"), true, Action::UtiliserVu)]);
        }
        None
    }
    /// Les réglages de Windows parmi ces changements.
    pub fn demandes_de(&self, c: &[Changement]) -> Vec<moteur::Demande> {
        taches(c).into_iter().find_map(|t| if let Tache::Reglages(v) = t { Some(v) } else { None }).unwrap_or_default()
    }
    /// Les changements qui attendent, avec l'avertissement de chacun, et le détail dans Windows.
    fn avant(&self, v: &[Changement]) -> Avant {
        let r = self.lu::<Reglages>();
        let fiche = |id: &str| r.and_then(|r| r.catalogue.trouver(id));
        let lignes: Vec<Ligne> = v.iter().map(|c| {
            let souci = c.valeur.as_ref().filter(|_| c.partie == Partie::Reglage).and_then(|x| Some(fiche(&c.id)?.alerte(x.texte()))).unwrap_or_default();
            Ligne { souci, ..c.ligne() }
        }).collect();
        let demandes = if self.vue_active() { self.demandes_de(v) } else { vec![] };
        let effets = match (&self.dossier, r) {
            (Some(d), Some(r)) if !demandes.is_empty() => moteur::effets(d, &r.catalogue, &demandes),
            _ => vec![],
        };
        let feuilles = moteur::feuilles(&lignes, &effets);
        let admin = demandes.iter().any(|d| fiche(&d.0).is_some_and(|r| r.admin));
        Avant { lignes: if feuilles.is_empty() { lignes } else { vec![] }, feuilles, compte: moteur::compter(&effets), admin }
    }
    /// Rien n'est encore fait : on voit ce que chaque réglage change, puis on accepte ou on annule. Annuler garde les choix en attente.
    pub fn fiche_avant(&self, ensuite: Option<Action>) -> Fiche {
        let v = self.changements();
        let c = self.avant(&v);
        let mut texte = t("Rien n'est encore fait.");
        if !c.compte.is_empty() {
            texte += &tf(" Dans Windows, ça change %1.", &[&c.compte]);
        }
        if c.admin {
            texte += &t(" Windows te demandera ensuite ton autorisation.");
        }
        Fiche {
            titre: if v.len() > 1 { tf("Appliquer ces %1 changements ?", &[&v.len()]) } else { t("Appliquer ce changement ?") },
            texte,
            lignes: c.lignes,
            feuilles: c.feuilles,
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Appliquer"), true, Action::AppliquerVu(ensuite.map(Box::new)))],
            ..Default::default()
        }
    }
    /// Avant de changer de profil, de mode, ou de fermer : que faire de ce qui attend ?
    pub fn question(&self, quoi: &str, ensuite: Action) -> Option<Fiche> {
        let v = self.changements();
        let plusieurs = v.len() > 1;
        let c = if v.is_empty() { Avant::default() } else { self.avant(&v) };
        (!v.is_empty()).then(|| Fiche {
            titre: if plusieurs { tf("%1 changements ne sont pas encore appliqués", &[&v.len()]) } else { t("Un changement n'est pas encore appliqué") },
            texte: tf("Dans le profil « %1 ». Que veux-tu en faire avant %2 ?", &[&self.nom_vu(), &t(quoi)]),
            lignes: c.lignes,
            feuilles: c.feuilles,
            boutons: vec![
                (if plusieurs { t("Les abandonner") } else { crate::langue::tp("Autre=", "L'abandonner") }, false, Action::Abandonner(Box::new(ensuite.clone()))),
                (t("Annuler"), false, Action::FermerVolet),
                (t("Appliquer les paramètres"), true, Action::AppliquerVu(Some(Box::new(ensuite)))),
            ],
            ..Default::default()
        })
    }
}

#[cfg(test)]
mod essais {
    use crate::etat::Page;
    use super::*;
    use crate::affichage::Definition;
    fn ecran() -> Ecran {
        let d = |c: &str, f: &[u32]| Definition { cle: c.into(), frequences: f.to_vec() };
        Ecran { id: "a".into(), sortie: "S1".into(), titre: "First screen".into(), largeur: 2560, hauteur: 1440, frequence: 240, frequences: vec![60, 120, 240, 500], resolutions: vec![d("2560x1440", &[60, 120, 240, 500]), d("1920x1080", &[60, 144])], native: "2560x1440".into(), principal: true, hdr_possible: true, hdr: true, ..Default::default() }
    }
    fn etat() -> Etat {
        crate::langue::forcer(None);
        let p = json!({ "Liste": [
            { "Id": "b1", "Nom": "Bureautique", "Mode": "Bureau", "Souris": { "Frequence": 1000, "Dpi": 1200 }, "Ecrans": { "Liste": [] } },
            { "Id": "b2", "Nom": "Test", "Mode": "Bureau", "Ecrans": { "Liste": { "Id": "a", "Titre": "First screen", "Resolution": null, "Frequence": 120, "Hdr": null } } },
            { "Id": "j1", "Nom": "Jeu", "Mode": "Jeu", "Souris": { "Frequence": 8000, "Dpi": null }, "Ecrans": { "Liste": [] } }
        ], "Choix": { "Bureau": "b1", "Jeu": "j1" }, "Avant": {} });
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("opti-rust-sans"));
        e.profils = Profils(p);
        e.souris = Souris::Prete(Modele { nom: "Souris".into(), frequence: 1000, frequences: vec![1000, 4000], dpi: 1200, ..Default::default() });
        e.recevoir_ecrans(vec![ecran()]);
        e.page = Page::Souris;
        e
    }
    fn textes(e: &Etat) -> String {
        e.pied().map(|p| p.texte).unwrap_or_default()
    }
    #[test]
    fn choisir_puis_annuler() {
        let mut e = etat();
        assert!(e.pied().is_none());
        e.basculer(Partie::Souris, "", Valeur::Nombre(4000));
        assert_eq!(textes(&e), "Souris : 1000 Hz → 4000 Hz.");
        assert_eq!((e.valeur(Partie::Souris, ""), e.vu.as_deref()), (Some(Valeur::Nombre(4000)), Some("b1")), "le profil affiché ne bouge plus");
        e.basculer(Partie::Dpi, "", Valeur::Nombre(1600));
        assert_eq!(textes(&e), "2 changements pas encore appliqués.");
        e.basculer(Partie::Souris, "", Valeur::Nombre(4000));
        assert_eq!(textes(&e), "DPI de la souris : 1200 DPI → 1600 DPI.", "un deuxième clic annule");
        e.basculer(Partie::Dpi, "", Valeur::Nombre(1200));
        assert!(e.attente.is_empty() && e.vu.is_none(), "revenir au départ annule");
    }
    #[test]
    fn un_autre_profil() {
        let mut e = etat();
        e.vu = Some("j1".into());
        assert_eq!(textes(&e), "Tu regardes « Jeu », en mode Jeu. Ton PC ne change pas.");
        assert_eq!((e.valeur(Partie::Souris, ""), e.valeur(Partie::Dpi, ""), e.valeur(Partie::Frequence, "a")), (Some(Valeur::Nombre(8000)), None, None));
        e.mettre(Partie::Dpi, "", Some(Valeur::Nombre(1600)));
        assert_eq!(textes(&e), "DPI de la souris : pas réglé → 1600 DPI, dans « Jeu » seulement : ton PC ne change pas.");
        e.mettre(Partie::Souris, "", None);
        assert_eq!(e.changements()[0].ligne().phrase(), "Souris : 8000 Hz → retiré du profil");
        assert_eq!(e.question("de fermer", Action::Fermer).unwrap().titre, "2 changements ne sont pas encore appliqués");
    }
    #[test]
    fn la_frequence_suit_la_resolution() {
        let mut e = etat();
        e.mettre(Partie::Resolution, "a", Some(Valeur::Taille("1920x1080".into())));
        e.suivre("a");
        assert_eq!(e.valeur(Partie::Frequence, "a"), Some(Valeur::Nombre(144)));
        assert_eq!(e.changements().iter().map(|c| c.ligne().phrase()).collect::<Vec<_>>(), ["First screen, résolution : 2560 × 1440 → 1920 × 1080", "First screen : 240 Hz → 144 Hz"]);
        e.mettre(Partie::Resolution, "a", Some(Valeur::Taille("2560x1440".into())));
        e.suivre("a");
        assert!(e.attente.is_empty(), "la fréquence d'avant revient avec sa résolution : {:?}", e.attente);
        // Une fréquence choisie par la personne est gardée tant qu'elle existe.
        e.basculer(Partie::Frequence, "a", Valeur::Nombre(60));
        e.suivre("a");
        e.mettre(Partie::Resolution, "a", Some(Valeur::Taille("1920x1080".into())));
        e.suivre("a");
        assert_eq!(e.valeur(Partie::Frequence, "a"), Some(Valeur::Nombre(60)));
    }
    #[test]
    fn dans_le_fichier() {
        let mut e = etat();
        let c = |partie, id: &str, valeur| Changement { partie, id: id.into(), titre: "First screen".into(), depart: None, valeur, suivie: false };
        let v = [c(Partie::Souris, "", None), c(Partie::Dpi, "", Some(Valeur::Nombre(800))), c(Partie::Hdr, "a", Some(Valeur::Oui(false))), c(Partie::Frequence, "a", None), c(Partie::Resolution, "neuf", Some(Valeur::Taille("1x1".into())))];
        assert!(garder(&mut e.profils, "b2", &v, "2026-12-27T10:00:00") && !garder(&mut e.profils, "absent", &v, ""));
        assert_eq!(e.profils.0["Liste"][1], json!({ "Id": "b2", "Nom": "Test", "Mode": "Bureau", "Souris": { "Frequence": 0, "Dpi": 800 }, "Date": "2026-12-27T10:00:00", "Ecrans": { "Liste": [
            { "Id": "a", "Titre": "First screen", "Resolution": null, "Frequence": 0, "Hdr": false },
            { "Id": "neuf", "Titre": "First screen", "Resolution": "1x1", "Frequence": 0, "Hdr": null }] } }));
    }
    #[test]
    fn avant_de_jouer() {
        let mut e = etat();
        let c = |partie, valeur| Changement { partie, id: if partie < Partie::Hdr { "" } else { "a" }.into(), titre: String::new(), depart: None, valeur: Some(valeur), suivie: false };
        let v = [c(Partie::Souris, Valeur::Nombre(4000)), c(Partie::Dpi, Valeur::Nombre(800)), c(Partie::Hdr, Valeur::Oui(false)), c(Partie::Resolution, Valeur::Taille("1920x1080".into()))];
        noter_avant(&mut e.profils, &v, e.souris.modele(), &e.ecrans, None, None);
        let attendu = json!({ "Souris": 1000, "Dpi": 1200, "Hdr": { "a": true }, "Ecrans": { "a": 240 }, "Resolutions": { "a": "2560x1440" } });
        assert_eq!(e.profils.0["Avant"], attendu);
        // Une deuxième fois, le PC a déjà changé : la première valeur reste.
        let neuve = Modele { frequence: 4000, dpi: 800, ..Default::default() };
        noter_avant(&mut e.profils, &v, Some(&neuve), &[Ecran { frequence: 60, hdr: false, ..ecran() }], None, None);
        assert_eq!(e.profils.0["Avant"], attendu);
        e.profils.0["Avant"] = json!("abîmé");
        noter_avant(&mut e.profils, &v[2..3], None, &[Ecran { temporaire: true, ..ecran() }], None, None);
        assert_eq!(e.profils.0["Avant"], json!("abîmé"), "un écran changé par un jeu n'est pas noté");
        noter_avant(&mut e.profils, &v[2..3], None, &[ecran()], None, None);
        assert_eq!(e.profils.0["Avant"], json!({ "Hdr": { "a": true }, "Ecrans": { "a": 240 } }));
    }
    #[test]
    fn ce_qui_est_demande_a_windows() {
        crate::langue::forcer(None);
        let e = ecran();
        let t = |taille: Option<&str>, hz| Tache::Ecran { id: "a".into(), taille: taille.map(String::from), hz };
        let plan = |x: &Tache, h| prevoir(x, &e, h);
        assert_eq!(plan(&t(None, Some(240)), None), (vec![], Plan::Rien));
        let Plan::Essayer(x) = plan(&t(None, Some(500)), Some(240)).1 else { panic!() };
        assert_eq!((x.avant.as_str(), x.apres.as_str(), x.nouvelle.taille, x.ancienne.hz, x.ancienne.garder, x.lignes.len()), ("240 Hz", "500 Hz", None, 240, false, 1));
        assert!(matches!(plan(&t(None, Some(120)), Some(120)).1, Plan::Direct(d, _) if d.garder && d.hz == 120), "déjà l'habituelle : pas d'essai");
        let Plan::Essayer(x) = plan(&t(Some("1920x1080"), Some(144)), Some(144)).1 else { panic!("une autre résolution s'essaie toujours") };
        assert_eq!((x.avant.as_str(), x.apres.as_str(), x.nouvelle.taille, x.ancienne.taille, x.lignes.len()), ("2560 × 1440, 240 Hz", "1920 × 1080, 144 Hz", Some((1920, 1080)), Some((2560, 1440)), 2));
        let (s, r) = plan(&t(Some("999x999"), Some(75)), None);
        assert_eq!((s.len(), r), (2, Plan::Rien));
        assert_eq!((s[0].souci.as_str(), s[1].souci.as_str()), ("999 × 999 n'est plus proposé par cet écran.", "75 Hz n'est pas proposé à cette résolution."));
        assert_eq!(plan(&Tache::Hdr { id: "a".into(), oui: true }, None).1, Plan::Rien);
        assert!(matches!(plan(&Tache::Hdr { id: "a".into(), oui: false }, None).1, Plan::Hdr(false, l) if l.phrase() == "First screen, HDR : HDR activé → HDR désactivé"));
    }
    #[test]
    fn dans_l_ordre() {
        let c = |partie, id: &str, valeur| Changement { partie, id: id.into(), titre: String::new(), depart: None, valeur: Some(valeur), suivie: false };
        let v = [c(Partie::Souris, "", Valeur::Nombre(1)), c(Partie::Hdr, "b", Valeur::Oui(true)), c(Partie::Resolution, "a", Valeur::Taille("1x1".into())), c(Partie::Frequence, "b", Valeur::Nombre(3)), c(Partie::Frequence, "a", Valeur::Nombre(2))];
        assert_eq!(taches(&v), [
            Tache::Souris { hz: Some(1), dpi: None },
            Tache::Hdr { id: "b".into(), oui: true },
            Tache::Ecran { id: "a".into(), taille: Some("1x1".into()), hz: Some(2) },
            Tache::Ecran { id: "b".into(), taille: None, hz: Some(3) },
        ]);
    }
    #[test]
    fn ce_qui_est_dit() {
        crate::langue::forcer(None);
        let bilan = |demandes, faits, lignes: &[Ligne], profil: &str| Bilan { demandes, faits, gardes: faits, lignes, profil, effets: &[], redemarrer: "" }.dire();
        let l = |souci: &str| Ligne { nom: "Souris".into(), avant: "1000 Hz".into(), apres: "4000 Hz".into(), souci: souci.into() };
        assert_eq!(bilan(1, 1, &[l("")], "Jeu"), ("Souris : 1000 Hz → 4000 Hz. Gardé dans « Jeu ».".into(), None));
        assert_eq!(bilan(1, 0, &[Ligne::souci("Souris".into(), "refus.".into())], "Jeu"), ("Souris : refus.".into(), None));
        let (s, f) = bilan(2, 1, &[l(""), Ligne::souci("X".into(), "refus.".into())], "Jeu");
        let f = f.unwrap();
        assert_eq!((s.as_str(), f.titre.as_str(), f.texte.as_str(), f.sauver), ("1 changement appliqué. Gardé dans « Jeu ».", "Une partie des paramètres est appliquée", "1 changement. Gardé dans « Jeu ».", true));
        assert_eq!(bilan(2, 0, &[l("a"), l("b")], "Jeu").1.unwrap().titre, "Rien n'a été changé");
        assert!(bilan(1, 1, &[l("la souris dort")], "Jeu").1.is_some(), "une remarque se montre");
        assert_eq!(bilan(1, 0, &[], "Jeu"), ("Rien n'a été changé.".into(), None));
    }
}
