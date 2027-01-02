//! L'enchaînement d'un changement de mode : la fenêtre des choix, ce qui se ferme et se rouvre, puis le profil. Et le même profil appliqué tout seul quand un jeu s'ouvre.
use super::appliquer::Apres;
use super::*;
use crate::automatique::{self, Demande as DemandeJeu, Partie as Jouee, ESSAIS};
use crate::choix::{Fiche, Ligne, Tache};
use crate::jeu::{self, Bilan};
use crate::modes::{self, Choix as Interrupteur, Lanceur, Lecture, Sens};
use crate::moteur::Reglages;
use crate::onglets::{Bloc, Ton};
use crate::pc::Rendu;
use crate::profil::lire_pc;

/// Un changement de mode qui se prépare.
pub(super) struct Prepare {
    mode: Mode,
    /// Le profil de ce mode.
    profil: String,
    /// Des applis sont à rouvrir ou des services à relancer.
    retour: bool,
    lecture: Option<Lecture>,
    choix: Vec<Interrupteur>,
    lignes: Vec<Ligne>,
    effets: Vec<crate::moteur::Effet>,
    /// Une fenêtre annulée puis rouverte : la réponse de l'ancienne ne compte plus.
    tour: u32,
}
/// Un profil qui s'applique tout seul : le jeu, et ce qui demanderait une autorisation, laissé comme il est.
#[derive(Clone)]
pub(super) struct Seul {
    pub jeu: String,
    pub laisses: Vec<String>,
}

