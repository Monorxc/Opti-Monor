//! Tout ce qui change le PC : « Appliquer les paramètres », un profil entier, ou un changement de mode. Une chose après l'autre, sans figer la fenêtre.
//! Un mode d'écran inconnu s'essaie 15 secondes : sans réponse, l'ancien revient. Un profil ne s'essaie pas : ses réglages marchaient quand il a été enregistré.
use super::*;
use crate::affichage::{self, Demande, Ecran};
use crate::eteints;
use crate::choix::{self, noter_avant, prevoir, regler_souris, taches, Bilan, Changement, Essai, Fiche, Ligne, Partie, Plan, SourisFaite, Tache, Valeur};
use crate::energie::{self, Alimentation};
use crate::moteur::{self, Effet, Reglages};
use crate::modes;
use crate::profil::{lire_pc, ranger_avant};
use std::collections::{HashSet, VecDeque};

/// Ce qui est en train d'être changé.
pub(super) struct Passage {
    /// Le profil qui retiendra les paramètres, ou celui qui s'applique.
    profil: String,
    changements: Vec<Changement>,
    pub lignes: Vec<Ligne>,
    /// Les services de lanceurs de jeux arrêtés ou lancés.
    pub lanceurs: Vec<Ligne>,
    effets: Vec<Effet>,
    /// Les réglages de Windows acceptés.
    reussis: HashSet<String>,
    /// Ce qui n'a pas pu être fait et le sera la prochaine fois.
    pub refaire: Vec<(Partie, String)>,
    a_faire: VecDeque<Tache>,
    fin: Fin,
}
enum Fin {
    /// « Appliquer les paramètres », puis ceci si tout a marché.
    Parametres(Option<Action>),
    /// Un profil entier.
    Profil(Box<Apres>),
    /// Des réglages de Windows, hors de tout profil.
    Reglages,
}
/// Ce qui vient d'être fait avant d'appliquer un profil, pour le compte rendu.
#[derive(Default)]
pub(super) struct Apres {
    /// La phrase qui le commence.
    pub debut: String,
    /// Ce qui a été fermé et rouvert, si le mode vient de changer.
    pub bilan: Option<crate::jeu::Bilan>,
    /// Appliqué tout seul, à cause d'un jeu : rien ne s'affiche par-dessus lui, pas même une demande d'autorisation.
    pub seul: Option<super::passer::Seul>,
}
impl Apres {
    pub fn debut(debut: String) -> Apres {
        Apres { debut, ..Default::default() }
    }
}
impl Passage {
    fn seul(&self) -> bool {
        matches!(&self.fin, Fin::Profil(a) if a.seul.is_some())
    }
    fn essaie(&self) -> bool {
        matches!(self.fin, Fin::Parametres(_))
    }
}
/// Ce que Windows est en train de changer sur un écran.
pub(super) enum Etape {
    Direct(Vec<Ligne>, Tache),
    Essai(Box<Essai>),
    Garder,
    /// Pourquoi le nouveau mode n'est pas gardé, s'il y a une raison.
    Revenir(String),
    Habituelle(String),
}
pub const OUVERTE: &str = "La version 1.11.3 est ouverte. Ferme-la d'abord : sinon elle remettrait ses propres choix.";

/// Ce que cette tâche devait remettre sur un écran.
fn cles(x: &Tache) -> Vec<(Partie, String)> {
    match x {
        Tache::Hdr { id, .. } => vec![(Partie::Hdr, id.clone())],
        Tache::Ecran { id, taille, hz } => taille.iter().map(|_| (Partie::Resolution, id.clone())).chain(hz.iter().map(|_| (Partie::Frequence, id.clone()))).collect(),
        _ => vec![],
    }
}

impl App {
    // --------------------------------------------------- Préparer ------

