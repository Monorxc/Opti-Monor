//! Un profil entier : ce que le PC doit devenir, ce que ça changerait, et le PC d'aujourd'hui gardé dans un profil. Même logique que Profils.ps1.
use crate::affichage::{self, format_taille, meme, Ecran};
use crate::choix::{ranger, valeur_profil, Changement, Ligne, Partie, Valeur};
use crate::donnees::*;
use crate::energie::{self, Alimentation};
use crate::etat::Etat;
use crate::langue::{t, tf};
use crate::moteur::{self, Catalogue, Demande, Lu, Reglages, Voulu};
use crate::souris::{self, Souris};
use serde_json::json;
use std::sync::Arc;

/// Tout ce qu'un profil peut régler, lu d'un coup.
pub struct Pc {
    pub souris: Souris,
    pub ecrans: Vec<Ecran>,
    pub alimentation: Option<Alimentation>,
    pub reglages: Reglages,
}
/// À lancer à part : chaque lecture dans son coin, la plus lente donne le temps.
pub fn lire_pc(d: &Dossier, catalogue: Option<Arc<Catalogue>>) -> Pc {
    std::thread::scope(|s| {
        let souris = s.spawn(souris::lire);
        let ecrans = s.spawn(affichage::lire);
        let alimentation = s.spawn(|| energie::lire().ok());
        let reglages = moteur::lire(d, catalogue);
        Pc { souris: souris.join().unwrap_or(Souris::Inconnue), ecrans: ecrans.join().unwrap_or_default(), alimentation: alimentation.join().unwrap_or_default(), reglages }
    })
}

