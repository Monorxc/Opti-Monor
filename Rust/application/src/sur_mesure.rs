//! Les résolutions sur mesure d'un écran : la petite fenêtre qui en ajoute ou en enlève. Même logique que Resolutions.ps1 et Resolutions.cs.
//! C'est le pilote qui les crée : Opti Monor le demande à celui d'AMD (`gpu::sur_mesure`), et explique où aller pour les autres.
//! L'onglet Carte graphique la garde (`carte::Ici`) : ses `quoi` commencent par « sm- », comme les noms de ses champs.
use crate::affichage::{self, couper, format_mode, format_taille, meme, Definition, Ecran};
use crate::app::Action;
use crate::choix::{Fiche, Partie, Valeur};
use crate::donnees::Value;
use crate::etat::{Champ, Page};
use crate::gpu::{self, Materiel, Taille};
use crate::langue::{t, tf};
use crate::onglets::{prendre, Bloc, Ctx, Droite, Ligne, Resultat, Ton, B};
use crate::pc::{self, Reg, Rendu};
use serde_json::json;
use std::time::Duration;

/// Les minutages d'une image envoyée à l'écran, comme le pilote les attend. Même ordre que `ADLX_CustomResolution`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Minutage {
    pub largeur: i32,
    pub hauteur: i32,
    pub frequence: i32,
    pub entrelace: i32,
    /// 1 : CVT-RB, la norme des écrans plats.
    pub norme: i32,
    /// En kHz.
    pub horloge: i32,
    pub options: i32,
    pub total_h: i32,
    pub total_v: i32,
    pub visible_h: i32,
    pub visible_v: i32,
    pub avant_h: i32,
    pub avant_v: i32,
    pub synchro_h: i32,
    pub synchro_v: i32,
    pub polarite_h: i32,
    pub polarite_v: i32,
}
/// La norme CVT-RB de VESA : l'horloge et les marges pour cette taille et cette fréquence.
pub fn calculer(largeur: i32, hauteur: i32, frequence: i32) -> Minutage {
    let format = |l: i32, h: i32| hauteur * l % h == 0 && (hauteur * l / h - largeur).abs() < 8;
    // La norme reconnaît les formats courants à cette valeur.
    let synchro = match () {
        _ if format(4, 3) => 4,
        _ if format(16, 9) => 5,
        _ if format(16, 10) => 6,
        _ if format(5, 4) || format(15, 9) => 7,
        _ => 10,
    };
    // La durée d'une ligne, en microsecondes.
    let ligne = (1_000_000.0 / frequence as f64 - 460.0) / hauteur as f64;
    let vide = ((460.0 / ligne) as i32 + 1).max(3 + synchro + 6);
    let (total_h, total_v) = (largeur + 160, hauteur + vide);
    let horloge = (frequence as i64 * total_v as i64 * total_h as i64 / 250_000) as i32 * 250;
    Minutage { largeur, hauteur, frequence, norme: 1, horloge, total_h, total_v, visible_h: largeur, visible_v: hauteur, avant_h: 48, avant_v: 3, synchro_h: 32, synchro_v: synchro, polarite_v: 1, ..Default::default() }
}

