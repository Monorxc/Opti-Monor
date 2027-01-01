//! Mises à jour : ce qui est à mettre à jour, ce qui est à jour, puis ce que l'application ne peut pas vérifier.
//! Rien ne s'installe en silence ni sans un clic. C'est d'ici que part toute recherche et toute installation : les onglets Outils et Nettoyage le demandent par `Action::faire(Page::Maj, ...)`, et lisent où ça en est dans `Commun`.
use super::*;
use crate::bios::{self, Fixe};
use crate::choix::Ligne as LigneFiche;
use crate::donnees::*;
use crate::langue::lire;
use crate::maj::{dater, jours, EtatMaj, EtatOutil, Genre, Lu, Section, Suivi as Logiciel};
use crate::moteur::{Lu as Regle, Reglages};
use crate::spotify::{self, Cas, EtatSpotify};
use crate::{devant, pc, remplacer, revo, visual, winget};
use serde_json::json;
use std::collections::VecDeque;
use std::time::{Duration, Instant};

pub const TEXTES: &[(&str, &str)] = &[
    ("Ne plus attendre", "Stop waiting"),
    ("%1 : Opti Monor ne l'attend plus. Si son installation est encore ouverte, finis-la ou ferme-la avant d'en lancer une autre.", "%1: Opti Monor no longer waits for it. If its installation is still open, finish it or close it before starting another one."),
    ("la page", "the page"),
    ("les paramètres de Windows", "Windows Settings"),
    ("Ce travail s'est arrêté avant la fin.", "This work stopped before the end."),
    ("la réponse du site est illisible", "the website's answer cannot be read"),
    ("l'archive est illisible", "the archive cannot be read"),
    ("choco.exe est introuvable", "choco.exe cannot be found"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("chocolatey-spicetify", spotify::chocolatey)];

pub const RAFRAICHIR: char = '\u{E72C}';
const OEIL_BARRE: char = '\u{ED1A}';
const EN_COURS: &str = "winget le télécharge chez l'éditeur. Son installation va s'ouvrir.";
/// Le PC n'était pas encore connecté (Wi-Fi lent au démarrage) : la recherche d'ouverture se refait trois fois, puis attend la prochaine ouverture.
const REPRISES: u32 = 3;
const ENTRE_REPRISES: Duration = Duration::from_secs(180);

// ------------------------------------------------- Ce que partagent les onglets ------

/// Ce qui est recherché : une seule ligne, ou tout (`cle` vide). `source` : ce que `sites.rs` doit relire.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Demande {
    pub cle: String,
    pub nom: String,
    pub source: String,
    /// La recherche d'ouverture : elle ne dit rien.
    auto: bool,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TravailSpotify {
    pub retour: bool,
    pub texte: String,
    pid: u32,
}
/// Une ligne de « Tout mettre à jour ? ».
#[derive(Clone, Debug, PartialEq)]
struct AFaire {
    cle: String,
    nom: String,
    genre: Genre,
    id: String,
    page: String,
    avant: String,
    apres: String,
    coche: bool,
    bloque: bool,
    note: String,
}
/// « Tout mettre à jour » : une mise à jour après l'autre.
#[derive(Debug, Default)]
pub struct File {
    reste: VecDeque<AFaire>,
    en: Option<AFaire>,
    rang: usize,
    total: usize,
    faits: Vec<(bool, LigneFiche, String)>,
    opti_monor: bool,
    arret: bool,
}
/// Où en est tout ce qui peut être mis à jour. Posé dans `Etat` par cet onglet, lu aussi par Outils et Nettoyage.
#[derive(Default)]
pub struct Commun {
    pub lu: Lu,
    pret: bool,
    /// Dans l'ordre de l'onglet.
    suivis: Vec<Logiciel>,
    /// Dans l'ordre du catalogue.
    pub outils: Vec<EtatOutil>,
    pub spicetify: EtatSpotify,
    pub recherche: Option<Demande>,
    /// Une seule installation à la fois : sa clé et son nom.
    pub installation: Option<(String, String)>,
    /// « Ne plus attendre » : l'installateur d'un éditeur peut rester figé.
    laisser: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// Le programme d'installation de Revo arrive : reçu, total.
    pub reception: Option<(String, u64, u64)>,
    pub spotify: Option<TravailSpotify>,
    pub file: Option<File>,
    fixe: Fixe,
}
impl Commun {
    pub fn pret(&self) -> bool {
        self.pret
    }
    fn refaire(&mut self) -> crate::maj::Maj {
        self.suivis = self.lu.suivis();
        self.outils = crate::inventaire::outils(&self.lu.catalogue).into_iter().map(|o| self.lu.etat_outil(o)).collect();
        self.spicetify = self.lu.etat_spotify();
        self.lu.resume(&self.suivis)
    }
    fn disponibles(&self) -> impl Iterator<Item = &Logiciel> {
        self.suivis.iter().filter(|s| s.section == Section::Dispo)
    }
    /// Une recherche concerne cette ligne en ce moment. `loin` : rien à chercher pour elle, son site refuse d'être lu.
    pub fn cherche(&self, cle: &str, loin: bool) -> bool {
        self.recherche.as_ref().is_some_and(|r| if r.cle.is_empty() { !loin } else { r.cle == cle })
    }
    pub fn libre(&self) -> bool {
        self.installation.is_none()
    }

    // Les mêmes boutons servent dans plusieurs onglets.

    /// La petite flèche ronde : chercher pour cette ligne seule. winget répond pour tous les logiciels à la fois, presque aussi vite que pour un seul.
    pub fn fleche(&self, cle: &str, nom: &str, source: &str) -> B {
        let aide = tf("Rechercher une mise à jour de %1", &[&nom]);
        B::simple(String::new(), faire("une", json!({ "cle": cle, "nom": nom, "source": source }))).icone(RAFRAICHIR).nom(aide.clone()).aide(aide).si(self.recherche.is_none())
    }
    pub fn bouton_winget(&self, cle: &str, nom: &str, id: &str, nouveau: bool) -> B {
        B::simple(t(if nouveau { "Installer" } else { "Mettre à jour" }), faire("winget", json!({ "cle": cle, "nom": nom, "id": id, "nouveau": nouveau }))).si(self.libre())
    }
    /// Deux chemins pour Revo : si l'un ne marche pas, il reste l'autre. `conseille` : le deuxième est mis en avant.
    pub fn boutons_revo(&self, conseille: bool) -> Vec<B> {
        let e = self.lu.etat("Revo");
        if !e.ici.is_empty() && !e.nouveau {
            return vec![];
        }
        let texte = t(if e.ici.is_empty() { "Installer" } else { "Mettre à jour" });
        let b = if conseille { B::plein(texte, faire("revo", e.derniere)) } else { B::simple(texte, faire("revo", e.derniere)) };
        vec![B::simple(t("Télécharger sur le site"), faire("voir-revo", Value::Null)), b.si(self.reception.is_none())]
    }
    /// Où en est Revo.
    pub fn phrase_revo(&self) -> String {
        self.lu.etat("Revo").phrase(self.cherche("Revo", false))
    }
    /// « Téléchargement : Revo Uninstaller 2.7.5, 12 Mo sur 19 Mo... » ; vide : rien n'arrive.
    pub fn phrase_reception(&self) -> String {
        let Some((nom, recu, total)) = &self.reception else { return String::new() };
        tf("Téléchargement : %1, %2%3...", &[nom, &pc::taille(*recu), &if *total > 0 { tf(" sur %1", &[&pc::taille(*total)]) } else { String::new() }])
    }
    /// Pour l'onglet Nettoyage : la ligne entière de Revo.
    pub fn ligne_revo(&self) -> Ligne {
        let mut l = Ligne::nouvelle("Revo Uninstaller", self.phrase_revo()).note(self.phrase_reception(), Ton::Accent);
        let e = self.lu.etat("Revo");
        if !e.ici.is_empty() {
            l = l.bouton(self.fleche("Revo", "Revo Uninstaller", "Revo"));
        }
        for b in self.boutons_revo(true) {
            l = l.bouton(b);
        }
        if self.lu.revo.is_some() {
            let a = faire("voir-ouvrir-revo", Value::Null);
            l = l.bouton(if e.nouveau { B::simple(t("Ouvrir Revo"), a) } else { B::plein(t("Ouvrir Revo"), a) });
        }
        l
    }
    /// Dans l'onglet Outils.
    pub fn phrase_spotify(&self) -> String {
        match &self.spotify {
            Some(x) => format!("{}...", x.texte),
            None => self.spicetify.phrase(),
        }
    }
    /// Ici : la même chose, avec le résultat de la recherche.
    fn phrase_maj_spotify(&self) -> String {
        let e = &self.spicetify;
        let s = self.phrase_spotify();
        if self.spotify.is_some() {
            s
        } else if self.cherche("Spicetify", false) {
            tf("%1. Recherche en cours...", &[&e.ici])
        } else if e.nouveau {
            s
        } else if !e.derniere.is_empty() {
            tf("%1, à jour.", &[&s.trim_end_matches('.')])
        } else if !e.erreur.is_empty() {
            tf("%1 Recherche impossible : %2.", &[&s, &e.erreur])
        } else {
            tf("%1 Pas encore vérifié.", &[&s])
        }
    }
    /// `maj` : seulement ce qui met à jour.
    pub fn boutons_spotify(&self, maj: bool) -> Vec<B> {
        let e = &self.spicetify;
        let mut v = vec![];
        let libre = self.spotify.is_none() && self.libre();
        if !maj {
            match e.cas {
                Cas::Absent => v.push(B::simple(t("Site"), faire("voir-page", "https://spicetify.app/"))),
                Cas::Store => v.push(B::simple(t("Désinstaller des applis"), faire("voir-applis", Value::Null)).si(libre)),
                Cas::Pret | Cas::Incomplet if e.modifie => v.push(B::simple(t("Revenir au Spotify normal"), faire("voir-spotify", true)).si(libre)),
                _ => {}
            }
        }
        let texte = match e.cas {
            Cas::Absent => "Installer",
            Cas::Parti | Cas::Normal => "Remettre",
            Cas::Incomplet => "Finir l'installation",
            Cas::Pret if e.nouveau => "Mettre à jour",
            _ => "",
        };
        if !texte.is_empty() && (!maj || e.nouveau) {
            v.push(B::simple(t(texte), faire("voir-spotify", false)).si(libre));
        }
        v
    }

    // ------------------------------------------------------------ Les lignes ------

    fn phrase(&self, s: &Logiciel) -> String {
        s.etat.phrase(self.cherche(&s.cle, s.etat.site && !s.cherche))
    }
    fn ligne(&self, s: &Logiciel, regles: Option<&Reglages>) -> Ligne {
        let web = |texte: &str, adresse: &str| B::simple(t(texte), faire("voir-page", adresse));
        let e = &s.etat;
        let mut l = Ligne::nouvelle(crate::langue::lire(&s.nom), self.phrase(s));
        let mut v = vec![];
        // La carte mère et la version de Windows arrivent un instant après.
        if matches!(s.genre, Genre::Bios | Genre::Windows) && self.fixe == Fixe::default() {
            l.detail.clear();
            return l;
        }
        match s.genre {
            Genre::OptiMonor => {
                v.push(self.fleche(&s.cle, &s.nom, crate::maj::OPTI));
                let a = |quoi: &str| Action::faire(Page::OptiMonor, quoi, Value::Null);
                if e.nouveau {
                    v.push(B::simple(t("Télécharger sur le site"), a("site")));
                    v.push(B::plein(t("Mettre à jour"), a("maj")).si(self.reception.is_none()));
                } else if self.lu.a_des_nouveautes() {
                    v.push(B::simple(t("Nouveautés"), a("nouveautes")));
                }
            }
            Genre::Pilote => {
                // AMD Software et NVIDIA App savent l'installer proprement, on leur laisse ce travail.
                let c = &self.lu.carte;
                l.detail = if c.connue() { format!("{}. {}", c.nom, l.detail) } else { tf("%1. La recherche marche seulement avec les cartes AMD et NVIDIA.", &[&c.nom]) };
                if c.connue() {
                    v.push(self.fleche(&s.cle, &s.nom, "Pilote"));
                }
                if !e.page.is_empty() {
                    v.push(web("Page officielle", &e.page));
                }
                if let Some((nom, _)) = self.lu.logiciel.as_ref().filter(|_| e.nouveau) {
                    v.push(B::simple(tf("Mettre à jour avec %1", &[nom]), faire("voir-logiciel", Value::Null)));
                }
            }
            Genre::Revo => {
                l = l.note(self.phrase_reception(), Ton::Accent);
                v.push(self.fleche(&s.cle, &s.nom, "Revo"));
                v.extend(self.boutons_revo(false));
            }
            Genre::Spicetify => {
                l.detail = self.phrase_maj_spotify();
                v.push(self.fleche(&s.cle, &s.nom, "Spicetify"));
                v.extend(self.boutons_spotify(true));
            }
            Genre::Bios => {
                // Les sites des fabricants refusent la lecture par un programme, la comparaison se fait à l'œil.
                let f = &self.fixe;
                let date = if f.mere.date.is_empty() { String::new() } else { dater(" du {0:dd/MM/yyyy}", &f.mere.date) };
                l.detail = tf(
                    "%1. BIOS %2%3. Les fabricants bloquent la vérification automatique : ouvre la page et compare le numéro.%4",
                    &[&f.mere.nom(), &f.mere.bios, &date, &if f.chiffre { t(" Ton disque est chiffré : avant une mise à jour, note ta clé BitLocker.") } else { String::new() }],
                );
                if f.chiffre {
                    v.push(web("Voir ma clé", bios::PAGE_CLE));
                }
                v.push(web("Voir les BIOS", &f.mere.page()));
            }
            Genre::Windows => {
                let lu = |id: &str| regles.map_or(Regle::Inconnu, |r| r.lu(id));
                let etat = lu("MisesAJour");
                let bloquees = matches!(etat, Regle::Desactive | Regle::Partiel);
                // Windows répondrait par une erreur : inutile d'y envoyer.
                let sans_service = lu("ServiceMaj") == Regle::Desactive;
                let date = mot(&self.lu.maj["Windows"]["Installee"]);
                let sujet = t(if date.is_empty() { "Les mises à jour" } else { "Elles" });
                l.detail = format!(
                    "{}{}.{}",
                    self.fixe.windows,
                    if date.is_empty() { String::new() } else { dater(". Dernière mise à jour installée le {0:dd/MM/yyyy}", &date) },
                    if sans_service {
                        t(" Le service Windows Update est désactivé, même la recherche à la main ne marche pas : rallume-le de temps en temps pour les correctifs de sécurité.")
                    } else if bloquees {
                        tf(" %1 sont bloquées sur ce PC : pense à les rouvrir de temps en temps pour les correctifs de sécurité.", &[&sujet])
                    } else if etat == Regle::Verrouille {
                        tf(" %1 sont gérées par ton organisation.", &[&sujet])
                    } else {
                        String::new()
                    }
                );
                if (bloquees || sans_service) && jours(&date).is_some_and(|n| n > 60) {
                    l.ton = Ton::Alerte;
                }
                if bloquees || sans_service {
                    v.push(B::simple(t("Voir le réglage"), faire("voir-reglage", if sans_service { "ServiceMaj" } else { "MisesAJour" })));
                }
                if !sans_service {
                    v.push(B::simple(t("Ouvrir Windows Update"), faire("voir-windows", Value::Null)));
                }
            }
            Genre::Outil => {
                v.push(self.fleche(&s.cle, &s.nom, "Winget"));
                if e.nouveau {
                    if !s.site.is_empty() {
                        v.push(web("Télécharger sur le site", &s.site));
                    }
                    v.push(self.bouton_winget(&s.cle, &s.nom, &s.id, false));
                }
            }
            Genre::Autre => v.push(self.bouton_winget(&s.cle, &s.nom, &s.id, false)),
            Genre::Site => {
                if s.cherche && self.lu.winget {
                    v.push(self.fleche(&s.cle, &s.nom, "Winget"));
                }
                if e.nouveau || e.derniere.is_empty() {
                    v.push(web("Télécharger sur le site", &s.site));
                }
            }
        }
        let ici = self.installation.as_ref().is_some_and(|i| i.0 == s.cle);
        if ici && s.genre != Genre::Spicetify {
            l = l.note(t(EN_COURS), Ton::Accent);
            l.detail.clear();
            if matches!(s.genre, Genre::Outil | Genre::Autre) {
                v = vec![B::simple(t("Montrer sa fenêtre"), faire("voir-fenetre", Value::Null)), B::simple(t("Ne plus attendre"), faire("ne-plus-attendre", Value::Null))];
            }
        }
        if s.section == Section::Ignore {
            v = vec![B::simple(t("Proposer à nouveau"), faire("proposer", s.cle.as_str()))];
        } else if s.section == Section::Dispo && s.genre != Genre::OptiMonor {
            let aide = tf("Ne plus proposer %1", &[&s.nom]);
            v.insert(0, B::simple(String::new(), faire("ignorer", s.cle.as_str())).icone(OEIL_BARRE).nom(aide.clone()).aide(aide).si(self.file.is_none() && !ici));
        }
        v.into_iter().fold(l, Ligne::bouton)
    }
}
fn faire(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(Page::Maj, quoi, v)
}

// ---------------------------------------------------------------- L'onglet ------

#[derive(Default)]
pub struct Ici {
    /// Quand ce qui est montré a été lu.
    lu_a: Option<Instant>,
    inventaire: Option<Instant>,
    reprises: u32,
    reprise: Option<Instant>,
    choix: Vec<AFaire>,
    spotify: bool,
    /// Les versions de Visual C++ de ce PC.
    visual: Vec<visual::Une>,
}
/// Une lecture, et quand elle a commencé.
type Frais = (Instant, Lu);
fn frais(d: &Dossier) -> Frais {
    (Instant::now(), Lu::lire(d))
}
fn commun<'a>(c: &'a mut Ctx) -> &'a mut Commun {
    if c.e.lu::<Commun>().is_none() {
        c.e.poser(Commun::default());
    }
    c.e.lu_mut::<Commun>().expect("posé juste avant")
}
/// Partout où l'état des mises à jour se voit.
fn montrer(c: &mut Ctx) {
    let m = commun(c).refaire();
    c.e.maj = Some(m);
}
/// Le nettoyage, celui-ci ou celui de la 1.11.3, vide le dossier temporaire : les installeurs s'en servent, ils attendent. La suite du nettoyage ne les gêne pas.
fn temp_occupe(d: &Dossier) -> bool {
    let texte = std::fs::read(d.donnee("nettoyage.txt")).map(|o| pc::decoder(&o)).unwrap_or_default();
    let v: Vec<&str> = texte.lines().filter(|l| !l.is_empty()).collect();
    let pid = v.first().and_then(|l| l.strip_prefix("PID ")).and_then(|n| n.trim().parse().ok()).unwrap_or(0);
    let etape = v.iter().rev().find_map(|l| l.strip_prefix("== ")).map(|s| lire(s.trim()));
    !v.contains(&"FIN") && etape.is_none_or(|e| e == lire("Fichiers temporaires")) && spotify::en_marche(pid)
}
/// winget l'a installé : il n'est plus à mettre à jour, sans relancer toute la recherche.
fn retirer(d: &Dossier, id: &str) {
    let mut maj = d.lire("mises-a-jour.json");
    if let Some(v) = maj["Winget"]["Liste"].as_array_mut() {
        v.retain(|x| mot(&x["Id"]) != id);
        let _ = d.ecrire("mises-a-jour.json", &maj);
    }
}