pub fn nouveau(nom: &str, m: Mode, lanceur: &str) -> Value {
    json!({
        "Id": identifiant(), "Nom": nom, "Mode": m.cle(), "Date": null, "Souris": { "Frequence": null, "Dpi": null }, "Ecrans": { "Liste": [] }, "Alimentation": {},
        "Reglages": { "Inclus": true, "Etats": {} }, "Lanceur": lanceur, "Applis": {}, "Taches": {}, "Services": {}
    })
}
/// Il y a toujours un profil par mode, choisi, et un pour chaque lanceur installé qui en a un (ajouté une seule fois, pour pouvoir le supprimer). Rend vrai si quelque chose manquait.
pub fn de_base(p: &mut Profils, config: &Value, installe: &dyn Fn(&str) -> bool) -> bool {
    let avant = p.0.clone();
    if !p.0.is_object() {
        p.0 = json!({ "Choix": {}, "Avant": {}, "Modeles": [] });
    }
    let langue = if crate::langue::anglais() { "en" } else { "fr" };
    let ancienne = Some(mot(&p.0["Langue"])).filter(|l| !l.is_empty()).unwrap_or("fr".into());
    let base = |m: Mode| if m == Mode::Bureau { ["Bureautique", "Desktop"] } else { ["Jeu", "Gaming"] };
    if ancienne != langue {
        // Le profil de base porte le nom de son mode : il suit la langue de l'application.
        for m in [Mode::Bureau, Mode::Jeu] {
            let (neuf, noms) = (m.nom(), p.du_mode(m));
            let vieux: Vec<&(String, String)> = noms.iter().filter(|x| x.1 != neuf && base(m).contains(&x.1.as_str())).collect();
            if let ([x], false) = (vieux.as_slice(), noms.iter().any(|x| x.1 == neuf)) {
                if let Some(q) = p.trouver(&x.0) {
                    q["Nom"] = json!(neuf);
                }
            }
        }
    }
    p.0["Langue"] = json!(langue);
    for m in [Mode::Bureau, Mode::Jeu] {
        if p.du_mode(m).is_empty() {
            p.ajouter(nouveau(&m.nom(), m, ""));
        }
    }
    // Avant la 2.1 : les trois d'un coup.
    let mut modeles: Vec<String> = match &p.0["Modeles"] {
        Value::Bool(oui) => if *oui { ["Epic", "Steam", "Riot"].map(String::from).to_vec() } else { vec![] },
        v => liste(v).into_iter().map(mot).filter(|s| !s.is_empty()).collect(),
    };
    for l in liste(&config["Lanceurs"]) {
        let (id, nom) = (mot(&l["Id"]), mot(&l["Profil"]));
        if nom.is_empty() || modeles.contains(&id) || !installe(&id) {
            continue;
        }
        if !p.du_mode(Mode::Jeu).iter().any(|x| x.1.to_lowercase() == nom.to_lowercase()) {
            p.ajouter(nouveau(&nom, Mode::Jeu, &id));
        }
        modeles.push(id);
    }
    p.0["Modeles"] = json!(modeles);
    if !p.0["Choix"].is_object() {
        p.0["Choix"] = json!({});
    }
    for m in [Mode::Bureau, Mode::Jeu] {
        let v = p.du_mode(m);
        if !v.iter().any(|x| p.0["Choix"][m.cle()] == *x.0) {
            p.0["Choix"][m.cle()] = json!(v[0].0);
        }
    }
    p.0 != avant
}
fn identifiant() -> String {
    let g = windows::core::GUID::new().map(|g| g.data1).unwrap_or(maintenant() as u32);
    format!("{g:08x}")
}
/// Un profil d'une ancienne version, ou incomplet : mis au format d'aujourd'hui. Rend vrai si quelque chose manquait.
pub fn completer(p: &mut Value) -> bool {
    let avant = p.clone();
    let m = if p["Mode"] == "Jeu" { Mode::Jeu } else { Mode::Bureau };
    let mut neuf = nouveau("", m, "");
    // Une ligne coupée dans l'ancien format devient « Ne pas changer ».
    let coupe = |k: &str| p[k]["Inclus"] == false;
    let (souris, ecrans) = (coupe("Souris"), coupe("Ecrans"));
    for (k, v) in neuf.as_object_mut().into_iter().flatten() {
        if let Some(x) = p.get(k.as_str()).filter(|x| !x.is_null()) {
            if v.is_object() && x.is_object() {
                for (k, x) in x.as_object().into_iter().flatten() {
                    v[k.as_str()] = x.clone();
                }
            } else if !v.is_object() {
                *v = x.clone();
            }
        }
    }
    let mut l: Vec<Value> = liste(&p["Ecrans"]["Liste"]).into_iter().cloned().collect();
    for e in &mut l {
        for (k, d) in [("Resolution", Value::Null), ("Frequence", json!(0)), ("Hdr", Value::Null)] {
            if e.get(k).is_none() {
                e[k] = d;
            }
        }
        if ecrans {
            e["Frequence"] = json!(0);
        }
    }
    neuf["Ecrans"] = json!({ "Liste": l });
    neuf["Souris"] = json!({ "Frequence": if souris { json!(0) } else { neuf["Souris"]["Frequence"].clone() }, "Dpi": neuf["Souris"]["Dpi"] });
    if !neuf["Reglages"]["Etats"].is_object() {
        neuf["Reglages"]["Etats"] = json!({});
    }
    *p = neuf;
    *p != avant
}