/// La carte d'identité que l'écran donne à Windows : c'est elle que le pilote reconnaît. `id` : `\\?\DISPLAY#modèle#prise#{...}`
pub fn edid(id: &str) -> String {
    let m: Vec<&str> = id.split('#').collect();
    let [r"\\?\DISPLAY", modele, prise, _, ..] = m.as_slice() else { return String::new() };
    if modele.is_empty() || prise.is_empty() || modele.contains('\\') || prise.contains('\\') {
        return String::new();
    }
    match pc::lire(&format!("HKLM:\\SYSTEM\\CurrentControlSet\\Enum\\DISPLAY\\{modele}\\{prise}\\Device Parameters"), "EDID") {
        Some(Reg::Octets(o)) => o.iter().map(|b| format!("{b:02X}")).collect(),
        _ => String::new(),
    }
}
/// Ce qui est écrit dans les trois champs, ou ce qui ne va pas.
fn verifier(ecrits: &[String; 3], maxi: &str, max_hz: u32) -> Rendu<Taille> {
    let n = |s: &String| if (2..=5).contains(&s.len()) && s.bytes().all(|c| c.is_ascii_digit()) { s.parse::<i32>().unwrap_or(0) } else { 0 };
    let (l, h, hz) = (n(&ecrits[0]), n(&ecrits[1]), n(&ecrits[2]));
    let (lm, hm) = couper(maxi).unwrap_or_default();
    match () {
        _ if l == 0 || h == 0 || hz == 0 => Err(t("Écris trois nombres, par exemple 1720, 1080 et 144.")),
        _ if l > lm || h > hm => Err(tf("Ton écran a %1 points : pas plus.", &[&format_taille(maxi)])),
        _ if l < 800 || h < 600 => Err(t("Au moins 800 × 600, sinon Windows devient inutilisable.")),
        _ if l % 2 != 0 || h % 2 != 0 => Err(t("La largeur et la hauteur doivent être des nombres pairs.")),
        _ if hz < 24 || hz > max_hz as i32 => Err(tf("La fréquence va de 24 à %1 Hz sur cet écran.", &[&max_hz])),
        _ => Ok((l, h, hz)),
    }
}
fn cle(t: Taille) -> String {
    format!("{}x{}", t.0, t.1)
}
fn dire(t: Taille) -> String {
    format_mode(&cle(t), t.2 as u32)
}
/// Celle de cette liste qui vaut la fréquence voulue.
fn proposee(e: &Ecran, t: Taille) -> Option<u32> {
    e.frequences_a(&cle(t))?.iter().copied().find(|f| meme(*f, t.2 as u32))
}

/// Le pilote et Windows mettent une à plusieurs secondes. Rend les écrans relus, et si la liste de Windows a suivi.
fn changer(id: &str, edid: &str, t: Taille, ajout: bool) -> Rendu<(Vec<Ecran>, bool)> {
    gpu::sur_mesure_changer(edid, t, ajout)?;
    if pc::a_blanc() {
        faire_semblant(id, t, ajout);
    }
    let mut v = vec![];
    for i in 0..20 {
        if i > 0 {
            std::thread::sleep(Duration::from_millis(250));
        }
        v = affichage::lire();
        if v.iter().find(|e| e.id == id).is_some_and(|e| proposee(e, t).is_some()) == ajout {
            return Ok((v, true));
        }
    }
    Ok((v, false))
}
/// Pendant un essai, la liste de Windows suit « pour de faux ».
fn faire_semblant(id: &str, t: Taille, ajout: bool) {
    let mut faux = affichage::FAUX.lock().unwrap_or_else(|e| e.into_inner());
    let Some(e) = faux.iter_mut().flatten().find(|e| e.id == id) else { return };
    e.resolutions.retain(|r| r.cle != cle(t));
    if ajout {
        e.resolutions.push(Definition { cle: cle(t), frequences: vec![t.2 as u32] });
        e.resolutions.sort_by_key(|r| std::cmp::Reverse(couper(&r.cle)));
    }
}

const CHAMPS: [&str; 3] = ["sm-largeur", "sm-hauteur", "sm-frequence"];