impl Ici {
    fn appliquer(&mut self, (quand, lu): Frais, c: &mut Ctx) {
        // Quelque chose a changé pendant cette lecture : elle est déjà vieille.
        if self.lu_a.is_some_and(|a| a > quand) {
            return self.relire(c);
        }
        self.lu_a = Some(quand);
        let x = commun(c);
        (x.lu, x.pret) = (Lu { lecture: x.lu.lecture, ..lu }, true);
        montrer(c);
    }
    fn relire(&self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        c.faire("lu", move || frais(&d));
    }
    /// Un logiciel a pu être installé ou enlevé.
    fn inventorier(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| !commun(c).lu.lecture) else { return };
        self.inventaire = Some(Instant::now());
        commun(c).lu.lecture = true;
        c.faire("inventaire", move || crate::inventaire::chercher(&d));
    }
    fn vieil_inventaire(&self) -> bool {
        self.inventaire.is_none_or(|a| a.elapsed() > Duration::from_secs(300))
    }

    // ------------------------------------------------------------ Recherche ------

    fn chercher(&mut self, demande: Demande, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| commun(c).recherche.is_none()) else { return };
        self.reprise = None;
        if !demande.cle.is_empty() {
            c.dire(tf("%1 : recherche d'une mise à jour...", &[&demande.nom]));
        }
        // La version installée a pu changer.
        if matches!(demande.source.as_str(), "Winget" | "Spicetify") {
            self.inventorier(c);
        }
        let source = demande.source.clone();
        commun(c).recherche = Some(demande);
        montrer(c);
        c.faire("recherche", move || (crate::sites::chercher(&d, &source).is_ok(), frais(&d)));
    }
    fn cherchee(&mut self, reussie: bool, lu: Frais, c: &mut Ctx) {
        let Some(demande) = commun(c).recherche.take() else { return };
        self.appliquer(lu, c);
        let x = commun(c);
        if !demande.cle.is_empty() {
            let s = x.bilan_ligne(&demande, reussie);
            return c.dire(s);
        }
        let muets = x.lu.muets();
        if demande.auto {
            if muets && x.lu.auto && self.reprises < REPRISES {
                self.reprises += 1;
                self.reprise = Some(Instant::now() + ENTRE_REPRISES);
            }
            return;
        }
        let s = if reussie { x.bilan() } else { t("La recherche n'est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.") };
        c.dire(s);
    }
    /// Une fois par jour à l'ouverture. Un fichier écrit par une vieille version, sans Opti Monor lui-même, est à refaire tout de suite.
    fn chercher_seul(&mut self, c: &mut Ctx) {
        let l = &commun(c).lu;
        let recent = l.maj[crate::maj::OPTI].is_object() && secondes(&mot(&l.maj["Date"])).is_some_and(|s| maintenant() - s < 86400);
        if l.auto && !recent {
            self.chercher(Demande { auto: true, ..Default::default() }, c);
        }
    }
    fn ranger(&mut self, cle: &str, ignorer: bool, c: &mut Ctx) {
        let Some(nom) = commun(c).suivis.iter().find(|s| s.cle == cle).map(|s| s.nom.clone()) else { return };
        self.options(c, |o| {
            let mut v: Vec<String> = liste(&o["MajIgnorees"]).into_iter().map(mot).filter(|i| !i.is_empty() && !i.eq_ignore_ascii_case(cle)).collect();
            if ignorer {
                v.push(cle.into());
            }
            o["MajIgnorees"] = json!(v);
        });
        c.dire(if ignorer { tf("%1 ne sera plus proposé. Il est rangé en bas de la page, dans « %2 ».", &[&nom, &t("Laissés de côté")]) } else { tf("%1 est de nouveau proposé.", &[&nom]) });
    }
    fn options(&mut self, c: &mut Ctx, f: impl FnOnce(&mut Value)) {
        let Some(d) = c.dossier() else { return };
        let mut o = d.options();
        f(&mut o);
        if let Err(e) = d.ecrire("options.json", &o) {
            return c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e]));
        }
        self.lu_a = Some(Instant::now());
        let l = &mut commun(c).lu;
        l.ignorees = liste(&o["MajIgnorees"]).into_iter().map(mot).collect();
        l.auto = o["RechercheAuto"].is_null() || vrai(&o["RechercheAuto"]);
        montrer(c);
    }

    // -------------------------------------------------------- Installations ------

    /// Ce qui empêche de commencer une installation.
    fn attendre(&self, c: &mut Ctx) -> Option<String> {
        if let Some((_, nom)) = &commun(c).installation {
            return Some(tf("%1 d'abord : une installation à la fois.", &[nom]));
        }
        c.dossier().filter(temp_occupe).map(|_| t("Le nettoyage vide le dossier temporaire : réessaie dans quelques secondes."))
    }
    fn winget(&mut self, cle: &str, nom: &str, id: &str, nouveau: bool, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        if let Some(s) = self.attendre(c) {
            return self.dire_fait(cle, false, s, c);
        }
        commun(c).installation = Some((cle.into(), nom.into()));
        montrer(c);
        c.dire(tf("%1 : winget le télécharge chez l'éditeur. Son installation va s'ouvrir, suis-la jusqu'au bout.", &[&nom]));
        let (id, laisser) = (id.to_string(), std::sync::Arc::<std::sync::atomic::AtomicBool>::default());
        commun(c).laisser = laisser.clone();
        c.faire("winget", move || {
            let r = winget::installer(&d, &id, nouveau, &laisser);
            if r == Ok(0) {
                retirer(&d, &id);
            }
            (r, frais(&d))
        });
    }
    fn installee(&mut self, r: Rendu<i32>, lu: Frais, c: &mut Ctx) {
        let Some((cle, nom)) = commun(c).installation.take() else { return };
        self.appliquer(lu, c);
        if r == Ok(0) {
            self.inventorier(c);
        }
        let ok = r == Ok(0);
        let s = r.map_or_else(|e| tf("winget n'a pas démarré : %1", &[&e.trim_end_matches('.')]), |code| winget::bilan(&nom, code));
        self.dire_fait(&cle, ok, s, c);
    }
    fn revo(&mut self, version: String, c: &mut Ctx) {
        if commun(c).reception.is_some() {
            return;
        }
        if c.dossier().is_some_and(|d| temp_occupe(&d)) {
            return self.dire_fait("Revo", false, t("Le nettoyage vide le dossier temporaire : réessaie dans quelques secondes."), c);
        }
        let x = commun(c);
        x.reception = Some((format!("Revo Uninstaller {version}").trim().into(), 0, 0));
        let s = x.phrase_reception();
        c.dire(s);
        c.faire_suivi("revo", move |s| {
            let mut dernier = Instant::now();
            revo::mettre_a_jour(&version, &mut |n, total| {
                if dernier.elapsed() > Duration::from_millis(300) {
                    dernier = Instant::now();
                    s.dire((n, total));
                }
            })
        });
    }
    fn spotify(&mut self, retour: bool, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| commun(c).spotify.is_none()) else { return };
        if let Some(s) = self.attendre(c) {
            return self.dire_fait("Spicetify", false, s, c);
        }
        if pc::administrateur() && !pc::a_blanc() {
            return self.dire_fait("Spicetify", false, t("Opti Monor est ouvert en administrateur, et Spotify ne le supporte pas. Ferme-le, rouvre-le normalement, puis réessaie."), c);
        }
        // Fermé et déjà installé : on ne l'ouvre pas pour rien.
        let ouvrir = commun(c).spicetify.spotify.is_empty() || spotify::ouvert();
        match spotify::lancer(&d, retour, ouvrir) {
            Err(e) => self.dire_fait("Spicetify", false, tf("%1 : %2", &[&"Spotify", &e]), c),
            Ok(pid) => {
                self.suivre_spotify(TravailSpotify { retour, texte: t("Je regarde ce qu'il y a à faire"), pid }, c);
                c.dire(t("Spotify personnalisé : c'est parti. Tu peux continuer à te servir d'Opti Monor."));
            }
        }
    }
    /// Compte comme une installation : winget et le nettoyage du dossier temporaire attendent la fin.
    fn suivre_spotify(&mut self, x: TravailSpotify, c: &mut Ctx) {
        self.spotify = true;
        commun(c).installation = Some(("Spicetify".into(), t("Spotify personnalisé")));
        commun(c).spotify = Some(x);
        montrer(c);
    }
    fn suivi_spotify(&mut self, s: spotify::Suivi, vivant: bool, c: &mut Ctx) {
        let Some(x) = commun(c).spotify.as_mut() else { return };
        if (s.etat.is_empty() || s.etat == "work") && vivant {
            if !s.texte.is_empty() {
                x.texte = texte_spotify(&s.texte);
            }
            return;
        }
        let retour = x.retour;
        self.spotify = false;
        let x = commun(c);
        (x.spotify, x.installation) = (None, None);
        // Ce qui est sur le PC a changé.
        x.lu.lecture = false;
        self.inventorier(c);
        montrer(c);
        let fin = match s.etat.as_str() {
            "done" if retour => t("il est revenu à sa version normale."),
            "done" => t("c'est prêt. La boutique Marketplace est dans le menu de Spotify."),
            "login" => t("Spotify est ouvert. Connecte-toi, attends une minute, puis clique encore sur « Installer » : il restera à ajouter la boutique."),
            // « kept » : l'ancienne version reste, et marche toujours.
            "error" | "kept" => format!("{}.", lire(&s.texte).trim_end_matches('.')),
            _ => t("le travail s'est arrêté avant la fin. Réessaie."),
        };
        self.dire_fait("Spicetify", s.etat == "done", tf("Spotify personnalisé : %1", &[&fin]), c);
    }
    /// Ce qui va se passer, avant de le faire.
    fn fiche_spotify(&self, retour: bool, ouvert: bool, c: &mut Ctx) {
        let e = commun(c).spicetify.clone();
        let nom = |n: &str| n.to_string();
        let info = |n: &str, s: &str| Ligne::nouvelle(nom(n), t(s));
        let change = |n: &str, a: String, b: String| Ligne::nouvelle(nom(n), "").droite(Droite::Change(a, b));
        let ferme = if ouvert { t("Spotify va se fermer, puis se rouvrir. ") } else { String::new() };
        let (titre, texte, lignes, bouton) = if retour {
            (t("Revenir au Spotify normal ?"), tf("%1Tes thèmes et extensions restent rangés : « Remettre » les ramènera.", &[&ferme]), vec![change("Spotify", t("personnalisé"), t("version normale"))], t("Revenir"))
        } else {
            let neuf = matches!(e.cas, Cas::Absent | Cas::Incomplet);
            let projet = if neuf { t("Spicetify ajoute à Spotify une boutique gratuite, Marketplace, pour changer de thème et prendre des extensions. C'est un projet libre, qui n'est pas fait par Spotify : après une mise à jour de Spotify, il peut falloir quelques jours pour qu'il s'adapte. ") } else { String::new() };
            let mut v = vec![];
            if e.spotify.is_empty() {
                v.push(info("Spotify", "Pas sur ce PC : la version officielle sera installée, puis tu t'y connecteras."));
            }
            for (n, ici) in [("Spicetify", &e.cli), ("Marketplace", &e.boutique)] {
                if ici.is_empty() {
                    v.push(info(n, "Pris sur sa page GitHub officielle."));
                }
            }
            v.extend(e.neuves.iter().map(|n| change(n.0, n.1.clone(), n.2.clone())));
            if !neuf && e.neuves.is_empty() {
                v.push(change("Spotify", t("version normale"), t("personnalisé")));
            }
            let (titre, bouton) = match e.cas {
                Cas::Absent => ("Installer Spotify personnalisé ?", "Installer"),
                Cas::Incomplet => ("Finir l'installation ?", "Installer"),
                Cas::Pret => ("Mettre à jour Spotify personnalisé ?", "Mettre à jour"),
                _ => ("Remettre la personnalisation ?", "Remettre"),
            };
            (t(titre), tf("%1%2Tu pourras revenir au Spotify normal quand tu veux.", &[&projet, &ferme]), v, t(bouton))
        };
        c.fiche(Fiche { titre, texte, blocs: vec![Bloc::Lignes(lignes)], boutons: vec![(t("Annuler"), false, Action::FermerVolet), (bouton, true, faire("spotify", retour))], ..Default::default() });
    }

    // --------------------------------------------------- Tout mettre à jour ------

    /// Le bouton lance la file, ou l'arrête quand elle tourne.
    fn tout(&mut self, c: &mut Ctx) {
        if let Some(f) = &mut commun(c).file {
            f.reste.clear();
            f.arret = true;
            let nom = f.en.as_ref().map(|x| x.nom.clone()).unwrap_or_default();
            return c.dire(tf("Arrêt demandé : je m'arrête après %1.", &[&nom]));
        }
        if let Some((_, nom)) = &commun(c).installation {
            let s = tf("%1 d'abord : une installation à la fois.", &[nom]);
            return c.dire(s);
        }
        let Some(d) = c.dossier() else { return };
        c.faire("choix", move || (remplacer::obstacle(&d, &remplacer::Derniere::lire(&d)).unwrap_or_default(), spotify::ouvert()));
    }
    fn montrer_choix(&mut self, c: &mut Ctx) {
        let v = &self.choix;
        let coche = v.iter().any(|x| x.coche);
        let lignes = v
            .iter()
            .map(|x| Ligne::nouvelle(x.nom.clone(), x.note.clone()).droite(Droite::Change(x.avant.clone(), x.apres.clone())).droite(Droite::Bascule(Some(x.coche), tf("Mettre à jour %1", &[&x.nom]), faire("voir-coche", x.cle.as_str()))))
            .collect();
        let mut boutons = vec![];
        // Pour n'en faire que deux ou trois dans une longue liste.
        if v.iter().filter(|x| !x.bloque).count() > 1 {
            boutons.push((t(if coche { "Tout décocher" } else { "Tout cocher" }), false, faire("voir-cocher", !coche)));
        }
        boutons.push((t("Annuler"), false, Action::FermerVolet));
        if coche {
            boutons.push((t("Mettre à jour"), true, faire("lancer", Value::Null)));
        }
        let texte = t("L'un après l'autre : une installation s'ouvre, tu la suis jusqu'au bout, puis la suivante arrive. Ferme avant les logiciels de la liste, et décoche ce que tu veux laisser de côté.");
        c.fiche(Fiche { titre: t("Tout mettre à jour ?"), texte, blocs: vec![Bloc::Lignes(lignes)], boutons, ..Default::default() });
    }
    fn lancer(&mut self, c: &mut Ctx) {
        c.fermer_fiche();
        let x = commun(c);
        if x.file.is_some() || x.reception.is_some() || !self.choix.iter().any(|x| x.coche) {
            return;
        }
        if let Some(s) = self.attendre(c) {
            return c.dire(s);
        }
        let (derniers, reste): (Vec<_>, VecDeque<_>) = std::mem::take(&mut self.choix).into_iter().filter(|x| x.coche).fold((vec![], VecDeque::new()), |(mut a, mut b), x| {
            if x.genre == Genre::OptiMonor { a.push(x) } else { b.push_back(x) }
            (a, b)
        });
        commun(c).file = Some(File { total: reste.len(), reste, opti_monor: !derniers.is_empty(), ..Default::default() });
        self.avancer(c);
    }
    fn avancer(&mut self, c: &mut Ctx) {
        loop {
            let Some(f) = &mut commun(c).file else { return };
            let Some(x) = f.reste.pop_front() else { return self.finir(c) };
            f.en = Some(x.clone());
            f.rang += 1;
            let texte = match x.genre {
                // La suite attend la fin de ceux-là : voir `dire_fait`.
                Genre::Revo => return self.revo(x.apres, c),
                Genre::Spicetify => return self.spotify(false, c),
                Genre::Outil | Genre::Autre => return self.winget(&x.cle, &x.nom, &x.id, false, c),
                Genre::Pilote if self.ouvrir_logiciel(c).is_some() => tf("%1 est ouvert : clique sur la mise à jour qu'il propose.", &[&commun(c).lu.logiciel.as_ref().map_or("", |l| l.0)]),
                Genre::Pilote => {
                    c.page_web(&x.page);
                    t("La page officielle est ouverte.")
                }
                _ => {
                    c.page_web(&x.page);
                    t("Son site est ouvert : télécharge le fichier et mets-le à la place de l'ancien.")
                }
            };
            self.noter(true, &texte, c);
        }
    }
    fn ouvrir_logiciel(&self, c: &mut Ctx) -> Option<&'static str> {
        let (nom, f) = commun(c).lu.logiciel.clone()?;
        c.ouvrir(nom, &f.to_string_lossy(), "", "");
        Some(nom)
    }
    /// Une mise à jour est finie, ou n'a pas marché : on le dit, puis « Tout mettre à jour » passe à la suivante.
    fn dire_fait(&mut self, cle: &str, ok: bool, texte: String, c: &mut Ctx) {
        c.dire(texte.clone());
        // Une autre ligne a pu être lancée à la main pendant ce temps.
        if commun(c).file.as_ref().is_some_and(|f| f.en.as_ref().is_some_and(|x| x.cle == cle)) {
            self.noter(ok, &texte, c);
            self.avancer(c);
        }
    }
    fn noter(&self, ok: bool, texte: &str, c: &mut Ctx) {
        let Some(f) = &mut commun(c).file else { return };
        let Some(x) = f.en.take() else { return };
        // « HWiNFO : installation terminée. » : la ligne dit déjà le nom.
        let texte = [" : ", ": "].iter().find_map(|s| texte.strip_prefix(&format!("{}{s}", x.nom))).unwrap_or(texte);
        let mut lettres = texte.chars();
        let texte = lettres.next().map_or(String::new(), |l| l.to_uppercase().collect::<String>() + lettres.as_str());
        let a_la_main = matches!(x.genre, Genre::Revo | Genre::Pilote | Genre::Site);
        f.faits.push(if !ok {
            (false, LigneFiche::souci(x.nom, texte), String::new())
        } else if a_la_main {
            (true, LigneFiche { nom: x.nom, ..Default::default() }, texte)
        } else {
            (true, LigneFiche { nom: x.nom, avant: x.avant, apres: x.apres, ..Default::default() }, String::new())
        });
    }
    fn finir(&mut self, c: &mut Ctx) {
        let Some(f) = commun(c).file.take() else { return };
        let texte = bilan_file(f.total, f.faits.len(), f.faits.iter().filter(|x| x.0).count());
        if !texte.is_empty() {
            c.dire(texte.clone());
        }
        let maj = Action::faire(Page::OptiMonor, "maj", Value::Null);
        let lignes: Vec<Ligne> = f
            .faits
            .iter()
            .map(|(_, l, detail)| {
                let x = Ligne::from(l);
                if detail.is_empty() { x } else { Ligne { detail: detail.clone(), ton: Ton::Discret, ..x } }
            })
            .collect();
        let blocs = vec![Bloc::Lignes(lignes)];
        if f.opti_monor && !f.arret {
            if f.total == 0 {
                return c.agir(maj);
            }
            let texte = tf("%1 L'application va se fermer, se remplacer, puis se rouvrir. Finis d'abord les installations encore ouvertes.", &[&texte]);
            c.fiche(Fiche { titre: t("Il reste Opti Monor"), texte, blocs, boutons: vec![(t("Plus tard"), false, Action::FermerVolet), (t("Mettre à jour Opti Monor"), true, maj)], ..Default::default() });
        } else if !f.faits.is_empty() {
            c.fiche(Fiche { titre: t("Mises à jour"), texte, blocs, boutons: vec![(t("Fermer"), true, Action::FermerVolet)], ..Default::default() });
        }
    }
}
/// Sans les détails techniques de la fin : « Application dans Spotify (spicetify backup apply) ».
fn texte_spotify(s: &str) -> String {
    let s = lire(s);
    s.find(" (spicetify ").filter(|_| s.ends_with(')')).map_or(s.clone(), |i| s[..i].into())
}
fn bilan_file(total: usize, faits: usize, bons: usize) -> String {
    let manque = total - faits.min(total);
    if total == 0 {
        String::new()
    } else if bons == total {
        t("Tout est fait.")
    } else if manque > 0 {
        tf("Arrêté avant la fin : il reste %1 mise%2 à jour.", &[&manque, &if manque > 1 { "s" } else { "" }])
    } else {
        t("Une partie seulement est faite : le reste se fait avec les boutons de chaque ligne.")
    }
}