impl Etat {
    pub fn recevoir_pc(&mut self, pc: Pc) {
        self.souris = pc.souris;
        if !pc.ecrans.is_empty() {
            self.recevoir_ecrans(pc.ecrans);
        }
        if let Some(a) = pc.alimentation {
            self.poser(a);
        }
        self.poser(pc.reglages);
        self.souris_par_defaut();
    }
    /// Change `profils.json`, relu juste avant : la 1.11.3 ou un jeu ont pu l'écrire depuis. En cas d'erreur, rien n'a bougé.
    pub fn changer_profils<T>(&mut self, f: impl FnOnce(&mut Etat) -> T) -> std::result::Result<T, String> {
        if crate::app::ouverte_ailleurs() {
            return Err(t(crate::app::OUVERTE));
        }
        self.relire();
        let r = f(self);
        if let Err(x) = self.garder_profils() {
            self.relire();
            return Err(tf("Ce choix n'a pas pu être gardé : %1", &[&x]));
        }
        self.tenir();
        if let Some(d) = &self.dossier {
            crate::jeux::veiller(d, &self.profils, &crate::jeux::Jeux::lire(d)); // le profil d'un jeu a pu changer de nom ou disparaître
        }
        Ok(r)
    }
    pub fn profil(&self, id: &str) -> Option<&Value> {
        liste(&self.profils.0["Liste"]).into_iter().find(|p| mot(&p["Id"]) == id)
    }
    /// Celui d'un mode : le profil regardé s'il est de ce mode, sinon celui que ce mode utilise.
    pub fn profil_montre(&self, m: Mode) -> &Value {
        if self.mode_vu() == m { self.profil_vu() } else { self.profils.choisi(m) }
    }
    pub fn garder_profils(&self) -> std::result::Result<(), String> {
        self.dossier.as_ref().map_or(Ok(()), |d| d.ecrire("profils.json", &self.profils.0).map_err(|e| e.to_string()))
    }
    /// Jamais encore enregistré : la souris au maximum en jeu (moins sur un petit processeur), à 1000 Hz en Bureautique.
    fn souris_par_defaut(&mut self) {
        let Some(f) = self.souris.modele().map(|s| s.frequences.clone()) else { return };
        let mut change = false;
        for p in self.profils.tous() {
            if !p["Date"].is_null() || !p["Souris"]["Frequence"].is_null() {
                continue;
            }
            let maxi = if p["Mode"] != "Jeu" { 1000 } else { crate::adaptation::plafond_souris() };
            if let Some(hz) = f.iter().filter(|h| **h <= maxi).next_back() {
                p["Souris"]["Frequence"] = json!(hz);
                change = true;
            }
        }
        if change {
            let _ = self.garder_profils();
        }
    }
    /// Ce que le PC doit devenir : le profil, complété en Bureautique par les valeurs d'avant le jeu.
    pub fn cible(&self, p: &Value) -> Vec<Changement> {
        let mut v: Vec<Changement> = vec![];
        let mut mettre = |partie, id: &str, titre: &str, valeur: Option<Valeur>| {
            let Some(valeur) = valeur else { return };
            if let Some(x) = v.iter_mut().find(|x| x.partie == partie && x.id == id) {
                x.valeur = Some(valeur);
            } else {
                let titre = self.titre_de(partie, id).unwrap_or(titre.into());
                v.push(Changement { partie, id: id.into(), titre, depart: self.actuelle(partie, id), valeur: Some(valeur), suivie: false });
            }
        };
        let nombre = |v: &Value| v.as_i64().filter(|n| *n != 0).map(Valeur::Nombre);
        let objet = |v: &Value| v.as_object().cloned().unwrap_or_default();
        if p["Mode"] != "Jeu" {
            let a = &self.profils.0["Avant"];
            mettre(Partie::Souris, "", "", nombre(&a["Souris"]));
            mettre(Partie::Dpi, "", "", nombre(&a["Dpi"]));
            for (id, x) in objet(&a["Resolutions"]) {
                mettre(Partie::Resolution, &id, "", vrai(&x).then(|| Valeur::Taille(mot(&x))));
            }
            for (id, x) in objet(&a["Ecrans"]) {
                mettre(Partie::Frequence, &id, "", nombre(&x));
            }
            for (id, x) in objet(&a["Hdr"]) {
                mettre(Partie::Hdr, &id, "", x.as_bool().map(Valeur::Oui));
            }
            for (k, x) in objet(&a["Alimentation"]).into_iter().filter(|x| x.0 != "Secteur") {
                mettre(Partie::Alimentation, &k, "", vrai(&x).then(|| Valeur::Texte(mot(&x))));
            }
            for (id, x) in objet(&a["Reglages"]) {
                mettre(Partie::Reglage, &id, "", vrai(&x).then(|| Valeur::Texte(mot(&x))));
            }
        }
        mettre(Partie::Souris, "", "", valeur_profil(p, Partie::Souris, ""));
        mettre(Partie::Dpi, "", "", valeur_profil(p, Partie::Dpi, ""));
        for e in liste(&p["Ecrans"]["Liste"]) {
            let id = mot(&e["Id"]);
            for partie in [Partie::Resolution, Partie::Frequence, Partie::Hdr] {
                mettre(partie, &id, &mot(&e["Titre"]), valeur_profil(p, partie, &id));
            }
        }
        for (k, _) in energie::CLES {
            mettre(Partie::Alimentation, k, "", valeur_profil(p, Partie::Alimentation, k));
        }
        for id in objet(&p["Reglages"]["Etats"]).keys() {
            mettre(Partie::Reglage, id, "", valeur_profil(p, Partie::Reglage, id));
        }
        ranger(&mut v);
        v
    }
    /// Les réglages de Windows à changer pour atteindre cette cible.
    pub fn demandes(&self, cible: &[Changement]) -> Vec<Demande> {
        let Some(r) = self.lu::<Reglages>() else { return vec![] };
        r.catalogue.tous().filter_map(|x| {
            let v = cible.iter().find(|c| c.partie == Partie::Reglage && c.id == x.id)?.valeur.as_ref()?;
            let lu = r.lu(&x.id);
            (x.profil() && matches!(lu, Lu::Active | Lu::Desactive | Lu::Partiel) && lu.cle() != v.texte()).then(|| Some((x.id.clone(), Voulu::de(v.texte())?)))?
        }).collect()
    }
    /// Ce que ce profil changerait maintenant, sans rien toucher.
    pub fn apercu(&self, p: &Value) -> Vec<Ligne> {
        let c = self.cible(p);
        let de = |partie, id: &str| c.iter().find(|c| c.partie == partie && c.id == id).and_then(|c| c.valeur.clone());
        let ligne = |nom: String, avant: String, apres: String| Ligne { nom, avant, apres, souci: String::new() };
        let mut v = vec![];
        if let Some(s) = self.souris.modele() {
            if let Some(hz) = de(Partie::Souris, "").map(|v| v.nombre()).filter(|h| *h != s.frequence) {
                v.push(ligne(t("Souris"), format!("{} Hz", s.frequence), format!("{hz} Hz")));
            }
            if let Some(d) = de(Partie::Dpi, "").map(|v| v.nombre()).filter(|d| s.dpi > 0 && *d != s.dpi) {
                v.push(ligne(t("DPI de la souris"), format!("{} DPI", s.dpi), format!("{d} DPI")));
            }
        }
        for e in &self.ecrans {
            if let Some(Valeur::Oui(h)) = de(Partie::Hdr, &e.id).filter(|h| e.hdr_possible && *h != Valeur::Oui(e.hdr)) {
                v.push(ligne(format!("{}, HDR", e.titre), Valeur::Oui(e.hdr).dire(Partie::Hdr, ""), Valeur::Oui(h).dire(Partie::Hdr, "")));
            }
            if let Some(Valeur::Taille(x)) = de(Partie::Resolution, &e.id).filter(|x| x.texte() != e.ici()) {
                v.push(ligne(tf("%1, résolution", &[&e.titre]), format_taille(&e.ici()), format_taille(&x)));
            }
            if let Some(hz) = de(Partie::Frequence, &e.id).map(|v| v.nombre() as u32).filter(|h| !meme(*h, e.frequence)) {
                v.push(ligne(e.titre.clone(), format!("{} Hz", e.frequence), format!("{hz} Hz")));
            }
        }
        if let Some(a) = self.lu::<Alimentation>() {
            for (k, _) in energie::CLES {
                let Some(x) = de(Partie::Alimentation, k) else { continue };
                let x = a.a_ma_facon(k, x.texte());
                if !a.valeur(k).is_empty() && x != a.valeur(k) {
                    v.push(ligne(energie::nom(k), energie::dire(k, a.valeur(k)), energie::dire(k, &x)));
                }
            }
        }
        if let Some(r) = self.lu::<Reglages>() {
            for (id, voulu) in self.demandes(&c) {
                v.push(ligne(r.noms([id.clone()]), r.lu(&id).dire(), moteur::dire_etat(voulu.cle())));
            }
        }
        v
    }
    /// Ce que les réglages de Windows de ce profil changeraient dans le détail.
    /// Les services de lanceurs qu'il arrêterait ou lancerait.
    pub fn ligne_lanceur(&self, p: &Value) -> Option<Ligne> {
        let id = mot(&p["Lanceur"]);
        let nom = |id: &str| liste(&self.config["Lanceurs"]).into_iter().find(|l| !id.is_empty() && mot(&l["Id"]) == id).map_or_else(|| t("Tous les lanceurs"), |l| crate::langue::lire(&mot(&l["Nom"])));
        (!id.is_empty() && id != self.lanceur_actif).then(|| Ligne { nom: t("Services des lanceurs de jeux"), avant: nom(&self.lanceur_actif), apres: nom(&id), souci: String::new() })
    }
    pub fn effets(&self, p: &Value) -> Vec<moteur::Effet> {
        let (Some(d), Some(r)) = (&self.dossier, self.lu::<Reglages>()) else { return vec![] };
        let v = self.demandes(&self.cible(p));
        if v.is_empty() { vec![] } else { moteur::effets(d, &r.catalogue, &v) }
    }