/// La demande en cours. Un seul écran à la fois.
#[derive(Default)]
pub struct SurMesure {
    id: String,
    titre: String,
    edid: String,
    /// Ce que le pilote garde déjà.
    liste: Vec<Taille>,
    maxi: String,
    max_hz: u32,
    /// Ce que le pilote est en train de faire : la taille, et si c'est un ajout.
    demande: Option<(Taille, bool)>,
}
impl SurMesure {
    /// Ses demandes et ses champs. Rend faux si ça ne le concerne pas.
    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) -> bool {
        let champ = v.as_str().and_then(|s| CHAMPS.into_iter().find(|n| *n == s));
        match (quoi, champ) {
            ("sm-ouvrir", _) => self.ouvrir(v.as_str().unwrap_or(""), c),
            ("sm-ajouter", _) | ("entree", Some(_)) => self.confirmer(c),
            ("sm-enlever", _) => {
                let n = |i: usize| v[i].as_i64().unwrap_or(0) as i32;
                c.fermer_fiche();
                self.lancer((n(0), n(1), n(2)), false, c);
            }
            // Cinq chiffres suffisent.
            ("tape", Some(nom)) => {
                if let Some(s) = c.e.champs.get_mut(nom).filter(|s| s.chars().count() > 5) {
                    *s = s.chars().take(5).collect();
                    c.e.curseur = c.e.curseur.min(5);
                }
            }
            _ => return false,
        }
        true
    }
    fn ouvrir(&mut self, id: &str, c: &mut Ctx) {
        let Some(e) = c.e.ecran(id).cloned() else { return };
        if self.demande.is_some() {
            return;
        }
        if e.marque != "AMD" {
            return c.fiche(ailleurs(&e, c.e.lu::<Materiel>()));
        }
        let lu = edid(&e.id);
        if lu.is_empty() {
            return c.dire(tf("%1 ne donne pas son identité à Windows : le pilote AMD ne peut pas lui ajouter de résolution.", &[&e.titre]));
        }
        c.dire(tf("%1 : lecture des résolutions sur mesure...", &[&e.titre]));
        *self = SurMesure { id: e.id, titre: e.titre, edid: lu.clone(), ..Default::default() };
        c.faire("sm-lue", move || gpu::sur_mesure(&lu));
    }
    /// Un résultat. Rend ce qui n'est pas à elle.
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) -> Option<Resultat> {
        match quoi {
            "sm-lue" => match prendre::<Rendu<Vec<Taille>>>(r)? {
                Ok(v) => {
                    self.liste = v;
                    self.depart(c);
                    self.montrer("", c);
                }
                Err(x) => c.dire(tf("%1 : %2", &[&self.titre, &x])),
            },
            "sm-faite" => {
                let (taille, ajout) = self.demande.take()?;
                let nom = dire(taille);
                match prendre::<Rendu<(Vec<Ecran>, bool)>>(r)? {
                    Err(x) => {
                        c.dire(tf("%1 : %2", &[&self.titre, &x]));
                        if ajout {
                            let piste = if taille.2 > 60 { t(" Essaie une fréquence plus basse : le pilote AMD s'arrête parfois à 200 Hz.") } else { String::new() };
                            self.montrer(&format!("{x}{piste}"), c);
                        }
                    }
                    Ok((ecrans, suivi)) => {
                        c.e.recevoir_ecrans(ecrans);
                        match (ajout, suivi) {
                            (false, _) => c.dire(tf("%1 : %2 est enlevée.", &[&self.titre, &nom])),
                            (_, false) => c.dire(tf("%1 est dans le pilote, mais Windows ne la propose pas encore. Redémarre le PC si elle n'apparaît pas dans le menu.", &[&nom])),
                            _ => self.choisir(taille, "est ajoutée", c),
                        }
                    }
                }
            }
            _ => return Some(r),
        }
        None
    }
    fn mesurer(&mut self, e: &Ecran) {
        self.maxi = if e.native.is_empty() { e.ici() } else { e.native.clone() };
        self.max_hz = e.resolutions.iter().flat_map(|r| &r.frequences).copied().max().unwrap_or(e.frequence);
    }
    /// Les champs, remplis avec ce que l'écran fait déjà : il ne reste qu'à changer un nombre.
    fn depart(&mut self, c: &mut Ctx) {
        let Some(e) = c.e.ecran(&self.id).cloned() else { return };
        self.mesurer(&e);
        let (l, h) = couper(&self.maxi).unwrap_or_default();
        for (nom, n) in CHAMPS.into_iter().zip([l, h, e.frequence.min(200) as i32]) {
            c.e.champs.insert(nom, n.to_string());
        }
    }
    /// `souci` : pourquoi la demande d'avant n'a pas marché. Ce qui avait été écrit est gardé.
    fn montrer(&mut self, souci: &str, c: &mut Ctx) {
        let Some(e) = c.e.ecran(&self.id).cloned() else { return }; // débranché entre-temps
        self.mesurer(&e);
        let mut blocs = vec![];
        for (nom, titre) in CHAMPS.into_iter().zip(["Largeur", "Hauteur", "Fréquence en Hz"]) {
            blocs.push(Bloc::Groupe(t(titre)));
            blocs.push(Bloc::Champ(nom, t(titre), 160.0, vec![]));
        }
        if !souci.is_empty() {
            blocs.push(Bloc::Texte(souci.into(), Ton::Alerte));
        }
        if !self.liste.is_empty() {
            blocs.push(Bloc::Groupe(t("Déjà ajoutées")));
            let ligne = |r: &Taille| {
                if cle(*r) == e.ici() {
                    Ligne::nouvelle(dire(*r), t("Utilisée en ce moment : choisis-en une autre avant de l'enlever."))
                } else {
                    Ligne::nouvelle(dire(*r), "").droite(Droite::Bouton(B::simple(t("Enlever"), Action::faire(Page::CarteGraphique, "sm-enlever", json!([r.0, r.1, r.2]))).nom(format!("{} {}", t("Enlever"), dire(*r)))))
                }
            };
            blocs.push(Bloc::Lignes(self.liste.iter().map(ligne).collect()));
        }
        c.fiche(Fiche {
            titre: tf("Résolution sur mesure, %1", &[&self.titre]),
            texte: tf("Jusqu'à %1 et %2 Hz. Le pilote AMD l'ajoute à la liste de Windows, ton image ne change pas encore : tu l'essaieras ensuite 15 secondes.", &[&format_taille(&self.maxi), &self.max_hz]),
            blocs,
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Ajouter"), true, Action::faire(Page::CarteGraphique, "sm-ajouter", Value::Null))],
            ..Default::default()
        });
        c.agir(Action::Saisir(Champ::Libre(CHAMPS[0])));
    }
    fn confirmer(&mut self, c: &mut Ctx) {
        let ecrits = CHAMPS.map(|n| c.e.champ(n).trim().to_string());
        match verifier(&ecrits, &self.maxi, self.max_hz) {
            Err(souci) => self.montrer(&souci, c),
            Ok(x) => {
                c.fermer_fiche();
                // Déjà dans la liste de Windows : rien à demander au pilote.
                if c.e.ecran(&self.id).is_some_and(|e| proposee(e, x).is_some()) {
                    return self.choisir(x, "existe déjà", c);
                }
                self.lancer(x, true, c);
            }
        }
    }
    fn lancer(&mut self, x: Taille, ajout: bool, c: &mut Ctx) {
        if self.demande.is_some() || !c.e.libre() {
            return;
        }
        self.demande = Some((x, ajout));
        c.dire(tf("%1 : le pilote AMD %2 %3...", &[&self.titre, &t(if ajout { "ajoute" } else { "enlève" }), &dire(x)]));
        let (id, edid) = (self.id.clone(), self.edid.clone());
        c.faire("sm-faite", move || changer(&id, &edid, x, ajout));
    }
    /// La résolution est là : elle attend « Appliquer les paramètres », comme n'importe quel choix.
    fn choisir(&self, x: Taille, quoi: &str, c: &mut Ctx) {
        let Some(hz) = c.e.ecran(&self.id).filter(|_| c.e.vue_active()).map(|e| proposee(e, x)) else { return };
        c.e.mettre(Partie::Resolution, &self.id, Some(Valeur::Taille(cle(x))));
        c.e.suivre(&self.id);
        if let Some(hz) = hz {
            c.e.mettre(Partie::Frequence, &self.id, Some(Valeur::Nombre(hz as i64)));
        }
        c.dire(tf("%1 %2. « Appliquer les paramètres » l'essaie 15 secondes.", &[&dire(x), &t(quoi)]));
    }
}