    pub(super) fn choisir(&mut self, p: Partie, id: String, v: Option<Valeur>) -> Result<()> {
        if let (Partie::Reglage, Some(x), Some(r)) = (p, &v, self.e.lu::<Reglages>()) {
            // Ce que Windows met du temps à dire est demandé tout de suite : la fenêtre d'avant « Appliquer » s'ouvrira sans attendre.
            if let Some(r) = r.catalogue.trouver(&id).filter(|r| x.texte() == "Active" && vrai(&r.v["Fonctions"])).cloned() {
                std::thread::spawn(move || moteur::preparer_fonctions(&r));
            }
        }
        if matches!(p, Partie::Souris | Partie::Dpi) && self.e.vue_active() && self.e.souris.modele().is_some_and(|s| s.integree) {
            return self.dire(&t("La souris est en mode mémoire intégrée : désactive-le dans G HUB."));
        }
        match (p, v) {
            (Partie::Resolution, v) => {
                self.fermer_volet()?;
                self.e.mettre(p, &id, v);
                self.e.suivre(&id);
            }
            (Partie::Hdr, v) => self.e.mettre(p, &id, v),
            (_, None) => self.e.mettre(p, &id, None),
            (_, Some(v)) => {
                self.e.basculer(p, &id, v);
                if p == Partie::Frequence {
                    self.e.suivre(&id);
                }
            }
        }
        self.taire()?;
        self.refaire()
    }
    pub(super) fn retirer_ecran(&mut self, id: String) -> Result<()> {
        for p in [Partie::Resolution, Partie::Frequence, Partie::Hdr] {
            self.e.mettre(p, &id, None);
        }
        self.taire()?;
        self.refaire()
    }
    /// Une valeur à soi, arrondie à ce que la souris accepte.
    pub(super) fn autre_dpi(&mut self) -> Result<()> {
        let Some(s) = self.e.souris.modele().cloned() else { return Ok(()) };
        let Some(lu) = self.e.dpi.parse::<i64>().ok().filter(|n| *n > 0) else { return self.dire(&t("Écris un nombre de DPI, par exemple 1600.")) };
        let dpi = s.dpi_proche(lu);
        self.e.dpi.clear();
        self.e.curseur = 0;
        if self.e.valeur(Partie::Dpi, "") != Some(Valeur::Nombre(dpi)) {
            self.choisir(Partie::Dpi, String::new(), Some(Valeur::Nombre(dpi)))?;
        }
        if dpi != lu {
            self.dire(&tf("%1 DPI n'existe pas sur cette souris : %2 est le plus proche.", &[&lu, &dpi]))?;
        }
        self.refaire()
    }
    /// Rend vrai si rien n'attend ; sinon demande quoi en faire, puis `ensuite`.
    pub(super) fn confirmer(&mut self, quoi: &str, ensuite: Action) -> Result<bool> {
        let Some(f) = self.e.question(quoi, ensuite) else { return Ok(true) };
        self.montrer_fiche(f)?;
        Ok(false)
    }
    pub(super) fn montrer_fiche(&mut self, f: Fiche) -> Result<()> {
        self.fiche_de = self.e.page;
        if self.ouvert == Some(Volet::Fiche) {
            // La même, un peu plus loin : elle ne se referme pas pour se rouvrir.
            let mut f = f;
            if self.e.fiche.titre == f.titre {
                f.ouverte = self.e.fiche.ouverte.min(f.feuilles.len().saturating_sub(1));
            } else {
                self.dedans.defile = 0.0;
                self.focus = None;
                self.volet_numero += 1;
            }
            self.e.fiche = f;
            return self.refaire();
        }
        self.fermer_volet()?;
        self.e.fiche = f;
        self.dedans.defile = 0.0;
        self.ouvrir_volet(Volet::Fiche, Rect::default())
    }

    // ------------------------------------------------- Le profil affiché ------