impl App {
    /// Un travail à part ; les boutons attendent. `phrase` : ce qui est dit pendant ce temps.
    pub(super) fn travail<T: Send + 'static>(&mut self, phrase: String, f: impl FnOnce(&Messager) -> T + Send + 'static, ensuite: impl FnOnce(&mut App, Option<T>) -> Result<()> + Send + 'static) -> Result<()> {
        (self.e.occupe, self.e.phrase_occupe) = (true, phrase);
        let m = self.messager.clone();
        self.messager.puis(move || f(&m), move |a, r| {
            (a.e.occupe, a.e.phrase_occupe) = (false, String::new());
            ensuite(a, r)
        });
        self.refaire()
    }

    // ------------------------------------------------------- La fenêtre ------

    /// Le point d'entrée des deux boutons de mode.
    pub(super) fn passer(&mut self, m: Mode) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
        if !self.confirmer("de changer de mode", Action::Passer(m))? {
            return Ok(());
        }
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        self.e.relire();
        let p = self.e.profils.choisi(m).clone();
        let id = mot(&p["Id"]);
        if m == Mode::Jeu && self.e.situation.en_jeu {
            return self.appliquer_profil(id, Apres::debut(t("Le Mode Jeu est déjà actif.")));
        }
        let Some(config) = modes::config(&d) else { return self.dire(&t("La liste des applis (Config.psd1) contient une erreur de saisie. Corrige-la avec « Modifier la liste », en bas de l'accueil.")) };
        self.e.config = config.clone();
        let retour = self.e.situation.en_jeu || self.e.situation.a_rouvrir;
        let tour = self.prepare.as_ref().map_or(0, |p| p.tour) + 1;
        self.prepare = Some(Prepare { mode: m, profil: id, retour, lecture: None, choix: vec![], lignes: vec![], effets: vec![], tour });
        self.taire()?;
        // La fenêtre s'ouvre tout de suite et se remplit dès que Windows a répondu. La fermer entre-temps annule tout.
        self.montrer_fiche(Fiche {
            titre: modes::titre(m, retour),
            texte: t("Je regarde ce qui est ouvert sur ton PC..."),
            feuilles: modes::feuilles_vides(m == Mode::Jeu || retour),
            ouverte: 1,
            boutons: Self::boutons_passage(m, retour),
            attend: true,
            ..Default::default()
        })?;
        let catalogue = self.e.lu::<Reglages>().map(|r| r.catalogue.clone());
        let lanceur = mot(&p["Lanceur"]);
        self.messager.puis(
            move || std::thread::scope(|s| {
                let l = s.spawn(|| modes::lecture(&d, &config, m, &lanceur));
                let pc = lire_pc(&d, catalogue);
                l.join().ok().map(|l| (pc, l))
            }),
            move |a, r| a.passage_lu(tour, r.flatten()),
        );
        Ok(())
    }
    fn boutons_passage(m: Mode, retour: bool) -> Vec<(String, bool, Action)> {
        vec![(t("Annuler"), false, Action::FermerVolet), (modes::bouton(m, retour), true, Action::Mode("valider", Value::Null))]
    }
    /// La fenêtre de ce passage est-elle encore devant ?
    fn passage_ouvert(&self, tour: u32) -> bool {
        self.ouvert == Some(Volet::Fiche) && self.prepare.as_ref().is_some_and(|p| p.tour == tour && self.e.fiche.titre == modes::titre(p.mode, p.retour))
    }
    fn passage_lu(&mut self, tour: u32, r: Option<(crate::profil::Pc, Lecture)>) -> Result<()> {
        if !self.passage_ouvert(tour) || self.e.occupe {
            return Ok(()); // annulé, ou une autre fenêtre l'a remplacée
        }
        let Some((pc, l)) = r else {
            self.fermer_volet()?;
            return self.dire(&t("Windows n'a pas répondu."));
        };
        self.e.recevoir_pc(pc);
        let Some(x) = &mut self.prepare else { return Ok(()) };
        let Some(p) = self.e.profil(&x.profil).cloned() else { return Ok(()) };
        (x.lignes, x.effets) = (self.e.apercu(&p), self.e.effets(&p));
        x.choix = modes::choix(x.mode, &p, &l);
        let rien = x.choix.is_empty();
        if x.mode == Mode::Jeu {
            x.choix.extend(modes::pauses(&p, &l));
        }
        x.lecture = Some(l);
        if rien {
            return self.valider_passage(); // rien à choisir
        }
        self.montrer_passage()
    }
    fn montrer_passage(&mut self) -> Result<()> {
        let Some(x) = &self.prepare else { return Ok(()) };
        let (Some(p), Some(l)) = (self.e.profil(&x.profil), &x.lecture) else { return Ok(()) };
        let change = x.mode == Mode::Jeu || x.retour;
        let f = Fiche {
            titre: modes::titre(x.mode, x.retour),
            texte: modes::texte(x.mode, p, &x.choix, x.retour),
            feuilles: modes::feuilles_avant(x.mode, &x.choix, l, &x.lignes, &x.effets, change),
            ouverte: 1,
            boutons: Self::boutons_passage(x.mode, x.retour),
            ..Default::default()
        };
        self.montrer_fiche(f)
    }

    // ---------------------------------------------------- Ce que la fenêtre demande ------

    pub(super) fn mode_agir(&mut self, quoi: &str, v: &Value) -> Result<()> {
        let n = v.as_u64().unwrap_or(0) as usize;
        match quoi {
            "choix" | "tous" | "maximum" => {
                let Some(x) = &mut self.prepare else { return Ok(()) };
                if quoi == "tous" {
                    modes::toucher_lanceurs(&mut x.choix, vrai(v));
                } else if quoi == "maximum" {
                    modes::toucher_maximum(&mut x.choix, vrai(v));
                } else if let Some(c) = x.choix.get(n) {
                    let oui = !c.coche;
                    modes::toucher(&mut x.choix, n, oui);
                }
                self.montrer_passage()
            }
            "valider" => self.valider_passage(),
            "lanceurs" => self.voir_lanceurs(),
            "lanceur" => {
                if let Some(l) = self.lanceurs.get_mut(n) {
                    l.coche = !l.coche;
                }
                self.montrer_lanceurs()
            }
            "fermer-lanceurs" => self.fermer_lanceurs(),
            "dernier" => {
                let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
                let Some((titre, texte, feuilles)) = modes::dernier(&d) else { return self.dire(&t("Le dernier changement de mode est illisible.")) };
                self.montrer_fiche(Fiche { titre, texte, feuilles, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], ..Default::default() })
            }
            // Le changement automatique vient d'être coupé pendant un jeu : la Bureautique revient.
            "coupe" => {
                let id = mot(&self.e.profils.choisi(Mode::Bureau)["Id"]);
                self.appliquer_profil(id, Apres::debut(t("Changement automatique coupé.")))
            }
            // Un profil de plus, depuis la fenêtre « Sauvegarder dans un profil ».
            "nouveau" => {
                let premier = self.e.nouveau.is_none();
                self.e.nouveau = Some(match v.as_str() {
                    Some("Jeu") => Mode::Jeu,
                    Some(_) => Mode::Bureau,
                    None => self.e.mode(),
                });
                if premier {
                    self.e.champs.insert(volets::PROFIL_NEUF, String::new());
                    return self.agir(Action::Saisir(Champ::Libre(volets::PROFIL_NEUF)), Rect::default());
                }
                self.refaire()
            }
            "nouveau-annuler" => {
                self.e.nouveau = None;
                self.finir_saisie()
            }
            "nouveau-creer" => self.creer_ici(),
            _ => Ok(()),
        }
    }
    pub(super) fn creer_ici(&mut self) -> Result<()> {
        let (Some(m), Some(d)) = (self.e.nouveau, self.e.dossier.clone()) else { return Ok(()) };
        let nom: String = self.e.champ(volets::PROFIL_NEUF).trim().chars().filter(|x| !x.is_control()).take(crate::partage::NOM_MAXI).collect();
        if let Some(x) = self.e.erreur_nom(&nom, m, "") {
            return self.dire(&x);
        }
        let catalogue = self.e.lu::<Reglages>().map(|r| r.catalogue.clone());
        self.travail(t("Lecture de ton PC..."), move |_| lire_pc(&d, catalogue), move |a, r| {
            let Some(pc) = r else { return a.dire(&t("Windows n'a pas répondu.")) };
            a.e.recevoir_pc(pc);
            match a.e.changer_profils(|e| e.ajouter_profil(&nom, m)) {
                Ok(id) => a.e.deja.push(id),
                Err(x) => return a.dire(&x),
            }
            a.e.nouveau = None;
            a.finir_saisie()?;
            a.dire(&tf("Profil « %1 » créé avec tes réglages actuels. Pour l'utiliser, choisis-le à l'accueil.", &[&nom]))
        })
    }

    // ------------------------------------------------------- Le changement ------

    fn valider_passage(&mut self) -> Result<()> {
        let (Some(d), Some(x)) = (self.e.dossier.clone(), self.prepare.take()) else { return Ok(()) };
        self.fermer_volet()?;
        if ouverte_ailleurs() {
            return self.dire(&t(OUVERTE));
        }
        if x.choix.iter().any(|c| c.change) {
            let fait = self.e.changer_profils(|e| e.profils.trouver(&x.profil).map(|p| modes::retenir(p, &x.choix)));
            if let Err(e) = fait {
                return self.dire(&e);
            }
        }
        let Some(p) = self.e.profil(&x.profil).cloned() else { return self.dire(&t("Ce profil n'existe plus.")) };
        let (m, id) = (x.mode, x.profil);
        let fermer = modes::noms(&x.choix, Sens::Fermer);
        if m == Mode::Jeu {
            let arg = modes::demande(&p, &x.choix);
            return self.travail(
                t("Windows te demande l'autorisation..."),
                move |s| crate::admin::demander("mode-jeu", arg, &d, &mut |v| if v.is_none() { s.phrase(t("Fermeture des applis et mise en pause des services...")) }).map(|v| Some(Bilan::de(&v))),
                move |a, r| a.passage_fait(m, id, r),
            );
        }
        if x.retour {
            let rouvrir = modes::noms(&x.choix, Sens::Rouvrir);
            return self.travail(
                t("Relance des services et réouverture des applis..."),
                move |s| Ok(jeu::restaurer(&d, &rouvrir, &fermer, &mut |v| if v.is_none() { s.phrase(t("Relance des services et réouverture des applis...")) })),
                move |a, r| a.passage_fait(m, id, r),
            );
        }
        if !fermer.is_empty() {
            return self.travail(t("Fermeture des lanceurs de jeux..."), move |_| Ok(Some(fermer_lanceurs(&d, &fermer))), move |a, r| a.passage_fait(m, id, r));
        }
        automatique::effacer(&d);
        self.appliquer_profil(id, Apres::debut(t("Le mode Bureautique est déjà actif.")))
    }
    fn passage_fait(&mut self, m: Mode, id: String, r: Option<Rendu<Option<Bilan>>>) -> Result<()> {
        self.e.relire();
        let r = r.unwrap_or_else(|| Err(t("Ce travail s'est arrêté avant la fin.")));
        let (bilan, erreur) = match r {
            Ok(b) => (b.clone(), b.map(|b| crate::langue::lire(&b.erreur)).unwrap_or_default()),
            Err(e) => (None, e),
        };
        if m == Mode::Jeu && !self.e.situation.en_jeu {
            self.dire(format!("{} {erreur}", t("Le Mode Jeu ne s'est pas activé.")).trim())?;
            return self.refaire();
        }
        let Some(bilan) = bilan.filter(|_| erreur.is_empty()) else {
            self.dire(&if erreur.is_empty() { t("Le retour en Bureautique s'est arrêté avant la fin. Réessaie.") } else { erreur })?;
            return self.refaire();
        };
        if let Some(d) = &self.e.dossier {
            automatique::effacer(d); // le mode a été changé à la main : la fermeture du jeu ne le changera plus
        }
        self.appliquer_profil(id, Apres { debut: modes::debut(m, &bilan), bilan: Some(bilan), seul: None })
    }

    // ------------------------------------- Fermer les lanceurs, sans changer de mode ------

    fn voir_lanceurs(&mut self) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return self.sans_dossier() };
        let Some(config) = modes::config(&d) else { return self.dire(&t("La liste des applis (Config.psd1) contient une erreur de saisie. Corrige-la avec « Modifier la liste ».")) };
        self.travail(String::new(), move |_| modes::lanceurs(&config), |a, r| {
            let Some(v) = r else { return a.dire(&tf("Les lanceurs n'ont pas pu être lus : %1", &[&t("Windows n'a pas répondu.")])) };
            a.lanceurs = v;
            if a.lanceurs.is_empty() {
                a.dire(&t("Aucun lanceur de jeux n'est ouvert."))?;
                return a.refaire();
            }
            a.taire()?;
            a.montrer_lanceurs()
        })
    }
    fn montrer_lanceurs(&mut self) -> Result<()> {
        let v: &[Lanceur] = &self.lanceurs;
        let titre = match v {
            [] => return Ok(()),
            [x] => tf("Fermer %1 ?", &[&crate::langue::lire(&x.nom)]),
            _ => tf("Fermer les %1 lanceurs de jeux ?", &[&v.len()]),
        };
        self.montrer_fiche(Fiche {
            titre,
            texte: t("Un téléchargement en cours s'arrêtera, et reprendra quand tu rouvriras le lanceur."),
            blocs: vec![Bloc::Lignes(v.iter().enumerate().map(|(n, l)| l.ligne(n)).collect())],
            attend: !v.iter().any(|l| l.coche),
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Fermer"), true, Action::Mode("fermer-lanceurs", Value::Null))],
            ..Default::default()
        })
    }
    fn fermer_lanceurs(&mut self) -> Result<()> {
        self.fermer_volet()?;
        let noms: Vec<String> = self.lanceurs.iter().filter(|l| l.coche).map(|l| l.nom.clone()).collect();
        let Some(d) = self.e.dossier.clone().filter(|_| !noms.is_empty()) else { return Ok(()) };
        self.travail(t("Fermeture des lanceurs de jeux..."), move |_| fermer_lanceurs(&d, &noms), |a, r| {
            a.e.relire();
            let s = r.map_or_else(|| tf("Les lanceurs n'ont pas été fermés. %1", &[&t("Ce travail s'est arrêté avant la fin.")]), |b| modes::lanceurs_fermes(&b));
            a.dire(&s)?;
            a.refaire()
        })
    }

    // ------------------------------------------------- Les services du lanceur ------

    /// Ce que le profil fait des services de lanceurs, après tout le reste. Les droits ne sont demandés que s'il y a vraiment un service à arrêter ou à lancer.
    pub(super) fn etape_lanceur(&mut self, id: String) -> Result<()> {
        let (Some(d), config) = (self.e.dossier.clone(), self.e.config.clone()) else { return Ok(()) };
        let voulu = id.clone();
        self.etape(
            move |s| {
                let plan = jeu::plan(&config, &voulu);
                let alertes = plan.alertes.iter().map(|a| Ligne::souci(crate::langue::lire(&plan.nom), a.clone())).collect::<Vec<_>>();
                if plan.arreter.is_empty() && plan.demarrer.is_empty() {
                    return (alertes, true);
                }
                let etats = || jeu::services_lanceurs(&config).into_iter().map(|s| (s.affichage, s.en_marche)).collect::<Vec<_>>();
                let avant = etats();
                let nom = crate::langue::lire(&plan.nom);
                let r = crate::admin::demander("mode-lanceur", json!(voulu), &d, &mut |v| if v.is_none() { s.phrase(tf("Services pour %1...", &[&nom])) });
                let bilan = match r {
                    Err(e) => {
                        let e = if crate::admin::refuse(&e) { t("Autorisation administrateur refusée.") } else { e };
                        return (vec![Ligne::souci(tf("Services pour %1", &[&nom]), e)], false);
                    }
                    Ok(v) => Bilan::de(&v),
                };
                let mots = |b: bool| t(if b { "en marche" } else { "arrêté" });
                let mut v: Vec<Ligne> = if crate::pc::a_blanc() {
                    // Rien n'a bougé dans Windows : ce que le travail dit avoir fait.
                    bilan.services.iter().filter(|s| s.resultat == "pause" || s.resultat == "demarre").map(|s| (s.affichage.clone(), s.resultat == "demarre")).map(|(nom, b)| Ligne { nom, avant: mots(!b), apres: mots(b), souci: String::new() }).collect()
                } else {
                    let apres = etats();
                    avant.iter().filter_map(|(nom, a)| apres.iter().find(|x| x.0 == *nom && x.1 != *a).map(|x| Ligne { nom: nom.clone(), avant: mots(*a), apres: mots(x.1), souci: String::new() })).collect()
                };
                v.sort_by_key(|l| l.nom.to_lowercase());
                v.extend(alertes);
                (v, true)
            },
            move |e, p, r| {
                let Some((lignes, fait)) = r else { return };
                p.lanceurs.extend(lignes);
                if fait {
                    e.lanceur_actif = id;
                }
            },
        )
    }

    // ------------------------------------------------------------- Tout seul ------

    /// Chaque seconde, ou dix fois par seconde sans fenêtre : ce que Batteries.exe ou l'icône ont demandé.
    pub(super) fn seconde_auto(&mut self) -> Result<()> {
        let Some(d) = self.e.dossier.clone() else { return self.fin_sans_fenetre(true) };
        // Les jeux restent à la 1.11.3, et le menu de l'icône aussi quand elle est ouverte.
        let a_cote = automatique::inscrite();
        if a_cote && ouverte_ailleurs() {
            return Ok(());
        }
        let libre = self.e.libre() && self.passage.is_none();
        if libre && !a_cote && automatique::attend(&d) {
            self.a_jour();
            return self.demande_jeu(&d);
        }
        if automatique::sans_fenetre() {
            return self.fin_sans_fenetre(libre);
        }
        let Some(quoi) = automatique::raccourci(&d, libre) else { return Ok(()) };
        self.montrer_fenetre();
        self.reveiller()?;
        self.a_jour();
        match quoi.as_str() {
            "Jeu" | "Bureau" => {
                self.fermer_volet()?;
                self.aller(Page::Accueil)?;
                self.passer(if quoi == "Jeu" { Mode::Jeu } else { Mode::Bureau })
            }
            "MisesAJour" => {
                self.aller(Page::Maj)?;
                self.agir(Action::faire(Page::Maj, "chercher", Value::Null), Rect::default())
            }
            "Icone" => self.aller(Page::BarreTaches),
            _ => Ok(()),
        }
    }
    fn montrer_fenetre(&mut self) {
        unsafe {
            if IsIconic(self.f).as_bool() {
                let _ = ShowWindow(self.f, SW_RESTORE);
            }
            let _ = SetForegroundWindow(self.f);
            // Windows vient de l'annoncer, mais cette annonce ne nous parvient pas : l'application est en train de travailler.
            self.actif = GetForegroundWindow() == self.f;
        }
    }
    fn fin_sans_fenetre(&mut self, fini: bool) -> Result<()> {
        if fini || self.ne.elapsed() > Duration::from_secs(40) {
            unsafe { PostQuitMessage(0) };
        }
        Ok(())
    }
    fn demande_jeu(&mut self, d: &Dossier) -> Result<()> {
        let Some(demande) = automatique::prendre(d) else { return Ok(()) };
        self.e.relire();
        if self.e.situation.en_jeu {
            // Le mode Jeu a été choisi à la main : son profil reste.
            if matches!(demande, DemandeJeu::Fin { .. }) {
                automatique::effacer(d);
            }
            return Ok(());
        }
        let (id, debut, nom) = match demande {
            DemandeJeu::Jeu { nom, profil } => {
                let voulu = self.e.profils.du_mode(Mode::Jeu).into_iter().find(|p| p.0 == profil).map(|p| p.0);
                let id = voulu.unwrap_or_else(|| mot(&self.e.profils.choisi(Mode::Jeu)["Id"]));
                let p = Jouee { nom: nom.clone(), profil: self.e.profil(&id).map(|p| mot(&p["Nom"])).unwrap_or_default(), date: date_ici(), essais: 0 };
                if automatique::retenir(d, &p).is_err() {
                    return Ok(()); // sans elle, rien ne reviendrait à la fermeture du jeu
                }
                (id, tf("%1 est ouvert.", &[&nom]), nom)
            }
            DemandeJeu::Fin { nom } => {
                let Some(p) = automatique::partie(d) else { return Ok(()) };
                // L'essai est compté avant, et la partie effacée seulement une fois tout remis : juste après un redémarrage, G HUB n'est pas encore prêt.
                let essais = p.essais + 1;
                if essais > ESSAIS {
                    automatique::effacer(d);
                    return Ok(());
                }
                let _ = automatique::retenir(d, &Jouee { essais, ..p });
                (mot(&self.e.profils.choisi(Mode::Bureau)["Id"]), tf("%1 est fermé.", &[&nom]), nom)
            }
        };
        self.e.relire();
        self.appliquer_profil(id, Apres { debut, bilan: None, seul: Some(Seul { jeu: nom, laisses: vec![] }) })
    }
    /// Le bilan d'un changement fait tout seul : gardé pour l'accueil, et une notification s'il a vraiment changé quelque chose.
    pub(super) fn finir_seul(&mut self, d: &Dossier, p: &Passage, s: &Seul, debut: &str, en_jeu: bool, nom: &str) {
        let (faits, rates): (Vec<&Ligne>, Vec<&Ligne>) = p.lignes.iter().partition(|l| !l.apres.is_empty());
        let partie = if en_jeu { None } else { automatique::partie(d) };
        let encore = partie.as_ref().is_some_and(|x| x.essais > 0 && x.essais < ESSAIS) && !rates.is_empty() && !p.refaire.is_empty();
        if partie.is_some() && !encore {
            automatique::effacer(d);
        }
        let mut texte = debut.to_string();
        if !s.laisses.is_empty() {
            texte += &tf(" Pas changé, car Windows aurait demandé ton autorisation : %1.", &[&s.laisses.join(", ")]);
        }
        if !p.lignes.is_empty() || !s.laisses.is_empty() {
            modes::garder_dernier(d, &tf("Profil « %1 » appliqué", &[&nom]), &texte, &modes::feuille_seule(&p.lignes));
        }
        let mut manques: Vec<&str> = vec![];
        for l in rates.iter().filter(|_| !encore) {
            if !manques.contains(&l.nom.as_str()) {
                manques.push(&l.nom);
            }
        }
        let mut phrases = vec![];
        if !faits.is_empty() {
            let mut x = faits.iter().take(3).map(|l| tf("%1 : %2", &[&l.nom, &l.apres])).collect::<Vec<_>>().join(", ");
            if faits.len() > 3 {
                x += &tf("... (%1 changements)", &[&faits.len()]);
            }
            phrases.push(format!("{x}."));
        }
        if !manques.is_empty() {
            phrases.push(tf("Pas changé : %1.", &[&manques.join(", ")]));
        }
        if phrases.is_empty() {
            return;
        }
        let phrases = phrases.join(" ");
        if en_jeu {
            automatique::annoncer(d, &tf("%1 : profil « %2 »", &[&s.jeu, &nom]), &phrases);
        } else {
            automatique::annoncer(d, &tf("%1 est fermé", &[&s.jeu]), &tf("Profil « %1 » : %2", &[&nom, &phrases]));
        }
    }
}
fn fermer_lanceurs(d: &Dossier, noms: &[String]) -> Bilan {
    let mut b = Bilan::default();
    jeu::fermer(d, noms, &mut b);
    b
}
/// Ce qu'un profil de jeu demande en dernier.
pub(super) fn tache_lanceur(p: &Value, seul: bool) -> Option<Tache> {
    let l = mot(&p["Lanceur"]);
    (p["Mode"] == "Jeu" && !l.is_empty() && !seul).then_some(Tache::Lanceur(l))
}
/// Ce qui est dit d'une fenêtre vide.
pub(super) fn rien() -> Vec<Bloc> {
    vec![Bloc::Texte(t("Rien à changer : tout est déjà en place."), Ton::Discret)]
}