/// NVIDIA et Intel ont leur propre fenêtre pour ça. Une fois créée là-bas, la résolution apparaît d'elle-même dans le menu.
fn ailleurs(e: &Ecran, m: Option<&Materiel>) -> Fiche {
    let logiciel = m.filter(|m| !e.marque.is_empty() && m.marque() == e.marque).and_then(|m| m.logiciel.as_ref());
    let chemin = match e.marque.as_str() {
        "NVIDIA" => "Dans le Panneau de configuration NVIDIA : Affichage, puis « Modifier la résolution », puis « Personnaliser ».",
        "Intel" => "Dans le logiciel graphique d'Intel : Affichage, puis « Résolutions personnalisées ».",
        _ => "",
    };
    let suite = if chemin.is_empty() {
        t("Windows ne dit pas sur quelle carte graphique cet écran est branché : crée la résolution dans le logiciel de ta carte, puis reviens ici.")
    } else {
        tf("Cet écran est branché sur une carte %1, qui a sa propre fenêtre pour ça. %2 Reviens ensuite ici : ta résolution sera dans le menu.", &[&e.marque, &t(chemin)])
    };
    let mut boutons = vec![(t("Fermer"), false, Action::FermerVolet)];
    if let Some((nom, _)) = logiciel {
        boutons.push((tf("Ouvrir %1", &[&t(nom)]), true, Action::faire(Page::CarteGraphique, "logiciel", Value::Null)));
    }
    Fiche { titre: tf("Résolution sur mesure, %1", &[&e.titre]), texte: tf("Opti Monor sait en créer avec les cartes AMD. %1", &[&suite]), boutons, ..Default::default() }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::app::Messager;
    use crate::etat::Etat;
    #[test]
    fn la_norme() {
        // Les valeurs publiées par VESA pour CVT-RB.
        let m = calculer(1920, 1080, 60);
        assert_eq!((m.horloge, m.total_h, m.total_v, m.synchro_v, m.avant_h, m.avant_v, m.synchro_h), (138_500, 2080, 1111, 5, 48, 3, 32));
        let m = calculer(2560, 1440, 60);
        assert_eq!((m.horloge, m.total_h, m.total_v), (241_500, 2720, 1481));
        let m = calculer(1680, 1050, 60);
        assert_eq!((m.horloge, m.total_v, m.synchro_v), (119_000, 1080, 6));
        assert_eq!((calculer(1280, 1024, 60).synchro_v, calculer(1024, 768, 60).synchro_v, calculer(1720, 1080, 144).synchro_v), (7, 4, 10));
        assert_eq!(size_of::<Minutage>(), 68);
    }
    #[test]
    fn ce_qui_est_ecrit() {
        crate::langue::forcer(None);
        let v = |a: &str, b: &str, c: &str| verifier(&[a.into(), b.into(), c.into()], "2560x1440", 500);
        assert_eq!(v("abc", "1080", "60").unwrap_err(), "Écris trois nombres, par exemple 1720, 1080 et 144.");
        assert_eq!(v("1720", "1080", "").unwrap_err(), "Écris trois nombres, par exemple 1720, 1080 et 144.");
        assert_eq!(v("2600", "1080", "60").unwrap_err(), "Ton écran a 2560 × 1440 points : pas plus.");
        assert_eq!(v("640", "480", "60").unwrap_err(), "Au moins 800 × 600, sinon Windows devient inutilisable.");
        assert_eq!(v("1721", "1080", "60").unwrap_err(), "La largeur et la hauteur doivent être des nombres pairs.");
        assert_eq!(v("1720", "1080", "900").unwrap_err(), "La fréquence va de 24 à 500 Hz sur cet écran.");
        assert_eq!(v("1720", "1080", "200"), Ok((1720, 1080, 200)));
    }
    fn ecran(id: &str, marque: &str) -> Ecran {
        let d = |c: &str, f: &[u32]| Definition { cle: c.into(), frequences: f.to_vec() };
        Ecran { id: id.into(), titre: "First screen".into(), marque: marque.into(), largeur: 2560, hauteur: 1440, frequence: 240, frequences: vec![60, 240, 500], resolutions: vec![d("2560x1440", &[60, 240, 500]), d("1920x1080", &[60, 120])], native: "2560x1440".into(), principal: true, ..Default::default() }
    }
    /// Joue une demande, et rend ce qui a été dit et la dernière fiche.
    fn jouer(s: &mut SurMesure, e: &mut Etat, f: impl FnOnce(&mut SurMesure, &mut Ctx)) -> (String, Option<Fiche>) {
        use crate::onglets::Suite;
        let m = Messager::muet();
        let mut c = Ctx::nouveau(e, Page::CarteGraphique, &m);
        f(s, &mut c);
        let (mut dit, mut fiche) = (String::new(), None);
        for x in std::mem::take(&mut c.suites) {
            match x {
                Suite::Dire(x) => dit = x,
                Suite::Fiche(f) => fiche = Some(*f),
                Suite::FermerVolet => fiche = None,
                _ => {}
            }
        }
        (dit, fiche)
    }
    fn souci(f: &Fiche) -> String {
        f.blocs.iter().find_map(|b| if let Bloc::Texte(s, _) = b { Some(s.clone()) } else { None }).unwrap_or_default()
    }
    #[test]
    fn la_petite_fenetre() {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("opti-rust-sans"));
        e.recevoir_ecrans(vec![ecran("P", "AMD"), Ecran { principal: false, x: 2560, ..ecran("S", "NVIDIA") }]);
        let mut s = SurMesure { id: "P".into(), titre: "First screen".into(), edid: "EDIDP".into(), ..Default::default() };
        // Lue : la fenêtre s'ouvre, remplie.
        let f = jouer(&mut s, &mut e, |s, c| assert!(s.recevoir("sm-lue", Box::new(Ok::<_, String>(vec![(1720, 1080, 200), (2560, 1440, 200)])), c).is_none())).1.unwrap();
        assert_eq!((f.titre.as_str(), CHAMPS.map(|n| e.champ(n).to_string())), ("Résolution sur mesure, First screen", ["2560", "1440", "200"].map(String::from)));
        let Some(Bloc::Lignes(v)) = f.blocs.last() else { panic!("les résolutions déjà ajoutées") };
        assert_eq!((v[0].titre.as_str(), v[0].droite.len(), v[1].droite.len()), ("1720 × 1080, 200 Hz", 1, 0), "celle qui sert ne s'enlève pas");
        // Une faute : la raison est dite, ce qui est écrit reste.
        e.champs.insert(CHAMPS[0], "abc".into());
        let f = jouer(&mut s, &mut e, |s, c| assert!(s.agir("entree", &json!(CHAMPS[1]), c))).1.unwrap();
        assert_eq!((souci(&f).as_str(), e.champ(CHAMPS[0])), ("Écris trois nombres, par exemple 1720, 1080 et 144.", "abc"));
        // Déjà proposée par Windows : seulement choisie.
        for (n, x) in CHAMPS.into_iter().zip(["1920", "1080", "120"]) {
            e.champs.insert(n, x.into());
        }
        let (dit, f) = jouer(&mut s, &mut e, |s, c| assert!(s.agir("sm-ajouter", &Value::Null, c)));
        assert_eq!((dit.as_str(), f), ("1920 × 1080, 120 Hz existe déjà. « Appliquer les paramètres » l'essaie 15 secondes.", None));
        assert_eq!((e.valeur(Partie::Resolution, "P"), e.valeur(Partie::Frequence, "P")), (Some(Valeur::Taille("1920x1080".into())), Some(Valeur::Nombre(120))));
        e.oublier();
        // Le pilote refuse : la raison, et une piste.
        s.demande = Some(((1720, 1080, 240), true));
        let (_, f) = jouer(&mut s, &mut e, |s, c| assert!(s.recevoir("sm-faite", Box::new(Err::<(Vec<Ecran>, bool), String>("Le pilote AMD refuse.".into())), c).is_none()));
        assert_eq!(souci(&f.unwrap()), "Le pilote AMD refuse. Essaie une fréquence plus basse : le pilote AMD s'arrête parfois à 200 Hz.");
        // Windows ne suit pas : c'est dit, et rien n'attend.
        s.demande = Some(((1600, 1024, 60), true));
        let tel = e.ecrans.clone();
        let (dit, _) = jouer(&mut s, &mut e, |s, c| assert!(s.recevoir("sm-faite", Box::new(Ok::<_, String>((tel, false))), c).is_none()));
        assert!(dit.starts_with("1600 × 1024, 60 Hz est dans le pilote, mais Windows ne la propose pas encore.") && e.attente.is_empty(), "{dit}");
        // Un autre écran, sur une autre carte : où aller.
        let f = jouer(&mut s, &mut e, |s, c| assert!(s.agir("sm-ouvrir", &json!("S"), c))).1.unwrap();
        assert!(f.titre == "Résolution sur mesure, Second screen" || f.titre.starts_with("Résolution sur mesure, "));
        assert!(f.texte.contains("carte NVIDIA") && f.texte.contains("Personnaliser") && f.boutons.len() == 1);
    }
}