impl Commun {
    /// Ce qui est dit à la fin d'une recherche complète.
    fn bilan(&self) -> String {
        if self.lu.muets() {
            return tf("Aucun site n'a répondu : vérifie ta connexion à Internet, puis réessaie.%1", &[&if vrai(&self.lu.maj["Date"]) { t(" En attendant, voici ce qui était connu.") } else { String::new() }]);
        }
        let n = self.disponibles().count();
        // L'absence de winget n'est pas une panne.
        let pannes = [crate::maj::OPTI, "Pilote", "Revo", "Spicetify", "Winget"].iter().filter(|s| vrai(&self.lu.maj[**s]["Erreur"]) && (**s != "Winget" || self.lu.winget)).count();
        let texte = match n {
            0 if pannes == 0 => t("Recherche terminée : rien de nouveau."),
            0 => t("Rien de nouveau."),
            1 => t("1 mise à jour disponible."),
            _ => tf("%1 mises à jour disponibles.", &[&n]),
        };
        let suite = match pannes {
            0 => String::new(),
            1 => t(" Un site n'a pas répondu : réessaie plus tard."),
            _ => tf(" %1 sites n'ont pas répondu : réessaie plus tard.", &[&pannes]),
        };
        texte + &suite
    }
    /// Et à la fin de la recherche d'une seule ligne.
    fn bilan_ligne(&self, d: &Demande, reussie: bool) -> String {
        if !reussie {
            return tf("%1 : la recherche n'est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.", &[&d.nom]);
        }
        let suite = if d.cle == "Spicetify" {
            let s = self.phrase_maj_spotify();
            if !self.spicetify.erreur.is_empty() {
                tf("recherche impossible : %1.", &[&self.spicetify.erreur])
            } else {
                // « Spotify personnalisé : il s'est mis à jour... »
                s.strip_prefix("Spotify s'").map_or(s.clone(), |x| format!("il s'{x}"))
            }
        } else {
            let e = match self.lu.outil(&d.cle).filter(|_| d.source == "Winget") {
                Some(o) => self.lu.etat_de(&self.lu.etat_outil(o)),
                None => self.lu.etat(&d.source),
            };
            // C'est la panne qui répond au clic, pas ce qu'on savait déjà.
            let e = if e.erreur.is_empty() { e } else { EtatMaj { derniere: String::new(), nouveau: false, site: false, ..e } };
            let s = e.phrase(false);
            s.strip_prefix('V').map_or(s.clone(), |x| format!("v{x}"))
        };
        tf("%1 : %2", &[&d.nom, &suite])
    }
    fn a_faire(&self, obstacle: &str, spotify_ouvert: bool) -> Vec<AFaire> {
        let rang = |g: Genre| match g {
            Genre::Revo | Genre::Spicetify => 1,
            Genre::Pilote | Genre::Site => 2,
            // L'application se ferme pour se remplacer.
            Genre::OptiMonor => 3,
            _ => 0,
        };
        let logiciel = self.lu.logiciel.as_ref().map(|l| l.0);
        let mut v: Vec<AFaire> = self
            .disponibles()
            .filter(|s| s.genre != Genre::Pilote || logiciel.is_some() || !s.etat.page.is_empty())
            .map(|s| {
                let bloque = s.genre == Genre::OptiMonor && !obstacle.is_empty();
                let (avant, apres) = match &s.spotify {
                    Some(x) if x.cas == Cas::Parti => (t("normal"), t("personnalisé")),
                    Some(x) if !x.neuves.is_empty() => (x.neuves[0].1.clone(), x.neuves[0].2.clone()),
                    _ => (s.etat.ici.clone(), s.etat.derniere.clone()),
                };
                AFaire {
                    cle: s.cle.clone(),
                    nom: s.nom.clone(),
                    genre: s.genre,
                    id: s.id.clone(),
                    page: if s.genre == Genre::Site { s.site.clone() } else { s.etat.page.clone() },
                    avant,
                    apres,
                    coche: !bloque,
                    bloque,
                    note: match s.genre {
                        Genre::Revo => t("Son installation s'ouvrira : suis les étapes."),
                        Genre::Spicetify if spotify_ouvert => t("Spotify se fermera, puis se rouvrira tout seul."),
                        Genre::Pilote => logiciel.map_or_else(|| t("La page officielle s'ouvrira."), |l| tf("%1 s'ouvrira : clique sur la mise à jour qu'il propose.", &[&l])),
                        Genre::Site => t("Sans installation : son site s'ouvrira, et tu remplaceras le fichier."),
                        Genre::OptiMonor if bloque => obstacle.into(),
                        Genre::OptiMonor => t("En dernier : l'application se ferme, puis se rouvre toute seule."),
                        _ => String::new(),
                    },
                }
            })
            .collect();
        v.sort_by_key(|x| rang(x.genre));
        v
    }
}

