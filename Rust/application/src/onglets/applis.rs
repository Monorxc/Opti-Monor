//! Onglet Applis, en six vues : désinstaller, l'accélération matérielle, les overlays, ce qui utilise la carte graphique en direct, ce qui se lance avec Windows, et les services.
//! Même contenu qu'Applis.ps1. Le catalogue des programmes est dans `programmes.rs` : d'autres onglets s'en servent aussi.
use super::*;
use crate::choix::Bilan;
use crate::moteur::{self, Lu, Reglages};
use crate::programmes::{self, Catalogue, Demande, Genre as Quel};
use direct::{taille, tableau, Direct, Rangee, MO};
use std::collections::HashMap;
use std::sync::Arc;

mod demarrage;
pub mod desinstaller;
mod direct;
pub mod entrees;
mod graphique;
pub mod services;

pub const TEXTES: &[(&str, &str)] = desinstaller::TEXTES;
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("applis-demarrage", |v, d, _| entrees::regler_admin(v, d)), ("applis-services", |v, d, _| services::regler_admin(v, d)), (desinstaller::ADMIN, |v, d, _| desinstaller::regler_admin(v, d))];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Vue {
    #[default]
    Acceleration,
    Overlays,
    Direct,
    Demarrage,
    Services,
    Desinstaller,
}
const VUES: [(Vue, &str); 6] = [(Vue::Acceleration, "Accélération matérielle"), (Vue::Overlays, "Overlays"), (Vue::Direct, "En direct"), (Vue::Demarrage, "Au démarrage"), (Vue::Services, "Services"), (Vue::Desinstaller, "Désinstaller")];
/// Les titres de la recherche qui emmènent à une vue entière (Recherche.psd1).
const TITRES: [(Vue, &str); 6] = [(Vue::Acceleration, "Accélération matérielle des applis"), (Vue::Overlays, "Overlays"), (Vue::Direct, "Ce qui utilise la carte graphique"), (Vue::Services, "Services de Windows et des logiciels"), (Vue::Demarrage, "Programmes et services au démarrage de Windows"), (Vue::Desinstaller, desinstaller::TITRE)];

/// Ce qu'on sait des programmes de ce PC.
struct Connus {
    numero: u64,
    catalogue: Arc<Catalogue>,
    /// Dans l'ordre des genres.
    etats: [HashMap<String, Lu>; 3],
    ouverts: Vec<String>,
    /// Lus seulement si un de ces programmes en dépend.
    reglages: Option<Reglages>,
}
impl Connus {
    /// À part.
    fn lire(d: &Dossier, numero: u64, moteur: Option<Arc<moteur::Catalogue>>) -> Connus {
        let catalogue = Arc::new(programmes::catalogue(d));
        let reglages = catalogue.du_moteur().then(|| moteur::lire(d, moteur));
        let vide = Reglages::default();
        let etats = Quel::TOUS.map(|g| catalogue.etats(g, reglages.as_ref().unwrap_or(&vide)));
        Connus { numero, ouverts: catalogue.ouverts(), etats, catalogue, reglages }
    }
}

/// Un réglage de vie privée d'une appli, montré par Confidentialité.
pub struct ViePrivee {
    pub nom: String,
    /// `None` : à vérifier dans l'appli.
    pub lu: Option<Lu>,
    /// Son interrupteur ou son bouton est servi ici, même quand un autre onglet est affiché.
    pub ligne: Ligne,
}
/// Ce que cet onglet laisse aux autres, dans l'état commun.
struct Partage(Arc<Catalogue>, HashMap<String, Lu>);
/// Ceux des programmes de ce PC ; vide tant que rien n'est lu. Pour les relire : « voir-relire » demandé à la page Applis.
#[allow(dead_code)]
pub fn vie_privee(e: &Etat) -> Vec<ViePrivee> {
    let (Some(Partage(c, etats)), g) = (e.lu::<Partage>(), Quel::Confidentialite) else { return vec![] };
    let un = |p: &Arc<programmes::Programme>| {
        let lu = p.reglage(g)?.se_change().then(|| etats.get(&p.id).copied().unwrap_or(Lu::Inconnu));
        let mut ligne = programmes::ligne(p, g, lu, Page::Applis)?;
        ligne.inactif |= !libre(e);
        Some(ViePrivee { nom: t(&p.nom), lu, ligne })
    };
    c.du(g).iter().filter_map(un).collect()
}