    /// Montre un profil. Rien ne change sur le PC.
    pub(super) fn voir(&mut self, id: String) -> Result<()> {
        self.fermer_volet()?;
        if mot(&self.e.profil_vu()["Id"]) == id || !self.confirmer("d'afficher un autre profil", Action::VoirProfil(id.clone()))? {
            return Ok(());
        }
        self.e.vu = Some(id);
        self.e.resultat.clear();
        self.e.tenir();
        self.taire()?;
        // Un onglet sans profil ne montrerait rien.
        if self.e.vu.is_some() && !self.e.page.a_profil() {
            return self.aller(Page::Souris);
        }
        self.refaire()
    }
    /// Il devient celui de son mode : appliqué tout de suite si c'est le mode du PC, sinon en y passant.
    pub(super) fn utiliser_vu(&mut self) -> Result<()> {
        let (m, id) = (self.e.mode_vu(), mot(&self.e.profil_vu()["Id"]));
        if m == self.e.mode() {
            return self.choisir_profil(m, id);
        }
        if !self.ecrire_choix(m, &id)? {
            return Ok(());
        }
        self.refaire()?;
        self.agir(Action::Passer(m), Rect::default())
    }
    /// Retient le profil choisi pour un mode. Rend faux si ça n'a pas marché ; c'est alors déjà dit.
    fn ecrire_choix(&mut self, m: Mode, id: &str) -> Result<bool> {
        let Some(d) = self.e.dossier.clone() else {
            self.sans_dossier()?;
            return Ok(false);
        };
        if ouverte_ailleurs() {
            self.dire(&t(OUVERTE))?;
            return Ok(false);
        }
        // Relu juste avant : la 1.11.3 a pu l'écrire depuis.
        self.e.vu = None;
        self.e.relire();
        self.e.profils.choisir(m, id);
        if let Err(x) = d.ecrire("profils.json", &self.e.profils.0) {
            self.e.relire();
            self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x]))?;
            self.refaire()?;
            return Ok(false);
        }
        Ok(true)
    }
    /// Le profil d'un mode. Il ne change rien au PC : la petite fenêtre montre ce qu'il changerait, et propose de l'appliquer.
    pub(super) fn choisir_profil(&mut self, m: Mode, id: String) -> Result<()> {
        self.fermer_volet()?;
        let deja = mot(&self.e.profils.choisi(m)["Id"]) == id;
        if deja && self.e.vue_active() {
            return Ok(());
        }
        if (m == self.e.mode() || !self.e.vue_active()) && !self.confirmer("de changer de profil", Action::ChoisirProfil(m, id.clone()))? {
            return Ok(());
        }
        if deja {
            self.e.vu = None; // les autres onglets suivent de nouveau le profil du PC
            return self.refaire();
        }
        if !self.ecrire_choix(m, &id)? {
            return Ok(());
        }
        self.taire()?;
        self.relire_pc(move |a| a.proposer(m, id))
    }
    /// Relit tout ce qu'un profil peut régler, puis fait la suite.
    pub(super) fn relire_pc(&mut self, ensuite: impl FnOnce(&mut App) -> Result<()> + Send + 'static) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
        let catalogue = self.e.lu::<Reglages>().map(|r| r.catalogue.clone());
        (self.e.occupe, self.e.phrase_occupe) = (true, String::new());
        self.messager.puis(move || lire_pc(&d, catalogue), move |a, pc| {
            a.e.occupe = false;
            match pc {
                Some(pc) => a.e.recevoir_pc(pc),
                None => return a.dire(&t("Windows n'a pas répondu.")),
            }
            ensuite(a)
        });
        self.refaire()
    }
    /// Ce que le profil qui vient d'être choisi changera.
    fn proposer(&mut self, m: Mode, id: String) -> Result<()> {
        let p = self.e.profils.choisi(m).clone();
        let nom = crate::langue::lire(&mot(&p["Nom"]));
        let lignes = self.e.apercu(&p);
        let effets = self.e.effets(&p);
        let lanceurs: Vec<Ligne> = self.e.ligne_lanceur(&p).into_iter().collect();
        let feuilles = modes::feuilles_apres(None, &lignes, &lanceurs, &effets, &[]);
        let vide = lignes.is_empty() && lanceurs.is_empty();
        let lignes = if feuilles.is_empty() { lignes } else { vec![] };
        if m == self.e.mode() {
            if vide {
                self.dire(&tf("Profil « %1 » : tout est déjà en place.", &[&nom]))?;
                return self.refaire();
            }
            return self.montrer_fiche(Fiche {
                titre: tf("Passer au profil « %1 »", &[&nom]),
                texte: t("Voici ce qui va changer sur ton PC."),
                lignes,
                feuilles,
                boutons: vec![(t("Plus tard"), false, Action::FermerVolet), (t("Appliquer maintenant"), true, Action::AppliquerProfil(id))],
                ..Default::default()
            });
        }
        let texte = if vide { tf("Il s'appliquera quand tu passeras en mode %1. Rien par rapport à maintenant.", &[&m.nom()]) } else { tf("Il s'appliquera quand tu passeras en mode %1. Voici ce qu'il changera.", &[&m.nom()]) };
        self.montrer_fiche(Fiche { titre: tf("Profil « %1 » choisi", &[&nom]), texte, lignes, feuilles, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], ..Default::default() })
    }

    // ------------------------------------------------------------ Garder ------

    /// Écrit des changements dans un profil, relu juste avant : la 1.11.3 ou un jeu ont pu l'écrire depuis. Rend faux si ça n'a pas marché ; c'est alors déjà dit.
    fn garder(&mut self, id: &str, c: &[Changement]) -> Result<bool> {
        let Some(d) = self.e.dossier.clone() else { return Ok(false) };
        self.e.relire();
        let fait = if choix::garder(&mut self.e.profils, id, c, &date_ici()) { d.ecrire("profils.json", &self.e.profils.0).map_err(|e| e.to_string()) } else { Err(t("Ce profil n'existe plus.")) };
        if let Err(x) = fait {
            self.e.relire();
            self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x]))?;
            return Ok(false);
        }
        Ok(true)
    }
    pub(super) fn sauver_dans(&mut self, id: String) -> Result<()> {
        if self.e.deja.contains(&id) {
            return Ok(());
        }
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        let c = self.e.a_sauver.clone();
        if self.garder(&id, &c)? {
            self.e.deja.push(id);
        }
        self.refaire()
    }

    // ---------------------------------------------------------- Appliquer ------

    /// `vu` : ce qui va changer dans Windows a déjà été montré.
    pub(super) fn appliquer(&mut self, ensuite: Option<Action>, vu: bool) -> Result<()> {
        let c = self.e.changements();
        if c.is_empty() || !self.e.libre() {
            return Ok(());
        }
        let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        if !vu && self.e.vue_active() && !self.e.demandes_de(&c).is_empty() {
            let f = self.e.fiche_avant(ensuite);
            return self.montrer_fiche(f);
        }
        self.fermer_volet()?;
        self.taire()?;
        self.e.relire();
        let profil = mot(&self.e.profil_vu()["Id"]);
        if !self.e.vue_active() {
            // Un autre profil que celui du PC : seul le profil change.
            if !self.garder(&profil, &c)? {
                return self.refaire();
            }
            self.e.oublier();
            let faits = if c.len() > 1 {
                tf("%1 changements gardés", &[&c.len()])
            } else {
                let l = c[0].ligne();
                tf("%1 : %2 → %3. Gardé", &[&l.nom, &l.avant, &l.apres])
            };
            let (nom, m) = (self.e.nom_vu(), self.e.mode_vu());
            let fin = if m != self.e.mode() { tf(", pour ton prochain passage en mode %1", &[&m.nom()]) } else { String::new() };
            self.dire(&format!("{}{fin}.", tf("%1 dans « %2 »", &[&faits, &nom])))?;
            self.refaire()?;
            return ensuite.map_or(Ok(()), |a| self.agir(a, Rect::default()));
        }
        if self.e.mode() == Mode::Jeu && !self.noter_avant(&d, &c)? {
            return Ok(());
        }
        let noms: Vec<String> = c.iter().map(Changement::nom).collect();
        self.e.phrase_occupe = tf("%1 : changement en cours...", &[&if noms.len() > 3 { tf("%1 changements", &[&noms.len()]) } else { noms.join(", ") }]);
        self.commencer(profil, c, Fin::Parametres(ensuite))
    }
    /// Retient ce qu'il y avait avant le jeu. Rend faux si ça n'a pas pu être écrit : le retour en Bureautique ne le remettrait pas, donc rien ne doit changer.
    fn noter_avant(&mut self, d: &Dossier, c: &[Changement]) -> Result<bool> {
        let mut p = Profils(self.e.profils.0.take());
        noter_avant(&mut p, c, self.e.souris.modele(), &self.e.ecrans, self.e.lu::<Alimentation>(), self.e.lu::<Reglages>());
        self.e.profils = p;
        if let Err(x) = d.ecrire("profils.json", &self.e.profils.0) {
            self.e.relire();
            self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x]))?;
            self.refaire()?;
            return Ok(false);
        }
        Ok(true)
    }
    /// « Appliquer maintenant » dans l'onglet Profils : le profil montré devient aussi celui de son mode.
    pub(super) fn employer_profil(&mut self, id: String) -> Result<()> {
        if !self.confirmer("d'appliquer ce profil", Action::EmployerProfil(id.clone()))? {
            return Ok(());
        }
        let Some(m) = self.e.profil(&id).map(|p| if p["Mode"] == "Jeu" { Mode::Jeu } else { Mode::Bureau }) else { return self.dire(&t("Ce profil n'existe plus.")) };
        if mot(&self.e.profils.choisi(m)["Id"]) != id && !self.ecrire_choix(m, &id)? {
            return Ok(());
        }
        self.e.vu = None;
        self.appliquer_profil(id, Apres::default())
    }
    /// Applique un profil au PC, relu juste avant. `apres` : ce qui vient déjà d'être fait.
    pub(super) fn appliquer_profil(&mut self, id: String, mut apres: Apres) -> Result<()> {
        self.fermer_volet()?;
        self.taire()?;
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        self.e.relire();
        self.relire_pc(move |a| {
            let Some(d) = a.e.dossier.clone() else { return Ok(()) };
            let Some(p) = a.e.profils.trouver(&id).map(|p| p.clone()) else { return a.dire(&t("Ce profil n'existe plus.")) };
            let nom = crate::langue::lire(&mot(&p["Nom"]));
            let mut voulus = a.e.demandes(&a.e.cible(&p));
            if let (Some(s), Some(r)) = (&mut apres.seul, a.e.lu::<Reglages>()) {
                // Windows réclamerait une autorisation en plein lancement du jeu.
                let admin = |id: &str| r.catalogue.trouver(id).is_some_and(|x| x.admin);
                s.laisses = voulus.iter().filter(|v| admin(&v.0)).filter_map(|v| r.catalogue.trouver(&v.0)).map(|x| x.nom_affiche()).collect();
                voulus.retain(|v| !admin(&v.0));
            }
            // Un réglage déjà bon, absent ou protégé n'est pas demandé à Windows.
            let c: Vec<Changement> = a.e.cible(&p).into_iter().filter(|c| c.partie != Partie::Reglage || voulus.iter().any(|v| v.0 == c.id)).collect();
            if p["Mode"] == "Jeu" && !a.noter_avant(&d, &c)? {
                return Ok(());
            }
            a.e.phrase_occupe = tf("Profil « %1 » : changement en cours...", &[&nom]);
            let lanceur = super::passer::tache_lanceur(&p, apres.seul.is_some());
            if p["Mode"] != "Jeu" {
                a.e.lanceur_actif.clear();
            }
            a.commencer_avec(id, c, Fin::Profil(Box::new(apres)), lanceur)
        })
    }
    /// Change des réglages de Windows, et rien d'autre.
    pub(super) fn regler_windows(&mut self, demandes: Vec<moteur::Demande>) -> Result<()> {
        self.fermer_volet()?;
        self.taire()?;
        if demandes.is_empty() {
            return Ok(());
        }
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        let c: Vec<Changement> = demandes.into_iter().map(|(id, v)| Changement { partie: Partie::Reglage, titre: self.e.titre_de(Partie::Reglage, &id).unwrap_or_default(), depart: self.e.actuelle(Partie::Reglage, &id), id, valeur: Some(Valeur::Texte(v.cle().into())), suivie: false }).collect();
        self.e.phrase_occupe = tf("%1 : changement en cours...", &[&if c.len() > 3 { tf("%1 changements", &[&c.len()]) } else { c.iter().map(Changement::nom).collect::<Vec<_>>().join(", ") }]);
        let profil = mot(&self.e.profil_actif()["Id"]);
        self.commencer(profil, c, Fin::Reglages)
    }
    fn finir_reglages(&mut self, p: Passage) -> Result<()> {
        let mut texte = match p.reussis.len() {
            0 => t(if p.effets.iter().any(Effet::change) { "Appliqué en partie." } else { "Aucun changement appliqué." }),
            1 => t("1 changement appliqué."),
            n => tf("%1 changements appliqués.", &[&n]),
        };
        let mut v = vec![];
        if let Some(r) = self.e.lu::<Reglages>() {
            if !r.redemarrer.is_empty() {
                texte += &tf(" Redémarre le PC pour finir : %1.", &[&r.noms(r.catalogue.tous().filter(|x| r.redemarrer.contains(&x.id)).map(|x| x.id.clone()))]);
            }
            // Ces réglages peuvent aussi suivre un profil : celui du mode en cours, ou un autre.
            v = p.changements.iter().filter(|c| p.reussis.contains(&c.id) && r.lu(&c.id).net() && r.catalogue.trouver(&c.id).is_some_and(|x| x.profil())).map(|c| Changement { valeur: Some(Valeur::Texte(r.lu(&c.id).cle().into())), ..c.clone() }).collect();
        }
        let deja = v.iter().all(|c| choix::valeur_profil(self.e.profil_actif(), Partie::Reglage, &c.id) == c.valeur);
        let sauver = !v.is_empty();
        if sauver {
            (self.e.resultat, self.e.a_sauver, self.e.deja) = (texte.clone(), v, if deja { vec![p.profil] } else { vec![] });
        } else {
            self.dire(&texte)?;
        }
        let feuilles = moteur::feuilles(&p.lignes, &p.effets);
        let lignes = if feuilles.is_empty() { p.lignes } else { vec![] };
        self.montrer_fiche(Fiche { titre: t("Réglages appliqués"), texte, lignes, feuilles, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], sauver, ..Default::default() })
    }
    fn commencer(&mut self, profil: String, c: Vec<Changement>, fin: Fin) -> Result<()> {
        self.commencer_avec(profil, c, fin, None)
    }
    fn commencer_avec(&mut self, profil: String, c: Vec<Changement>, fin: Fin, de_plus: Option<Tache>) -> Result<()> {
        self.e.resultat.clear();
        if matches!(fin, Fin::Reglages) {
            // Le reste attend toujours « Appliquer les paramètres ».
            self.e.attente.retain(|x| x.partie != Partie::Reglage || !c.iter().any(|c| c.id == x.id));
            self.e.tenir();
        } else {
            self.e.oublier(); // les onglets montrent de nouveau l'état réel, qui va changer
        }
        self.passage = Some(Passage { profil, a_faire: taches(&c).into_iter().chain(de_plus).collect(), changements: c, lignes: vec![], lanceurs: vec![], effets: vec![], reussis: HashSet::new(), refaire: vec![], fin });
        self.avancer()
    }
    /// Un travail à part du passage ; `noter` range ce qu'il a donné, puis la suite se fait.
    pub(super) fn etape<T: Send + 'static>(&mut self, f: impl FnOnce(&Messager) -> T + Send + 'static, noter: impl FnOnce(&mut Etat, &mut Passage, Option<T>) + Send + 'static) -> Result<()> {
        self.e.occupe = true;
        let m = self.messager.clone();
        self.messager.puis(move || f(&m), move |a, r| {
            a.e.occupe = false;
            a.relire_souris |= a.lit_souris; // ce qui est en route a pu être lu avant ce changement
            if let Some(p) = &mut a.passage {
                noter(&mut a.e, p, r);
            }
            a.avancer()
        });
        self.refaire()
    }
    /// La suite de ce qui est à faire.
    fn avancer(&mut self) -> Result<()> {
        loop {
            let Some(p) = &mut self.passage else { return self.refaire() };
            let (essaie, seul) = (p.essaie(), p.seul());
            let Some(tache) = p.a_faire.pop_front() else { return self.terminer() };
            let id = match &tache {
                Tache::Souris { hz, dpi } => {
                    let (hz, dpi) = (*hz, *dpi);
                    return self.etape(move |_| regler_souris(hz, dpi), move |e, p, r| {
                        let r = r.unwrap_or(SourisFaite { lignes: vec![Ligne::souci(t("Souris"), t("Windows n'a pas répondu."))], lue: souris::Souris::Inconnue, refaire: vec![Partie::Souris, Partie::Dpi] });
                        // Sans G HUB, inutile de le redire à chaque jeu.
                        let muette = seul && matches!(r.lue, souris::Souris::Absente);
                        e.souris = r.lue;
                        p.lignes.extend(r.lignes.into_iter().filter(|_| !muette));
                        p.refaire.extend(r.refaire.into_iter().map(|x| (x, String::new())));
                    });
                }
                Tache::Alimentation(v) => {
                    let v = v.clone();
                    // Un portable a un mode pour le secteur et un pour la batterie : au retour, il faut celui du moment où le jeu a été lancé.
                    let profil = liste(&self.e.profils.0["Liste"]).into_iter().find(|x| mot(&x["Id"]) == p.profil);
                    let secteur = profil.filter(|x| !essaie && x["Mode"] != "Jeu").map(|_| mot(&self.e.profils.0["Avant"]["Alimentation"]["Secteur"]));
                    let profil_mode = profil.is_some_and(|x| vrai(&x["Alimentation"]["Mode"]));
                    return self.etape(move |_| energie::mettre(&v, secteur.as_deref(), profil_mode), |e, p, r| {
                        let Some(r) = r else { return p.lignes.push(Ligne::souci(t("Alimentation"), t("Windows n'a pas répondu : rien n'a été changé."))) };
                        if let Some(a) = r.lu {
                            e.poser(a);
                        }
                        p.lignes.extend(r.lignes);
                        p.refaire.extend(r.refaire.into_iter().map(|k| (Partie::Alimentation, k)));
                    });
                }
                Tache::Reglages(v) => {
                    let (Some(d), Some(r)) = (self.e.dossier.clone(), self.e.lu::<Reglages>().cloned()) else { continue };
                    let v = v.clone();
                    let demandes: Vec<String> = v.iter().map(|x| x.0.clone()).collect();
                    return self.etape(
                        move |m| {
                            moteur::changer(&d, &r, &v, &mut |s| {
                                m.suite(move |a| {
                                    a.e.phrase_occupe = s;
                                    a.refaire()
                                })
                            })
                        },
                        move |e, p, r| {
                            let Some(r) = r else { return p.refaire.extend(demandes.into_iter().map(|id| (Partie::Reglage, id))) };
                            p.lignes.extend(r.lignes());
                            p.reussis = r.reussis().into_iter().map(String::from).collect();
                            p.refaire.extend(demandes.into_iter().filter(|id| !p.reussis.contains(id)).map(|id| (Partie::Reglage, id)));
                            p.effets = r.effets;
                            e.poser(r.lus);
                        },
                    );
                }
                Tache::Lanceur(id) => {
                    let id = id.clone();
                    return self.etape_lanceur(id);
                }
                Tache::Hdr { id, .. } | Tache::Ecran { id, .. } => id.clone(),
            };
            let Some(e) = self.e.ecran(&id).cloned() else {
                p.refaire.extend(cles(&tache)); // débranché : à remettre quand il reviendra
                continue;
            };
            if seul && e.temporaire {
                // Plein écran exclusif : changer la fréquence rendrait la résolution du jeu définitive, et pourrait le faire quitter le plein écran.
                p.refaire.extend(cles(&tache));
                if !p.lignes.iter().any(|l| l.nom == e.titre) {
                    p.lignes.push(Ligne::souci(e.titre.clone(), t("Le jeu règle lui-même cet écran : rien n'y a été changé.")));
                }
                continue;
            }
            let (soucis, plan) = prevoir(&tache, &e, self.e.habituelle(&id));
            p.lignes.extend(soucis);
            return match plan {
                Plan::Rien => continue,
                Plan::Hdr(oui, l) => self.demander(Etape::Direct(vec![l], tache), move || affichage::regler_hdr(&e.sortie, oui)),
                Plan::Direct(d, l) => self.demander(Etape::Direct(l, tache), move || affichage::appliquer(&d, 1)),
                Plan::Essayer(x) if essaie => {
                    let d = Demande { garder: false, ..x.nouvelle.clone() };
                    self.demander(Etape::Essai(Box::new(x)), move || affichage::appliquer(&d, 1))
                }
                Plan::Essayer(x) => self.demander(Etape::Direct(x.lignes, tache), move || affichage::appliquer(&x.nouvelle, 1)),
            };
        }
    }
    /// Demande un changement à Windows, à part, puis relit les écrans.
    fn demander(&mut self, etape: Etape, f: impl FnOnce() -> std::result::Result<(), String> + Send + 'static) -> Result<()> {
        self.e.occupe = true;
        self.etape = Some(etape);
        self.messager.puis(
            move || {
                let r = f();
                (r, affichage::lire())
            },
            |a, r| {
                let (r, v) = r.unwrap_or_else(|| (Err(t("Windows n'a pas répondu.")), vec![]));
                a.ecran_change(r, v)
            },
        );
        self.refaire()
    }
    fn ecran_change(&mut self, r: std::result::Result<(), String>, v: Vec<Ecran>) -> Result<()> {
        self.e.occupe = false;
        if !v.is_empty() {
            self.e.recevoir_ecrans(v);
        }
        let mut noter = |l: Vec<Ligne>, encore: Vec<(Partie, String)>| {
            if let Some(p) = &mut self.passage {
                p.lignes.extend(l);
                p.refaire.extend(encore);
            }
        };
        let rate = |l: &[Ligne], souci: String| vec![Ligne::souci(l.first().map(|l| l.nom.clone()).unwrap_or_default(), souci)];
        match (self.etape.take(), r) {
            (Some(Etape::Direct(l, _)), Ok(())) => noter(l, vec![]),
            (Some(Etape::Direct(l, tache)), Err(x)) => noter(rate(&l, x), cles(&tache)),
            (Some(Etape::Essai(x)), Ok(())) => {
                self.e.essai = Some(*x);
                self.armer(T_ESSAI, 1000);
                self.fermer_volet()?;
                self.refaire()?;
                // Le premier bouton est « Revenir » : Entrée ou Échap suffisent, même si l'écran se voit mal.
                return self.viser_clavier(Quoi::Pied, 0);
            }
            (Some(Etape::Essai(x)), Err(e)) => noter(rate(&x.lignes, e), vec![]),
            (Some(Etape::Garder), Ok(())) => {
                if let Some(x) = self.e.essai.take() {
                    noter(x.lignes, vec![]);
                }
            }
            (Some(Etape::Garder), Err(x)) => return self.revenir_essai(x), // Windows ne veut pas le garder : ne pas rester entre les deux
            (Some(Etape::Revenir(raison)), r) => {
                if let Some(x) = self.e.essai.take() {
                    let retour = match r {
                        Ok(()) => tf("retour à %1.", &[&x.avant]),
                        Err(e) => tf("retour à %1 impossible : %2", &[&x.avant, &e]),
                    };
                    noter(rate(&x.lignes, if raison.is_empty() { retour } else { format!("{}, {retour}", raison.trim_end_matches('.')) }), vec![]);
                }
            }
            (Some(Etape::Habituelle(titre)), r) => {
                if let Err(x) = r {
                    self.soucis.push(tf("%1 : %2", &[&titre, &x]));
                }
                return self.habituelle_suivante();
            }
            (None, _) => {}
        }
        self.focus = None;
        self.avancer()
    }
    fn terminer(&mut self) -> Result<()> {
        let Some(mut p) = self.passage.take() else { return Ok(()) };
        self.e.phrase_occupe.clear();
        match std::mem::replace(&mut p.fin, Fin::Parametres(None)) {
            Fin::Parametres(ensuite) => self.finir_parametres(p, ensuite),
            Fin::Profil(apres) => self.finir_profil(p, *apres),
            Fin::Reglages => self.finir_reglages(p),
        }
    }
    fn nom_profil(&self, id: &str) -> String {
        liste(&self.e.profils.0["Liste"]).into_iter().find(|x| mot(&x["Id"]) == id).map(|x| crate::langue::lire(&mot(&x["Nom"]))).unwrap_or_default()
    }
    fn finir_parametres(&mut self, p: Passage, ensuite: Option<Action>) -> Result<()> {
        // Un réglage de Windows accepté est fait, même s'il attend un redémarrage.
        let faits: Vec<&Changement> = p.changements.iter().filter(|c| if c.partie == Partie::Reglage { p.reussis.contains(&c.id) } else { self.e.en_place(c) }).collect();
        let nombre = faits.len();
        let r = self.e.lu::<Reglages>();
        // Un réglage qui vaut pour tout le PC ne se garde dans aucun profil.
        let a_profil = |c: &&Changement| c.partie != Partie::Reglage || r.and_then(|r| r.catalogue.trouver(&c.id)).is_some_and(|r| r.profil());
        let mut gardes: Vec<Changement> = faits.iter().copied().filter(a_profil).cloned().collect();
        let redemarrer = r.map(|r| r.noms(faits.iter().filter(|c| c.partie == Partie::Reglage && r.redemarrer.contains(&c.id)).map(|c| c.id.clone()))).unwrap_or_default();
        if !gardes.is_empty() && !self.garder(&p.profil, &gardes)? {
            gardes.clear(); // le PC a changé, mais pas le profil : c'est dit
        }
        let nom = self.nom_profil(&p.profil);
        let (texte, fiche) = Bilan { demandes: p.changements.len(), faits: nombre, gardes: gardes.len(), lignes: &p.lignes, effets: &p.effets, profil: &nom, redemarrer: &redemarrer }.dire();
        if gardes.is_empty() {
            self.dire(&texte)?;
        } else {
            (self.e.resultat, self.e.a_sauver, self.e.deja) = (texte, gardes, vec![p.profil]);
        }
        self.refaire()?;
        if let Some(a) = ensuite.filter(|_| nombre == p.changements.len()) {
            return self.agir(a, Rect::default());
        }
        fiche.map_or(Ok(()), |f| self.montrer_fiche(f))
    }
    fn finir_profil(&mut self, p: Passage, apres: Apres) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return Ok(()) };
        self.e.relire();
        let en_jeu = self.e.profil(&p.profil).is_some_and(|x| x["Mode"] == "Jeu");
        if !en_jeu {
            ranger_avant(&mut self.e.profils, &p.refaire);
            if let Err(x) = d.ecrire("profils.json", &self.e.profils.0) {
                self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x]))?;
            }
        }
        let toutes = || p.lignes.iter().chain(&p.lanceurs);
        let faits = toutes().filter(|l| !l.apres.is_empty()).count();
        let bilan = match (faits, toutes().count()) {
            (0, 0) => t("tout est déjà en place"),
            (0, _) => t("rien n'a pu être changé"),
            (1, _) => t("1 modification"),
            (n, _) => tf("%1 modifications", &[&n]),
        };
        let nom = self.nom_profil(&p.profil);
        if let Some(s) = &apres.seul {
            self.finir_seul(&d, &p, s, &apres.debut, en_jeu, &nom); // avant de relire : la partie est peut-être finie
            self.e.relire();
        }
        self.dire(tf("%1 Profil « %2 » : %3.", &[&apres.debut, &nom, &bilan]).trim())?;
        if apres.seul.is_some() {
            return self.refaire();
        }
        // En jeu : les applis que la Bureautique rouvrira.
        let rouvertes: Vec<String> = crate::jeu::suspendu(&d).map(|s| s.applis.iter().map(|a| mot(&a["Nom"])).collect()).unwrap_or_default();
        let feuilles = modes::feuilles_apres(apres.bilan.as_ref(), &p.lignes, &p.lanceurs, &p.effets, &rouvertes);
        let titre = tf("Profil « %1 » appliqué", &[&nom]);
        if apres.bilan.is_some() {
            modes::garder_dernier(&d, &titre, &apres.debut, &feuilles);
            self.e.relire();
        }
        let blocs = if p.lignes.is_empty() && feuilles.is_empty() { super::passer::rien() } else { vec![] };
        self.montrer_fiche(Fiche {
            titre,
            texte: apres.debut,
            lignes: if feuilles.is_empty() { p.lignes } else { vec![] },
            blocs,
            feuilles,
            boutons: vec![(t("Fermer"), false, Action::FermerVolet)],
            ..Default::default()
        })
    }

    // ------------------------------------------------- L'essai d'un écran ------

    pub(super) fn seconde_essai(&mut self) -> Result<()> {
        let Some(x) = &mut self.e.essai else { return Ok(self.arreter(T_ESSAI)) };
        if self.e.occupe {
            return Ok(());
        }
        x.secondes = x.secondes.saturating_sub(1);
        if x.secondes == 0 { self.revenir_essai(String::new()) } else { self.refaire() }
    }
    pub(super) fn revenir_essai(&mut self, raison: String) -> Result<()> {
        let Some(x) = self.e.essai.as_ref().filter(|_| !self.e.occupe) else { return Ok(()) };
        let d = x.ancienne.clone();
        self.arreter(T_ESSAI);
        self.demander(Etape::Revenir(raison), move || affichage::appliquer(&d, 4))
    }
    pub(super) fn garder_essai(&mut self) -> Result<()> {
        let Some(x) = self.e.essai.as_ref().filter(|_| !self.e.occupe) else { return Ok(()) };
        let d = x.nouvelle.clone();
        self.arreter(T_ESSAI);
        self.demander(Etape::Garder, move || affichage::appliquer(&d, 1))
    }
    /// La fenêtre veut se fermer. Rend faux s'il faut attendre.
    pub fn fermeture(&mut self) -> Result<bool> {
        if self.e.occupe {
            self.dire(&t("Encore un instant : un changement est en cours."))?;
            return Ok(false);
        }
        if let Some(x) = self.e.essai.take() {
            let _ = affichage::appliquer(&x.ancienne, 1); // pas de fenêtre pour répondre : l'ancien mode revient avant de partir
            return Ok(true);
        }
        if !self.confirmer("de fermer", Action::Fermer)? {
            return Ok(false);
        }
        for p in self.e.onglets.iter().map(|o| o.0).collect::<Vec<_>>() {
            let mut f = None;
            self.onglet(p, |o, c| f = o.fermer(c))?;
            if let Some(f) = f {
                self.montrer_fiche(f)?;
                self.fiche_de = p;
                return Ok(false);
            }
        }
        Ok(true)
    }

    // --------------------------------------------- Les fréquences habituelles ------

    pub(super) fn en_faire_l_habituelle(&mut self, id: String) -> Result<()> {
        let (Some(e), Some(d)) = (self.e.ecran(&id).cloned(), self.e.dossier.clone()) else { return Ok(()) };
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        let mut v = d.lire("ecrans.json");
        if !v.is_object() {
            v = json!({});
        }
        // Les écrans encore jamais notés le sont aussi, comme le ferait la 1.11.3.
        for (id, hz) in &self.e.habituelles {
            if v[id.as_str()].is_null() {
                v[id.as_str()] = json!(hz);
            }
        }
        v[id.as_str()] = json!(e.frequence);
        if let Err(x) = d.ecrire("ecrans.json", &v) {
            return self.dire(&tf("Ce choix n'a pas pu être gardé : %1", &[&x]));
        }
        self.e.habituelles.insert(id, e.frequence);
        self.dire(&tf("%1 : %2 Hz est maintenant la fréquence habituelle.", &[&e.titre, &e.frequence]))?;
        self.refaire()
    }
    pub(super) fn remettre_habituelles(&mut self) -> Result<()> {
        self.e.attente.retain(|c| c.partie != Partie::Frequence);
        self.e.resultat.clear();
        self.e.tenir();
        self.a_remettre = self.e.a_remettre().into();
        self.soucis.clear();
        self.e.phrase_occupe = String::new();
        self.habituelle_suivante()
    }
    fn habituelle_suivante(&mut self) -> Result<()> {
        let Some((_, titre, d)) = self.a_remettre.pop_front() else {
            let s = if self.soucis.is_empty() { t("Tes écrans sont à leur fréquence habituelle.") } else { self.soucis.join(" ") };
            self.dire(&s)?;
            return self.refaire();
        };
        self.demander(Etape::Habituelle(titre), move || affichage::appliquer(&d, 1))
    }

    // ------------------------------------------------- Éteindre un seul écran ------

    pub(super) fn allumer_ecran(&mut self, id: String, oui: bool) -> Result<()> {
        let nom = if oui { self.e.eteints.iter().find(|x| x.id == id).map(|x| x.nom.clone()) } else { self.e.ecran(&id).map(|x| x.nom.clone()) };
        let Some(nom) = nom else { return Ok(()) };
        self.e.occupe = true;
        self.e.phrase_occupe = String::new();
        self.messager.puis(
            move || {
                let r = if oui { eteints::rallumer(&id) } else { eteints::eteindre(&id) };
                (id, r, affichage::lire(), eteints::lire())
            },
            move |a, r| {
                a.e.occupe = false;
                let r = match r {
                    Some((id, r, v, eteints)) => {
                        // Ce qui attendait « Appliquer » pour lui ne se voit plus : ne pas le laisser dans le bandeau.
                        if !oui && r.is_ok() {
                            a.e.attente.retain(|c| c.id != id);
                            a.e.tenir();
                        }
                        if !v.is_empty() {
                            a.e.recevoir_ecrans(v);
                            a.e.eteints = eteints;
                        }
                        r
                    }
                    None => Err(t("Windows n'a pas répondu.")),
                };
                a.focus = None;
                a.dire(&match r {
                    Ok(()) => tf(if oui { "%1 est rallumé." } else { "%1 est éteint : il est sorti du bureau." }, &[&nom]),
                    Err(x) => tf("%1 : %2", &[&nom, &x]),
                })?;
                a.refaire()
            },
        );
        self.refaire()
    }

    // --------------------------------------------------------------- G HUB ------

    pub(super) fn demarrer_ghub(&mut self) -> Result<()> {
        let exe = souris::ghub().display().to_string();
        if let Err(x) = effet(&format!("ouvrir {exe} --minimized"), || systeme::ouvrir(&exe, "--minimized")) {
            return self.dire(&tf("Impossible de démarrer G HUB : %1", &[&x]));
        }
        self.e.attente_ghub = 40;
        self.armer(T_GHUB, 1000);
        self.dire(&t("Démarrage de G HUB..."))?;
        self.refaire()
    }
    pub(super) fn seconde_ghub(&mut self) -> Result<()> {
        self.e.attente_ghub = self.e.attente_ghub.saturating_sub(1);
        let prete = self.e.souris_prete();
        if !prete && self.e.attente_ghub > 0 {
            if self.e.attente_ghub % 2 == 0 {
                self.lire_souris();
            }
            return Ok(());
        }
        self.e.attente_ghub = 0;
        self.arreter(T_GHUB);
        if prete { self.taire()? } else { self.dire(&t("G HUB est lancé, mais aucune souris ne répond."))? }
        self.refaire()
    }
}