    // ------------------------------------------------- Garder et comparer ------

    /// Met l'état actuel du PC dans un profil. Ce qui est illisible (souris éteinte, écran débranché) garde l'ancienne valeur.
    pub fn etat_dans(&mut self, id: &str) {
        let souris = self.souris.modele().map(|s| (s.frequence, s.dpi));
        let ecrans = self.ecrans.clone();
        let alimentation = self.lu::<Alimentation>().cloned();
        let etats: serde_json::Map<String, Value> = self.lu::<Reglages>().map(|r| r.catalogue.tous().filter(|x| x.profil() && r.lu(&x.id).net()).map(|x| (x.id.clone(), json!(r.lu(&x.id).cle()))).collect()).unwrap_or_default();
        let Some(p) = self.profils.trouver(id) else { return };
        completer(p);
        if let Some((hz, dpi)) = souris {
            p["Souris"]["Frequence"] = json!(hz);
            if dpi > 0 {
                p["Souris"]["Dpi"] = json!(dpi);
            }
        }
        let vieux: Vec<Value> = liste(&p["Ecrans"]["Liste"]).into_iter().cloned().collect();
        // La résolution n'est retenue que si elle a été choisie : la plupart du temps c'est celle de la dalle, et le profil n'a pas à s'en occuper.
        let mut l: Vec<Value> = ecrans.iter().map(|e| {
            let reglee = vieux.iter().any(|v| mot(&v["Id"]) == e.id && vrai(&v["Resolution"])) || (!e.native.is_empty() && e.ici() != e.native);
            json!({ "Id": e.id, "Titre": e.titre, "Resolution": reglee.then(|| e.ici()), "Frequence": e.frequence, "Hdr": e.hdr_possible.then_some(e.hdr) })
        }).collect();
        l.extend(vieux.into_iter().filter(|v| !ecrans.iter().any(|e| e.id == mot(&v["Id"]))));
        p["Ecrans"]["Liste"] = json!(l);
        if let Some(a) = alimentation {
            for (k, _) in energie::CLES {
                if !a.valeur(k).is_empty() {
                    p["Alimentation"][k] = json!(a.valeur(k));
                }
            }
        }
        if !etats.is_empty() {
            p["Reglages"]["Etats"] = Value::Object(etats);
        }
        p["Date"] = json!(date_ici());
    }
    /// Un nouveau profil part de l'état actuel du PC. Rend son nom de fichier.
    pub fn ajouter_profil(&mut self, nom: &str, m: Mode) -> String {
        let p = nouveau(nom, m, "");
        let id = mot(&p["Id"]);
        self.profils.ajouter(p);
        self.etat_dans(&id);
        id
    }
    /// Ce qui empêche d'utiliser ce nom. `sauf` : le profil qu'on renomme.
    pub fn erreur_nom(&self, nom: &str, m: Mode, sauf: &str) -> Option<String> {
        if nom.is_empty() {
            return Some(t("Donne un nom au profil."));
        }
        self.profils.du_mode(m).iter().any(|p| p.0 != sauf && p.1.to_lowercase() == nom.to_lowercase()).then(|| tf("Un profil « %1 » existe déjà.", &[&nom]))
    }
    /// Ce qu'un profil contient, ligne par ligne : une clé, le nom, la valeur.
    pub fn contenu(&self, p: &Value) -> Vec<(String, String, String)> {
        let mut v = vec![];
        let mut ajouter = |partie: Partie, id: &str, titre: &str| {
            if let Some(x) = valeur_profil(p, partie, id) {
                let c = Changement { partie, id: id.into(), titre: titre.into(), depart: None, valeur: None, suivie: false };
                v.push((format!("{partie:?} {id}"), c.nom(), x.dire(partie, id)));
            }
        };
        ajouter(Partie::Souris, "", "");
        ajouter(Partie::Dpi, "", "");
        for e in liste(&p["Ecrans"]["Liste"]) {
            for partie in [Partie::Resolution, Partie::Frequence, Partie::Hdr] {
                ajouter(partie, &mot(&e["Id"]), &mot(&e["Titre"]));
            }
        }
        for (k, _) in energie::CLES {
            ajouter(Partie::Alimentation, k, "");
        }
        if let Some(r) = self.lu::<Reglages>() {
            for x in r.catalogue.tous() {
                ajouter(Partie::Reglage, &x.id, &x.nom_affiche());
            }
        }
        v
    }
}
/// Les lignes « avant → après » entre deux contenus.
pub fn comparer(avant: &[(String, String, String)], apres: &[(String, String, String)]) -> Vec<Ligne> {
    apres.iter().filter_map(|a| {
        let ancien = avant.iter().find(|x| x.0 == a.0).map_or_else(|| t("rien"), |x| x.2.clone());
        (ancien != a.2).then(|| Ligne { nom: a.1.clone(), avant: ancien, apres: a.2.clone(), souci: String::new() })
    }).collect()
}