/// Un interrupteur touché : ce qui a été fait, et l'état d'après. `None` : le programme est ouvert, il faut demander.
type Change = Option<(Fait, Connus)>;
enum Fait {
    Dit(String),
    /// Un réglage de Windows, et ceux qui attendent maintenant un redémarrage.
    Moteur(moteur::Fait, String),
}
impl Fait {
    fn dire(&self) -> (String, Option<Fiche>) {
        match self {
            Fait::Dit(s) => (s.clone(), None),
            Fait::Moteur(f, redemarrer) => Bilan { demandes: 1, faits: f.reussis().len(), gardes: 0, lignes: &f.lignes(), effets: &f.effets, profil: "", redemarrer }.dire(),
        }
    }
}

#[derive(Default)]
pub struct Ici {
    vue: Vue,
    connus: Option<Connus>,
    numero: u64,
    /// L'interrupteur qu'on vient de toucher : il montre déjà ce qui est demandé.
    demande: Option<Demande>,
    direct: Direct,
    /// La lecture tourne, une fois par seconde.
    en_direct: bool,
    /// Une lecture est partie, elle n'est pas revenue.
    lecture: bool,
    pause: bool,
    releves: u32,
    /// Pourquoi il n'y a pas de lecture en direct.
    souci: String,
    demarrage: demarrage::Vue,
    services: services::Vue,
    desinstaller: desinstaller::Vue,
}

fn demander(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(Page::Applis, quoi, v)
}
/// Les commandes répondent. Un changement d'une seconde, sans phrase à lire, ne fait pas pâlir la page.
fn libre(e: &Etat) -> bool {
    e.essai.is_none() && (!e.occupe || e.phrase_occupe.is_empty())
}
/// Une phrase qui résume la vue, et un bouton à sa droite.
fn resume(texte: String, bouton: Option<(String, Action)>, libre: bool) -> Bloc {
    Bloc::dessin(move |p, x, y, l| {
        let c = p.t.texte;
        let Some((s, a)) = &bouton else { return y + p.para(&texte, x + 2.0, y, l - 4.0, 14.0, GRAS, c, Align::Left) };
        let lb = p.large(s, 14.0, NORMAL).ceil() + 30.0;
        // Fenêtre étroite : le bouton passe dessous.
        let dessous = l - lb < 240.0;
        let lt = if dessous { l - 4.0 } else { l - lb - 24.0 };
        let ht = p.haut(&texte, 14.0, GRAS, lt);
        let h = if dessous { ht + 44.0 } else { ht.max(34.0) };
        p.para(&texte, x + 2.0, if dessous { y } else { y + (h - ht) / 2.0 }, lt, 14.0, GRAS, c, Align::Left);
        let force = p.force;
        p.force = if libre { force } else { 0.45 };
        p.bouton(rect(if dessous { x } else { x + l - lb }, if dessous { y + ht + 10.0 } else { y + (h - 34.0) / 2.0 }, lb, 34.0), s, None, Bouton::Simple, 14.0, a.clone());
        p.force = force;
        y + h
    })
}

impl Ici {
    fn etat(&self, g: Quel, id: &str) -> Option<Lu> {
        self.connus.as_ref()?.etats.get(g as usize)?.get(id).copied()
    }
    /// Celui que montre l'interrupteur.
    fn montre(&self, g: Quel, id: &str) -> Option<Lu> {
        match &self.demande {
            Some(d) if d.genre == g && d.programme.id == id => Some(if d.actif { Lu::Active } else { Lu::Desactive }),
            _ => self.etat(g, id),
        }
    }
    /// Un vieux relevé ne compte plus.
    fn groupes(&self) -> &[direct::Groupe] {
        if self.en_direct { &self.direct.groupes } else { &[] }
    }
    fn ouvert(&self, id: &str) -> bool {
        self.connus.as_ref().is_some_and(|c| c.ouverts.iter().any(|o| o == id))
    }