impl Onglet for Ici {
    fn demarrer(&mut self, c: &mut Ctx) {
        commun(c);
        let Some(d) = c.dossier() else { return };
        c.faire("premier", move || {
            let s = spotify::suivi(&d);
            // Lancé avant de fermer Opti Monor, il travaille peut-être encore.
            let vivant = s.etat == "work" && spotify::en_marche(s.pid);
            (frais(&d), vivant.then_some(s))
        });
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        c.faire("vc-lu", visual::lire);
        if commun(c).fixe == Fixe::default() {
            c.faire("fixe", Fixe::lire);
        }
        if commun(c).pret {
            // Un pilote ou Revo a pu être mis à jour entre-temps.
            self.relire(c);
            if self.vieil_inventaire() {
                self.inventorier(c);
            }
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("Rien ne s'installe sans toi. La petite flèche ronde cherche pour une seule ligne, l'œil barré laisse un logiciel de côté.");
        let Some(x) = e.lu::<Commun>().filter(|x| x.pret) else { return Contenu { intro, ..Default::default() } };
        let regles = e.lu::<Reglages>();
        let n = x.disponibles().count();
        let mut tete = vec![];
        if let Some(f) = &x.file {
            tete.push(B::plein(if f.arret { t("Arrêt après celui-ci") } else { tf("Arrêter (%1 sur %2)", &[&f.rang, &f.total]) }, faire("tout", Value::Null)).si(!f.arret));
        } else if n > 0 {
            let libre = x.recherche.is_none() && x.libre() && x.reception.is_none();
            tete.push(B::plein(if n > 1 { tf("Tout mettre à jour (%1)", &[&n]) } else { t("Mettre à jour") }, faire("tout", Value::Null)).si(libre));
        }
        let partout = x.recherche.as_ref().is_some_and(|r| r.cle.is_empty());
        tete.push(B::simple(t(if partout { "Recherche en cours..." } else { "Rechercher les mises à jour" }), faire("chercher", Value::Null)).si(x.recherche.is_none() && x.file.is_none()));

        let date = mot(&x.lu.maj["Date"]);
        let mut haut = vec![Bloc::Texte(if partout { t("Recherche sur les sites officiels...") } else if date.is_empty() { t("Pas encore de recherche.") } else { dater("Dernière recherche le {0:dd/MM/yyyy à HH:mm}.", &date) }, Ton::Discret)];
        let w = &x.lu.maj["Winget"];
        let index = mot(&w["Index"]);
        if !x.lu.winget {
            haut.push(Bloc::Texte(t("winget n'est pas sur ce PC : tes logiciels ne peuvent pas être vérifiés. Il est gratuit dans le Microsoft Store, sous le nom « Programme d'installation d'application »."), Ton::Discret));
        } else if vrai(&w["Erreur"]) {
            haut.push(Bloc::Texte(tf("Tes logiciels n'ont pas pu être vérifiés : %1.", &[&x.lu.erreur("Winget")]), Ton::Discret));
        } else if jours(&index).is_some_and(|n| n > 30) {
            let bloque = regles.is_some_and(|r| matches!(r.lu("MisesAJour"), Regle::Desactive | Regle::Partiel) || r.lu("ServiceMaj") == Regle::Desactive);
            let jour = dater("{0:dd/MM/yyyy}", &index);
            let suite = if bloque { t(" : Windows Update est bloqué sur ce PC, elle ne se rafraîchit plus") } else { String::new() };
            haut.push(Bloc::Texte(tf("La liste de winget date du %1%2. S'il n'arrive pas à installer un logiciel, passe par son site.", &[&jour, &suite]), Ton::Discret));
        }
        let mut parties = vec![Partie::nouvelle("", haut)];
        for (section, nom) in Section::TOUTES {
            let v: Vec<Ligne> = x.suivis.iter().filter(|s| s.section == section).map(|s| x.ligne(s, regles)).collect();
            if !v.is_empty() {
                parties.push(Partie::lignes(format!("{} ({})", t(nom), v.len()), v));
            }
        }
        if !self.visual.is_empty() {
            parties.push(visual::partie(&self.visual, x.libre()));
        }
        parties.push(Partie::lignes(t("Option"), vec![Ligne::nouvelle(t("Rechercher à l'ouverture"), t("Une fois par jour, sans rien installer. Un chiffre apparaît sur l'onglet s'il y a du nouveau.")).bascule(x.lu.auto, faire("auto", !x.lu.auto))]));
        Contenu { intro, tete, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let m = |k: &str| mot(&v[k]);
        match quoi {
            "chercher" => {
                self.inventorier(c);
                self.chercher(Demande::default(), c);
            }
            "une" => self.chercher(Demande { cle: m("cle"), nom: m("nom"), source: m("source"), auto: false }, c),
            "ignorer" | "proposer" => self.ranger(&mot(v), quoi == "ignorer", c),
            "auto" => self.options(c, |o| o["RechercheAuto"] = json!(vrai(v))),
            "winget" => self.winget(&m("cle"), &m("nom"), &m("id"), vrai(&v["nouveau"]), c),
            "revo" => self.revo(mot(v), c),
            "spotify" => {
                c.fermer_fiche();
                self.spotify(vrai(v), c);
            }
            "ne-plus-attendre" => {
                let x = commun(c);
                x.laisser.store(true, std::sync::atomic::Ordering::Relaxed);
                // La suivante s'ouvrirait par-dessus celle qui est peut-être encore là.
                if let Some(f) = &mut x.file {
                    f.reste.clear();
                    (f.arret, f.opti_monor) = (true, false);
                }
            }
            "tout" => self.tout(c),
            "lancer" => self.lancer(c),
            "voir-coche" => {
                for x in self.choix.iter_mut().filter(|x| x.cle == mot(v)) {
                    x.coche = !x.coche;
                }
                self.montrer_choix(c);
            }
            "voir-cocher" => {
                for x in &mut self.choix {
                    x.coche = vrai(v) && !x.bloque;
                }
                self.montrer_choix(c);
            }
            "voir-fenetre" => {
                if !devant::montrer() {
                    c.dire(t("Sa fenêtre n'est pas encore ouverte : le téléchargement continue."));
                }
            }
            "voir-vc" => c.fiche(visual::question(v, &self.visual)),
            "vc" => {
                c.fermer_fiche();
                if let Some(s) = self.attendre(c) {
                    return c.dire(s);
                }
                c.admin("vc", &t("Visual C++ : préparation"), "visual", v.clone());
            }
            // L'onglet Outils vient de s'ouvrir : il montre les mêmes choses.
            "voir-ouvrir" => self.ouvrir(c),
            "voir-page" => c.page_web(&mot(v)),
            "voir-revo" => {
                c.page_web(revo::PAGE);
                c.dire(t("Prends la version gratuite (Freeware), puis lance le fichier. Tes réglages de Revo sont gardés."));
            }
            "voir-ouvrir-revo" => {
                if let Some((f, _)) = commun(c).lu.revo.clone() {
                    c.ouvrir("Revo Uninstaller", &f, "", "");
                }
            }
            "voir-logiciel" => {
                if let Some(nom) = self.ouvrir_logiciel(c) {
                    c.dire(tf("Dans %1, clique sur la mise à jour proposée.", &[&nom]));
                }
            }
            "voir-windows" => c.ouvrir("Windows Update", "ms-settings:windowsupdate", "", ""),
            "voir-applis" => c.ouvrir(&t("les paramètres de Windows"), "ms-settings:appsfeatures", "", ""),
            "voir-reglage" => {
                let nom = c.e.lu::<Reglages>().and_then(|r| r.catalogue.trouver(&mot(v))).map(|r| r.nom_affiche());
                let n = nom.and_then(|n| c.e.index.iter().position(|x| matches!(x.page, Page::Reglages | Page::Confidentialite) && x.titre == n));
                c.agir(n.map_or(Action::Aller(Page::Reglages), Action::AllerA));
            }
            "voir-spotify" => {
                let retour = vrai(v);
                c.faire("fiche-spotify", move || (retour, spotify::ouvert()));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        if r.is::<crate::app::Arret>() {
            // Plus rien n'arrivera : ce qui attendait ce travail repart, et la personne le sait.
            let (x, phrase) = (commun(c), t("Ce travail s'est arrêté avant la fin."));
            match quoi {
                "inventaire" => x.lu.lecture = false,
                "recherche" if x.recherche.take().is_some_and(|d| !d.auto) => c.dire(phrase),
                "winget" => {
                    if let Some((cle, _)) = x.installation.take() {
                        self.dire_fait(&cle, false, phrase, c);
                    }
                }
                "revo" if x.reception.take().is_some() => self.dire_fait("Revo", false, phrase, c),
                _ => {}
            }
            return montrer(c);
        }
        match quoi {
            "premier" => {
                let Some((lu, s)) = prendre::<(Frais, Option<spotify::Suivi>)>(r) else { return };
                self.appliquer(lu, c);
                if let Some(s) = s {
                    let retour = ["Spotify normal", "normal Spotify"].iter().any(|x| s.texte.contains(x));
                    self.suivre_spotify(TravailSpotify { retour, texte: texte_spotify(&s.texte), pid: s.pid }, c);
                }
                self.chercher_seul(c);
                // Cette page, ou Outils, est déjà montrée.
                if matches!(c.e.page, Page::Maj | Page::Outils) {
                    self.ouvrir(c);
                }
            }
            "lu" => {
                if let Some(lu) = prendre::<Frais>(r) {
                    self.appliquer(lu, c);
                }
            }
            "fixe" => {
                if let Some(f) = prendre::<Fixe>(r) {
                    commun(c).fixe = f;
                }
            }
            "inventaire" => {
                let Some(v) = prendre::<Value>(r) else { return };
                self.lu_a = Some(Instant::now());
                let l = &mut commun(c).lu;
                (l.outils, l.lecture) = (v, false);
                montrer(c);
            }
            "recherche" => {
                if let Some((ok, lu)) = prendre::<(bool, Frais)>(r) {
                    self.cherchee(ok, lu, c);
                }
            }
            "vc-lu" => {
                if let Some(v) = prendre::<Vec<visual::Une>>(r) {
                    self.visual = v;
                }
            }
            "+vc" => {
                if let Some(v) = prendre::<Value>(r) {
                    c.occuper(&mot(&v));
                }
            }
            "vc" => {
                match prendre::<Rendu<Value>>(r) {
                    Some(Ok(v)) => c.fiche(visual::bilan(&v)),
                    Some(Err(e)) => c.dire(e),
                    None => {}
                }
                c.faire("vc-lu", visual::lire);
            }
            "winget" => {
                if let Some((r, lu)) = prendre::<(Rendu<i32>, Frais)>(r) {
                    self.installee(r, lu, c);
                }
            }
            "+revo" => {
                if let (Some((n, total)), Some(x)) = (prendre::<(u64, u64)>(r), &mut commun(c).reception) {
                    (x.1, x.2) = (n, total);
                }
            }
            "revo" => {
                let Some((ok, texte)) = prendre::<(bool, String)>(r) else { return };
                commun(c).reception = None;
                self.dire_fait("Revo", ok, texte, c);
            }
            "suivi" => {
                if let Some((s, vivant)) = prendre::<(spotify::Suivi, bool)>(r) {
                    self.suivi_spotify(s, vivant, c);
                }
            }
            "fiche-spotify" => {
                if let Some((retour, ouvert)) = prendre::<(bool, bool)>(r) {
                    self.fiche_spotify(retour, ouvert, c);
                }
            }
            "choix" => {
                let Some((obstacle, ouvert)) = prendre::<(String, bool)>(r) else { return };
                self.choix = commun(c).a_faire(&obstacle, ouvert);
                if self.choix.is_empty() {
                    return c.dire(t("Rien à mettre à jour pour le moment."));
                }
                self.montrer_choix(c);
            }
            _ => {}
        }
    }
    fn vivant(&self) -> bool {
        self.spotify || self.reprise.is_some()
    }
    fn seconde(&mut self, c: &mut Ctx) {
        if let Some((pid, d)) = commun(c).spotify.as_ref().map(|x| x.pid).zip(c.dossier()) {
            c.faire("suivi", move || (spotify::suivi(&d), spotify::en_marche(pid)));
        }
        if self.reprise.is_some_and(|a| a <= Instant::now()) {
            self.reprise = None;
            let x = commun(c);
            if x.file.is_none() && x.libre() {
                self.chercher(Demande { auto: true, ..Default::default() }, c);
            }
        }
    }
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::maj::essais::faux;
    use std::path::Path;
    /// Le PC inventé de `Tests-Outils.ps1`.
    pub fn commun_faux(maj: Value, outils: Value) -> Option<Commun> {
        crate::langue::forcer(None);
        let cat = crate::inventaire::essais::vrai_catalogue();
        if cat.is_null() {
            return None;
        }
        let mut x = Commun { pret: true, lu: Lu { revo: Some(("C:\\r.exe".into(), "2.7.2".into())), ..faux(maj, outils, cat) }, ..Default::default() };
        x.refaire();
        Some(x)
    }
    pub fn maj() -> Value {
        json!({ "Date": "2026-12-22T20:00:00", "Revo": { "Version": "2.7.5", "Page": "https://www.revouninstaller.com/" }, "Winget": { "Index": "2026-10-02", "Liste": [
            { "Id": "7zip.7zip", "Nom": "7-Zip 26.02 (x64)", "Version": "26.02", "Derniere": "26.03" }, { "Id": "REALiX.HWiNFO", "Nom": "HWiNFO® 64", "Version": "8.48", "Derniere": "8.54" }], "Connues": { "GeekUninstaller.GeekUninstaller": "1.6.1.201" } } })
    }
    pub fn outils() -> Value {
        json!({ "HWiNFO": [{ "Fichier": "C:\\h.exe", "Version": "8.48", "Installe": true }], "Geek": [{ "Fichier": "C:\\x\\geek.exe", "Version": "1.4.7.142" }], "Parsec": { "Fichier": "", "Version": "150", "Installe": true },
            "Autoruns": [{ "Fichier": "C:\\n\\Autoruns64.exe", "Version": "14.31", "Date": "2026-06-17T10:00:00" }, { "Fichier": "C:\\v\\Autoruns.exe", "Version": "13.9", "Date": "2019-06-28T10:00:00" }] })
    }
    /// « (x), (o), Mettre à jour (gris) »
    pub fn dire(l: &Ligne) -> String {
        let nom = |b: &B| format!("{}{}", if b.texte.is_empty() { if b.icone == Some(OEIL_BARRE) { "(x)" } else { "(o)" } } else { &b.texte }, if b.actif { "" } else { " (gris)" });
        l.droite.iter().filter_map(|d| if let Droite::Bouton(b) = d { Some(nom(b)) } else { None }).collect::<Vec<_>>().join(", ")
    }
    fn ligne(x: &Commun, cle: &str) -> String {
        let l = x.ligne(x.suivis.iter().find(|s| s.cle == cle).unwrap(), None);
        format!("{}{} [{}]", l.detail, l.note, dire(&l))
    }

    #[test]
    fn lignes() {
        let Some(mut x) = commun_faux(maj(), outils()) else { return };
        assert_eq!(ligne(&x, "winget:7zip.7zip"), "Version 26.02. La version 26.03 est disponible. [(x), Mettre à jour]");
        assert_eq!(ligne(&x, "HWiNFO"), "Version 8.48. La version 8.54 est disponible. [(x), (o), Télécharger sur le site, Mettre à jour]");
        assert_eq!(ligne(&x, "Parsec"), "Version 150, à jour. [(o)]");
        assert_eq!(ligne(&x, "Geek"), "Version 1.4.7.142, sans installation. La version 1.6.1.201 est disponible. [(x), (o), Télécharger sur le site]");
        assert_eq!(ligne(&x, "Revo"), "Version 2.7.2. La version 2.7.5 est disponible. [(x), (o), Télécharger sur le site, Mettre à jour]");
        assert_eq!(ligne(&x, "Bios"), " []", "pas encore lu : rien d'inventé");
        // Une seule installation à la fois.
        x.installation = Some(("HWiNFO".into(), "HWiNFO".into()));
        assert_eq!(ligne(&x, "HWiNFO"), "winget le télécharge chez l'éditeur. Son installation va s'ouvrir. [(x) (gris), Montrer sa fenêtre, Ne plus attendre]");
        assert_eq!(ligne(&x, "winget:7zip.7zip"), "Version 26.02. La version 26.03 est disponible. [(x), Mettre à jour (gris)]");
        x.installation = None;
        x.reception = Some(("Revo Uninstaller 2.7.5".into(), 12 << 20, 19 << 20));
        assert_eq!(x.phrase_reception(), "Téléchargement : Revo Uninstaller 2.7.5, 12 Mo sur 19 Mo...");
        assert!(ligne(&x, "Revo").ends_with("Mettre à jour (gris)]"));
        x.recherche = Some(Demande::default());
        assert!(ligne(&x, "HWiNFO").contains("Recherche en cours...") && !ligne(&x, "HWiNFO").contains("(o),"));
        // Laissé de côté.
        x.recherche = None;
        x.lu.ignorees = vec!["winget:7zip.7zip".into()];
        x.refaire();
        assert_eq!(ligne(&x, "winget:7zip.7zip"), "Version 26.02. La version 26.03 est disponible. [Proposer à nouveau]");
        // Sans winget, chacun se compare sur son site.
        x.lu.winget = false;
        x.refaire();
        assert!(ligne(&x, "HWiNFO").ends_with("Compare le numéro sur le site. [Télécharger sur le site]"));
    }

    #[test]
    fn travail_arrete_brusquement() {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("opti-rien.json"));
        let m = crate::app::Messager::muet();
        let mut c = Ctx::nouveau(&mut e, Page::Maj, &m);
        let mut ici = Ici::default();
        let x = commun(&mut c);
        (x.recherche, x.installation, x.reception, x.lu.lecture) = (Some(Demande::default()), Some(("HWiNFO".into(), "HWiNFO".into())), Some(("Revo".into(), 0, 0)), true);
        for quoi in ["inventaire", "recherche", "winget", "revo"] {
            ici.recevoir(quoi, Box::new(crate::app::Arret), &mut c);
        }
        let x = commun(&mut c);
        assert!(x.recherche.is_none() && x.installation.is_none() && x.reception.is_none() && !x.lu.lecture, "plus aucun bouton n'attend");
    }
    #[test]
    fn bilans() {
        let Some(mut x) = commun_faux(maj(), outils()) else { return };
        assert_eq!(x.bilan(), "4 mises à jour disponibles.");
        let d = |cle: &str, nom: &str, source: &str| Demande { cle: cle.into(), nom: nom.into(), source: source.into(), auto: false };
        assert_eq!(x.bilan_ligne(&d("Parsec", "Parsec", "Winget"), true), "Parsec : version 150, à jour.");
        assert_eq!(x.bilan_ligne(&d("Parsec", "Parsec", "Winget"), false), "Parsec : la recherche n'est pas allée au bout. Vérifie ta connexion à Internet, puis réessaie.");
        x.lu.maj = json!({ "Date": "x", "Revo": { "Version": "2.7.2", "Erreur": "p" }, "Pilote": { "Version": "26.12.1", "Erreur": "p" }, "Winget": { "Liste": [] } });
        x.refaire();
        assert_eq!(x.bilan(), "Rien de nouveau. 2 sites n'ont pas répondu : réessaie plus tard.");
        x.lu.maj["Revo"]["Version"] = json!("2.7.5");
        x.refaire();
        assert_eq!(x.bilan_ligne(&d("Revo", "Revo Uninstaller", "Revo"), true), "Revo Uninstaller : version 2.7.2. Recherche impossible : p.", "la panne répond au clic");
        x.lu.maj = json!({ "Date": "x", "OptiMonorRust": { "Erreur": "p" }, "Revo": { "Version": "2.7.5", "Erreur": "p" }, "Pilote": { "Erreur": "p" }, "Winget": { "Erreur": "p" } });
        x.refaire();
        assert_eq!(x.bilan(), "Aucun site n'a répondu : vérifie ta connexion à Internet, puis réessaie. En attendant, voici ce qui était connu.");
        x.lu.maj = json!({ "Date": "x", "OptiMonorRust": { "Version": "1.11.3" }, "Revo": { "Version": "2.7.2" }, "Winget": { "Liste": [] } });
        x.refaire();
        assert_eq!(x.bilan(), "Recherche terminée : rien de nouveau.");
    }

    #[test]
    fn tout_mettre_a_jour() {
        let mut m = maj();
        m["OptiMonorRust"] = json!({ "Version": "1.12.0" });
        m["Pilote"] = json!({ "Version": "27.1.1", "Page": "https://www.amd.com/" });
        let Some(mut x) = commun_faux(m, outils()) else { return };
        let dit = |v: &[AFaire]| v.iter().map(|a| format!("{}{} {} > {}", if a.coche { "" } else { "- " }, a.nom, a.avant, a.apres)).collect::<Vec<_>>().join(", ");
        let v = x.a_faire("", true);
        assert_eq!(dit(&v), "HWiNFO 8.48 > 8.54, 7-Zip 26.02 (x64) 26.02 > 26.03, Revo Uninstaller 2.7.2 > 2.7.5, Pilote AMD 26.12.1 > 27.1.1, Geek Uninstaller 1.4.7.142 > 1.6.1.201, Opti Monor 1.11.3 > 1.12.0");
        assert_eq!((v[3].note.as_str(), v[4].note.as_str(), v[4].page.as_str()), ("La page officielle s'ouvrira.", "Sans installation : son site s'ouvrira, et tu remplaceras le fichier.", "https://geekuninstaller.com/download"));
        let v = x.a_faire("protégé", true);
        assert!(!v[5].coche && v[5].bloque && v[5].note == "protégé", "impossible de le remplacer d'ici : pas coché");
        // Sans programme de la marque ni page, rien à ouvrir pour le pilote.
        x.lu.maj["Pilote"] = json!({ "Version": "27.1.1" });
        x.refaire();
        assert!(!x.a_faire("", true).iter().any(|a| a.genre == Genre::Pilote));
        assert_eq!(bilan_file(3, 3, 3), "Tout est fait.");
        assert_eq!(bilan_file(3, 1, 1), "Arrêté avant la fin : il reste 2 mises à jour.");
        assert_eq!(bilan_file(3, 2, 2), "Arrêté avant la fin : il reste 1 mise à jour.");
        assert!(bilan_file(3, 3, 2).starts_with("Une partie seulement") && bilan_file(0, 0, 0).is_empty());
    }

    #[test]
    fn travail_spotify() {
        crate::langue::forcer(None);
        assert_eq!(texte_spotify("Application dans Spotify (spicetify backup apply)"), "Application dans Spotify");
        assert_eq!(texte_spotify("Installation de Spotify avec WinGet (1 à 2 minutes)"), "Installation de Spotify avec WinGet (1 à 2 minutes)");
        // Seul un nettoyage encore en marche, et à l'étape des fichiers temporaires, fait attendre.
        let d = Dossier(Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("essai-nettoyage"));
        std::fs::create_dir_all(d.donnee("x").parent().unwrap()).unwrap();
        let ecrit = |s: String| {
            std::fs::write(d.donnee("nettoyage.txt"), s).unwrap();
            temp_occupe(&d)
        };
        let moi = std::process::id();
        assert!(ecrit(format!("PID {moi}\r\n")) && ecrit(format!("PID {moi}\r\n== Fichiers temporaires\r\n")));
        assert!(!ecrit(format!("PID {moi}\r\n== Fichiers temporaires\r\n== Corbeille\r\n")) && !ecrit(format!("PID {moi}\r\nFIN\r\n")) && !ecrit("PID 4\r\n".into()));
        let _ = std::fs::remove_dir_all(&d.0);
    }
}