/// De retour en Bureautique : chaque valeur d'avant le jeu a fini de servir une fois remise. Celles qui n'ont pas pu l'être attendent le prochain essai.
pub fn ranger_avant(p: &mut Profils, reste: &[(Partie, String)]) {
    let garde = |partie, id: &str| reste.iter().any(|r| r.0 == partie && r.1 == id);
    let a = &mut p.0["Avant"];
    if !a.is_object() {
        return;
    }
    for (k, partie) in [("Souris", Partie::Souris), ("Dpi", Partie::Dpi)] {
        if !garde(partie, "") {
            a[k] = Value::Null;
        }
    }
    for (k, partie) in [("Resolutions", Partie::Resolution), ("Ecrans", Partie::Frequence), ("Hdr", Partie::Hdr), ("Alimentation", Partie::Alimentation), ("Reglages", Partie::Reglage)] {
        match a[k].as_object_mut() {
            Some(o) => o.retain(|id, _| garde(partie, id) || (id == "Secteur" && garde(Partie::Alimentation, "Mode"))),
            None => a[k] = json!({}),
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::souris::Modele;
    fn etat() -> Etat {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("opti-rust-sans"));
        let mut b = nouveau("Bureautique", Mode::Bureau, "");
        let mut j = nouveau("Jeu", Mode::Jeu, "");
        (b["Id"], j["Id"]) = (json!("b"), json!("j"));
        j["Souris"]["Frequence"] = json!(4000);
        j["Alimentation"]["Ecran"] = json!("0");
        e.profils = Profils(json!({ "Liste": [b, j], "Choix": { "Bureau": "b", "Jeu": "j" }, "Avant": { "Souris": 500, "Ecrans": { "loin": 60 }, "Alimentation": { "Ecran": "600", "Secteur": "1" } } }));
        e.souris = Souris::Prete(Modele { nom: "S".into(), frequence: 1000, frequences: vec![500, 1000, 4000], dpi: 800, ..Default::default() });
        e.poser(Alimentation { ecran: "300".into(), veille: "0".into(), ..Default::default() });
        e
    }
    #[test]
    fn profils_de_base() {
        crate::langue::forcer(None);
        let config = json!({ "Lanceurs": [{ "Id": "Epic", "Profil": "Fortnite" }, { "Id": "Steam", "Profil": "Steam" }, { "Id": "EA" }] });
        let epic = |id: &str| id == "Epic";
        let mut p = Profils::default();
        assert!(de_base(&mut p, &config, &epic) && !de_base(&mut p, &config, &epic));
        let noms = |p: &Profils| [Mode::Bureau, Mode::Jeu].map(|m| p.du_mode(m).into_iter().map(|x| x.1).collect::<Vec<_>>().join(","));
        assert_eq!(noms(&p), ["Bureautique", "Jeu,Fortnite"]);
        assert!(p.choisi(Mode::Jeu)["Nom"] == "Jeu" && p.0["Modeles"] == json!(["Epic"]) && p.0["Langue"] == "fr");
        // Supprimé par la personne : il ne revient pas.
        p.0["Liste"].as_array_mut().unwrap().pop();
        assert!(!de_base(&mut p, &config, &epic) && noms(&p)[1] == "Jeu");
        // Gardé en anglais : les noms de base suivent la langue, pas les autres.
        p.0["Langue"] = json!("en");
        p.0["Liste"][0]["Nom"] = json!("Desktop");
        p.0["Liste"][1]["Nom"] = json!("Mon jeu");
        assert!(de_base(&mut p, &config, &epic));
        assert_eq!(noms(&p), ["Bureautique", "Mon jeu"]);
        // D'une vieille version : les modèles étaient notés d'un bloc.
        p.0["Modeles"] = json!(true);
        assert!(de_base(&mut p, &config, &|_| true) && noms(&p)[1] == "Mon jeu");
    }
    #[test]
    fn ce_que_le_pc_doit_devenir() {
        let mut e = etat();
        let dire = |v: Vec<Changement>| v.iter().map(|c| format!("{:?}{}={}", c.partie, c.id, c.valeur.as_ref().unwrap().dire(c.partie, &c.id))).collect::<Vec<_>>().join(" ");
        assert_eq!(dire(e.cible(&e.profils.0["Liste"][1])), "Souris=4000 Hz AlimentationEcran=jamais", "en jeu, rien ne revient d'avant");
        assert_eq!(dire(e.cible(&e.profils.0["Liste"][0])), "Souris=500 Hz AlimentationEcran=10 min Frequenceloin=60 Hz");
        let v = e.apercu(&e.profils.0["Liste"][0].clone());
        assert_eq!(v.iter().map(Ligne::phrase).collect::<Vec<_>>(), ["Souris : 1000 Hz → 500 Hz", "Extinction de l'écran : 5 min → 10 min"], "un écran débranché n'est pas annoncé");
        ranger_avant(&mut e.profils, &[(Partie::Frequence, "loin".into())]);
        assert_eq!(e.profils.0["Avant"], json!({ "Souris": null, "Ecrans": { "loin": 60 }, "Alimentation": {}, "Dpi": null, "Resolutions": {}, "Hdr": {}, "Reglages": {} }));
    }
    #[test]
    fn garder_le_pc() {
        let mut e = etat();
        e.profils.trouver("b").unwrap()["Ecrans"]["Liste"] = json!([{ "Id": "loin", "Titre": "TV", "Resolution": null, "Frequence": 60, "Hdr": null }]);
        let avant = e.contenu(&e.profils.0["Liste"][0]);
        e.etat_dans("b");
        let p = e.profils.0["Liste"][0].clone();
        assert_eq!((&p["Souris"], &p["Alimentation"], mot(&p["Ecrans"]["Liste"][0]["Id"])), (&json!({ "Frequence": 1000, "Dpi": 800 }), &json!({ "Ecran": "300", "Veille": "0" }), "loin".to_string()));
        assert_eq!(comparer(&avant, &e.contenu(&p)).iter().map(Ligne::phrase).collect::<Vec<_>>(), ["Souris : rien → 1000 Hz", "DPI de la souris : rien → 800 DPI", "Extinction de l'écran : rien → 5 min", "Mise en veille du PC : rien → jamais"]);
        let id = e.ajouter_profil("Test", Mode::Jeu);
        assert!(id.len() == 8 && e.profils.du_mode(Mode::Jeu).len() == 2 && e.erreur_nom("test", Mode::Jeu, "").is_some() && e.erreur_nom("Test", Mode::Jeu, &id).is_none() && e.erreur_nom("Test", Mode::Bureau, "").is_none());
    }
    #[test]
    fn un_ancien_fichier() {
        let mut p = json!({ "Id": "x", "Nom": "Vieux", "Mode": "Jeu", "Souris": { "Inclus": false, "Frequence": 1000 }, "Ecrans": { "Inclus": true, "Liste": { "Id": "a", "Titre": "T", "Frequence": 60 } } });
        assert!(completer(&mut p) && !completer(&mut p));
        assert_eq!((&p["Souris"], &p["Ecrans"]["Liste"][0], &p["Reglages"]), (&json!({ "Frequence": 0, "Dpi": null }), &json!({ "Id": "a", "Titre": "T", "Frequence": 60, "Resolution": null, "Hdr": null }), &json!({ "Inclus": true, "Etats": {} })));
    }
}