    /// Les lignes des deux premières vues.
    fn lignes(&self, g: Quel, libre: bool) -> Vec<(String, Ligne)> {
        let Some(c) = &self.connus else { return vec![] };
        let une = |p: &Arc<programmes::Programme>| {
            let mut l = programmes::ligne(p, g, self.montre(g, &p.id), Page::Applis)?;
            l.inactif |= !libre;
            Some((p.id.clone(), l))
        };
        c.catalogue.du(g).iter().filter_map(une).collect()
    }
    fn acceleration(&self, libre: bool) -> Vec<Partie> {
        let intro = Bloc::Texte(t("Avec l'accélération matérielle, une appli se sert de la carte graphique. La couper dans celles qui restent ouvertes pendant que tu joues laisse un peu plus de carte graphique au jeu. Si l'appli est ouverte, Opti Monor te demande avant de la fermer et de la rouvrir."), Ton::Discret);
        let Some(c) = &self.connus else { return vec![Partie::nouvelle("", vec![intro, Bloc::Texte(t("Lecture en cours..."), Ton::Texte)])] };
        let presence = |id: &str| {
            let memoire = self.groupes().iter().find(|g| g.de(id) && g.genre == Quel::Acceleration).map_or(0.0, |g| g.memoire);
            if !self.ouvert(id) { t("Fermé") } else if memoire >= MO { tf("%1 de mémoire vidéo", &[&taille(memoire)]) } else { t("Ouvert") }
        };
        let v: Vec<Ligne> = self.lignes(Quel::Acceleration, libre).into_iter().map(|(id, l)| l.note(presence(&id), Ton::Discret)).collect();
        let ici = if v.is_empty() { Bloc::Texte(t("Aucune appli connue avec ce réglage sur ce PC."), Ton::Texte) } else { Bloc::Lignes(v) };
        // Les autres applis vues sur la carte graphique : pas d'interrupteur possible, mais on les montre.
        let connue = |g: &direct::Groupe| g.programme.as_ref().is_some_and(|p| c.catalogue.trouver(&p.id).is_some_and(|p| p.reglage(Quel::Acceleration).is_some()));
        let autres = self.groupes().iter().filter(|g| !g.windows && g.genre != Quel::Overlay && !connue(g) && !g.a_nous() && g.memoire >= MO);
        let autres: Vec<Ligne> = autres.map(|g| Ligne::nouvelle(g.nom.clone(), t("Pas de réglage d'accélération connu pour cette appli.")).droite(Droite::Etat(taille(g.memoire), Ton::Texte))).collect();
        vec![Partie::nouvelle("", vec![intro, ici]), Partie::lignes(t("Aussi vues sur ta carte graphique"), autres)]
    }
    fn overlays(&self, libre: bool) -> Vec<Partie> {
        let intro = Bloc::Texte(t("Un overlay, c'est ce qu'un logiciel affiche par-dessus ton jeu : amis, discussion, FPS. Coupe ceux dont tu ne te sers pas. Le changement compte à partir du prochain lancement du jeu."), Ton::Discret);
        let Some(c) = &self.connus else { return vec![Partie::nouvelle("", vec![intro, Bloc::Texte(t("Lecture en cours..."), Ton::Texte)])] };
        let (mut marche, mut autres) = (vec![], vec![]);
        for (id, l) in self.lignes(Quel::Overlay, libre) {
            // En marche s'il est affiché, ou si son programme est ouvert sans qu'il soit coupé : il se montrera dans le jeu.
            let (ouvert, lu) = (self.ouvert(&id), self.etat(Quel::Overlay, &id));
            let visible = self.groupes().iter().any(|g| g.dessus && g.de(&id));
            let en_marche = visible || (ouvert && !matches!(lu, Some(Lu::Desactive | Lu::Absent)));
            let (note, ton) = match () {
                _ if visible => ("Affiché en ce moment", Ton::Accent),
                _ if !ouvert => ("Fermé", Ton::Discret),
                _ if en_marche && lu.is_some() => ("Prêt pour ton prochain jeu", Ton::Discret),
                _ => ("Ouvert", Ton::Discret),
            };
            if en_marche { &mut marche } else { &mut autres }.push(l.note(t(note), ton));
        }
        // Et ce qui s'affiche par-dessus le reste sans être dans le catalogue.
        let connu = |g: &direct::Groupe| g.programme.as_ref().is_some_and(|p| c.catalogue.trouver(&p.id).is_some_and(|p| p.reglage(Quel::Overlay).is_some()));
        let aucun = marche.is_empty() && autres.is_empty();
        let inconnus = self.groupes().iter().filter(|g| g.dessus && g.genre != Quel::Overlay && !connu(g) && !g.a_nous());
        marche.extend(inconnus.map(|g| Ligne::nouvelle(g.nom.clone(), t("Pas de réglage connu : ça se coupe dans l'appli elle-même.")).note(t("Affiché en ce moment"), Ton::Accent)));
        let haut = if marche.is_empty() { Bloc::Texte(t("Aucun overlay en marche."), Ton::Discret) } else { Bloc::Lignes(marche) };
        let mut v = vec![Partie::nouvelle("", vec![intro]), Partie::nouvelle(t("En marche en ce moment"), vec![haut]), Partie::lignes(t("Coupés ou fermés"), autres)];
        if aucun {
            v.push(Partie::nouvelle("", vec![Bloc::Texte(t("Aucun autre overlay connu sur ce PC."), Ton::Texte)]));
        }
        v
    }
    fn direct(&self, e: &Etat, libre: bool) -> Vec<Partie> {
        let intro = Bloc::Texte(t("Tout ce qui utilise la carte graphique en ce moment, comme le « GPU Engine » de DXVA Checker. Laisse cette fenêtre ouverte sur un autre écran pendant que tu joues : les overlays en marche y sont signalés. Sans interrupteur, l'appli n'a pas de réglage connu."), Ton::Discret);
        let dit = if !self.souci.is_empty() { self.souci.clone() } else if self.direct.lu { self.direct.resume() } else { t("Lecture en cours...") };
        let bouton = (t(if self.pause { "Reprendre" } else { "Mettre en pause" }), demander("voir-pause", Value::Null));
        let mut v = vec![Partie::nouvelle("", vec![intro, resume(dit, Some(bouton), true)])];
        let rangees = |windows: bool| -> Vec<Rangee> { self.direct.groupes.iter().filter(|g| g.windows == windows).map(|g| Rangee { groupe: g.clone(), bascule: self.bascule(g, libre) }).collect() };
        let cherche = !mots_cherches(&e.filtre).is_empty();
        let bloc = |v: Vec<Rangee>, entete| if cherche { Bloc::Lignes(v.iter().map(Rangee::ligne).collect()) } else { tableau(v, entete) };
        if self.direct.lu {
            v[0].blocs.push(bloc(rangees(false), true));
            let w = rangees(true);
            if !w.is_empty() {
                v.push(Partie::nouvelle(t("Windows (rien à couper ici)"), vec![bloc(w, false)]));
            }
        }
        v
    }
    fn bascule(&self, g: &direct::Groupe, libre: bool) -> Option<(Droite, bool)> {
        let p = g.programme.as_ref().filter(|p| p.reglage(g.genre).is_some_and(|r| r.se_change()))?;
        let etat = self.montre(g.genre, &p.id)?;
        let nom = if g.genre == Quel::Overlay { g.nom.clone() } else { tf("Accélération matérielle de %1", &[&g.nom]) };
        let Droite::Bascule(oui, _, a) = programmes::bascule(p, g.genre, etat, Page::Applis) else { return None };
        Some((Droite::Bascule(oui, nom, a), libre && matches!(etat, Lu::Active | Lu::Desactive | Lu::Partiel)))
    }

    /// Relit les réglages des programmes, et lesquels sont ouverts.
    fn relire(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.numero += 1;
        let (n, m) = (self.numero, c.e.lu::<Reglages>().map(|r| r.catalogue.clone()));
        c.faire("applis", move || Connus::lire(&d, n, m));
    }
    fn garder(&mut self, c: Connus, e: &mut Etat) {
        // Une lecture plus ancienne que celle qui est montrée ne dit plus vrai.
        if self.connus.as_ref().is_some_and(|a| a.numero > c.numero) {
            return;
        }
        let mut c = c;
        if let Some(r) = c.reglages.take().filter(|_| !e.occupe) {
            e.poser(r);
        }
        self.connus = Some(c);
        self.partager(e);
    }
    /// Pour Confidentialité : ce que ses interrupteurs doivent montrer.
    fn partager(&self, e: &mut Etat) {
        let Some(c) = &self.connus else { return };
        let g = Quel::Confidentialite;
        let etats = c.etats[g as usize].keys().filter_map(|id| Some((id.clone(), self.montre(g, id)?))).collect();
        e.poser(Partage(c.catalogue.clone(), etats));
    }
    /// Lance ou arrête la lecture en direct, selon la vue.
    fn suivre(&mut self, c: &mut Ctx) {
        let oui = c.e.page == Page::Applis && match self.vue {
            Vue::Acceleration | Vue::Overlays => true,
            Vue::Direct => !self.pause,
            _ => false,
        };
        if oui && !self.en_direct && !reduite() {
            (self.en_direct, self.lecture, self.souci) = (true, false, String::new());
            self.seconde(c);
        } else if !oui && self.en_direct {
            self.en_direct = false;
            c.faire("", graphique::arreter);
        }
    }
    fn voir(&mut self, v: Vue, c: &mut Ctx) {
        self.vue = v;
        match v {
            Vue::Demarrage => self.demarrage.relire(c),
            Vue::Services => self.services.relire(c),
            Vue::Desinstaller => self.desinstaller.relire(c),
            _ => {}
        }
        self.suivre(c);
    }

    /// `fermer` : la personne a dit oui.
    fn changer(&mut self, d: Demande, fermer: bool, c: &mut Ctx) {
        let Some(dossier) = c.dossier() else { return };
        c.occuper(&if fermer { d.attente() } else { String::new() });
        self.numero += 1;
        let (n, r) = (self.numero, c.e.lu::<Reglages>().cloned());
        self.demande = Some(d.clone());
        self.partager(c.e);
        c.faire_suivi("programme", move |s| -> Change {
            // Un réglage de Windows : le même que dans l'onglet Réglages.
            if let (Some(m), Some(r)) = (d.du_moteur(), &r) {
                let f = moteur::changer(&dossier, r, &[m], &mut |x| s.dire(crate::app::Phrase(x)));
                let redemarrer = f.lus.noms(f.lus.redemarrer.iter().filter(|i| !r.redemarrer.contains(*i)).cloned());
                return Some((Fait::Moteur(f, redemarrer), Connus::lire(&dossier, n, Some(r.catalogue.clone()))));
            }
            Some((Fait::Dit(d.faire(fermer)?), Connus::lire(&dossier, n, None)))
        });
    }
}

impl Onglet for Ici {
    /// La recherche trouve les programmes sans que l'onglet ait été ouvert.
    fn demarrer(&mut self, c: &mut Ctx) {
        self.relire(c);
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.relire(c);
        self.voir(self.vue, c);
    }
    fn page(&self, e: &Etat) -> Contenu {
        let libre = libre(e);
        let piste = VUES.iter().enumerate().map(|(i, (v, nom))| Choix::nouveau(t(nom), *v == self.vue, demander("voir-vue", i as u64))).collect();
        let mut parties = vec![Partie::nouvelle("", vec![Bloc::Piste(String::new(), piste)])];
        parties.extend(match self.vue {
            Vue::Acceleration => self.acceleration(libre),
            Vue::Overlays => self.overlays(libre),
            Vue::Direct => self.direct(e, libre),
            Vue::Demarrage => self.demarrage.parties(e),
            Vue::Services => self.services.parties(e),
            Vue::Desinstaller => self.desinstaller.parties(e),
        });
        Contenu { filtre: true, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "voir-vue" => {
                let vue = VUES[(v.as_u64().unwrap_or(0) as usize).min(VUES.len() - 1)].0;
                if vue != self.vue {
                    self.voir(vue, c);
                    // La même page : retour en haut.
                    c.aller(Page::Applis);
                }
            }
            "voir-relire" => self.relire(c),
            "voir-pause" => {
                self.pause = !self.pause;
                self.suivre(c);
            }
            "programme" => {
                let d = self.connus.as_ref().and_then(|k| Demande::de(&k.catalogue, v, |g, id| self.etat(g, id)));
                if let Some(d) = d {
                    self.changer(d, false, c);
                }
            }
            "programme-fermer" => {
                c.fermer_fiche();
                let d = self.connus.as_ref().and_then(|k| Demande::de(&k.catalogue, v, |g, id| self.etat(g, id)));
                if let Some(d) = d {
                    self.changer(d, true, c);
                }
            }
            "programme-ouvrir" => {
                if let Some((_, cible)) = self.connus.as_ref().and_then(|k| programmes::a_ouvrir(&k.catalogue, v)) {
                    c.faire("programme-ouvert", move || programmes::lancer(&cible, "", ""));
                }
            }
            "demarrage" | "lancer" | "pourquoi" | "arreter" | "voir-installees" => self.demarrage.agir(quoi, v, c),
            _ if quoi.starts_with("d-") || quoi.starts_with("voir-d-") => self.desinstaller.agir(quoi, v, c),
            _ => self.services.agir(quoi, v, c),
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "applis" => {
                if let Some(k) = prendre::<Connus>(r) {
                    self.garder(k, c.e);
                }
            }
            "programme" => {
                c.liberer();
                let (Some(fin), Some(d)) = (prendre::<Change>(r), self.demande.take()) else { return };
                match fin {
                    Some((fait, k)) => {
                        self.garder(k, c.e);
                        let (dit, fiche) = fait.dire();
                        c.dire(dit);
                        if let Some(f) = fiche {
                            c.fiche(f);
                        }
                    }
                    None => {
                        self.partager(c.e);
                        c.fiche(d.question(demander("programme-fermer", serde_json::json!([d.programme.id, d.genre.cle(), d.actif]))))
                    }
                }
            }
            "programme-ouvert" => {
                if let Some(Err(_)) = prendre::<Rendu<()>>(r) {
                    c.dire(t("Ce programme n'a pas pu être ouvert."));
                }
            }
            "releve" => {
                self.lecture = false;
                let (Some((r, ouverts)), Some(k)) = (prendre::<(Rendu<graphique::Releve>, Option<Vec<String>>)>(r), self.connus.as_mut()) else { return };
                if let Some(o) = ouverts {
                    k.ouverts = o;
                }
                match r {
                    Ok(r) if self.en_direct => self.direct.recevoir(r, &k.catalogue),
                    Ok(_) => {}
                    Err(e) => {
                        (self.en_direct, self.souci) = (false, e);
                        self.direct.vider();
                    }
                }
            }
            "arrete" => {
                c.liberer();
                if let Some(s) = prendre::<String>(r) {
                    c.dire(s);
                }
                self.voir(self.vue, c);
            }
            "demarrage" | "demarrage-admin" => self.demarrage.recevoir(quoi, r, c),
            _ if quoi.trim_start_matches('+').starts_with("desinstaller") => self.desinstaller.recevoir(quoi, r, c),
            _ => self.services.recevoir(quoi, r, c),
        }
    }
    fn vivant(&self) -> bool {
        self.en_direct
    }
    fn seconde(&mut self, c: &mut Ctx) {
        if c.e.page != Page::Applis || reduite() {
            // Reprend au retour de la fenêtre, avec `ouvrir`.
            self.en_direct = false;
            return c.faire("", graphique::arreter);
        }
        if self.lecture {
            return;
        }
        self.lecture = true;
        self.releves += 1;
        let k = self.connus.as_ref().map(|k| k.catalogue.clone()).filter(|_| self.releves % 5 == 0);
        c.faire("releve", move || (graphique::lire(), k.map(|k| k.ouverts())));
    }
    /// Les choix de la vue « Services » attendent en bas.
    fn pied(&self, e: &Etat) -> Option<Pied> {
        match self.vue {
            Vue::Services => self.services.pied(e.libre()),
            Vue::Desinstaller => self.desinstaller.pied(e.libre()),
            _ => None,
        }
    }
    fn index(&self, e: &Etat) -> Vec<Partie> {
        let mut v = vec![];
        for (vue, nom) in VUES {
            let lignes: Vec<Ligne> = match vue {
                Vue::Acceleration => self.lignes(Quel::Acceleration, true).into_iter().map(|x| x.1).collect(),
                Vue::Overlays => self.lignes(Quel::Overlay, true).into_iter().map(|x| x.1).collect(),
                Vue::Direct => vec![],
                Vue::Demarrage => en_lignes(self.demarrage.parties(e)),
                Vue::Services => en_lignes(self.services.parties(e)),
                Vue::Desinstaller => self.desinstaller.index(),
            };
            v.push(Partie::lignes(t(nom), lignes));
        }
        v
    }
    fn montrer(&mut self, titre: &str, c: &mut Ctx) {
        let ecrite = TITRES.iter().find(|x| t(x.1) == titre).map(|x| x.0);
        let ici = |p: &Partie| p.blocs.iter().any(|b| matches!(b, Bloc::Lignes(v) if v.iter().any(|l| l.titre == titre)));
        let vue = ecrite.or_else(|| self.index(c.e).iter().position(ici).map(|n| VUES[n].0));
        if let Some(v) = vue.filter(|v| *v != self.vue) {
            self.voir(v, c);
        }
    }
}
fn en_lignes(v: Vec<Partie>) -> Vec<Ligne> {
    v.into_iter().flat_map(|p| p.blocs).filter_map(|b| if let Bloc::Lignes(l) = b { Some(l) } else { None }).flatten().collect()
}
