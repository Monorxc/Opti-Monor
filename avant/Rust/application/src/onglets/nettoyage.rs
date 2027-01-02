//! Onglet Nettoyage : trois étapes au choix, les disques et ce qui y est vidé, puis Revo Uninstaller pour désinstaller un logiciel. Le travail lui-même est dans `nettoyer.rs` et `disque.rs`.
use super::maj::Commun;
use super::*;
use crate::donnees::{liste, mot, vrai};
use crate::disque::{self, Case, Lecteur, Tailles};
use crate::nettoyer::{self, Mesure, Rapport, ETAPES, HEURES};
use crate::{dates, pc};
use serde_json::json;
use std::time::Duration;

pub const TEXTES: &[(&str, &str)] = &[
    ("Nettoyage de disque", "Disk cleanup"),
    ("Tu choisis les disques et ce qui est vidé juste en dessous. Les petits rapports d'écran bleu sont gardés, pour l'onglet Événements.", "You choose the drives and what gets cleared just below. The small blue screen reports are kept, for the Events tab."),
    ("== Nettoyage de disque", "== Disk cleanup"),
    ("Ce qui est vidé (%1 sur %2)", "What gets cleared (%1 of %2)"),
    ("Cocher aussi ceci ?", "Check these too?"),
    ("Vider ce dossier ?", "Clear this folder?"),
    ("Sur ce PC, ton dossier temporaire est %1. Tout ce qu'il contient depuis plus de %2 heures sera effacé pour de bon, sans passer par la Corbeille. Regarde d'abord si tu y as rangé quelque chose.", "On this PC, your temporary folder is %1. Everything that has been in it for more than %2 hours will be deleted for good, without going through the Recycle Bin. First check whether you have put anything in it."),
    ("Le vider", "Clear it"),
    ("Tout le reste est coché. Rien ne ramène ce que ces cases vident.", "Everything else is checked. Nothing brings back what these clear."),
    ("Les laisser", "Leave them"),
    ("Les cocher aussi", "Check them too"),
    ("Disques à nettoyer", "Drives to clean"),
    ("Windows Update, Defender et les fichiers temporaires sont sur le disque de Windows : les autres ont souvent moins à libérer. Les clés USB et les disques en ligne ne sont jamais touchés.", "Windows Update, Defender and the temporary files are on the Windows drive: the others often have less to free. USB sticks and online drives are never touched."),
    ("%1 (Windows)", "%1 (Windows)"),
    ("%1 libres sur %2.", "%1 free of %2."),
    ("au moins %1", "at least %1"),
    ("rien trouvé", "nothing found"),
    ("Rien trouvé à libérer.", "Nothing found to free."),
    ("Rien n'est coché dans la liste.", "Nothing is checked in the list."),
    ("Les anciennes mises à jour de Windows se mesurent pendant le nettoyage.", "Old Windows updates are measured during the cleanup."),
    ("mesuré pendant le nettoyage", "measured during the cleanup"),
    ("Choisis au moins un disque, ou décoche le nettoyage de disque.", "Choose at least one drive, or turn off disk cleanup."),
    ("Tes cases de l'outil de Windows sont reprises. Changer un choix ici ne change pas les siennes.", "Your choices from the Windows tool are used as a starting point. Changing one here does not change them there."),
    ("Au moins %1 à libérer.", "At least %1 to free."),
    ("Au moins %1 à libérer, sans compter les anciennes mises à jour de Windows : elles se mesurent pendant le nettoyage.", "At least %1 to free, not counting old Windows updates: they are measured during the cleanup."),
    ("Choisis ce qui est vidé, ou décoche le nettoyage de disque.", "Choose what gets cleared, or turn off disk cleanup."),
    ("%1 libérés", "%1 freed"),
    ("%1 libérés. Gardés : %2", "%1 freed. Kept: %2"),
    ("%1 de moins de %2", "%1 less than %2 old"),
    ("12 heures", "12 hours"),
    ("%1 en cours d'utilisation", "%1 in use"),
    ("[OK] %1 libérés en tout, en %2", "[OK] %1 freed in total, in %2"),
    ("Windows a refusé (%1)", "Windows refused (%1)"),
    ("== En tout", "== Total"),
    ("vidé", "cleared"),
    ("pas de réponse", "no answer"),
    ("pas touché, l'autorisation vient d'un autre compte", "not touched, the permission comes from another account"),
    ("Le dernier compte rendu est ouvert ailleurs : ferme-le, puis réessaie.", "The last report is open somewhere else: close it, then try again."),
    ("La liste de ce qui se vide se charge encore. Réessaie dans un instant.", "The list of what gets cleared is still loading. Try again in a moment."),
    ("Vider aussi ceci ?", "Clear these too?"),
    ("C'est coché dans l'outil de Windows, et rien ne le ramène une fois vidé. Ta réponse est gardée, et se change dans la liste.", "This is ticked in the Windows tool, and nothing brings it back once cleared. Your answer is kept, and can be changed in the list."),
    ("Les laisser, et nettoyer", "Leave them, and clean"),
    ("Les vider aussi", "Clear them too"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("nettoyer", nettoyer::lancer), ("nettoyer-suite", nettoyer::travailler)];
const ICI: Page = Page::Nettoyage;

/// Une installation se sert du dossier temporaire : le nettoyage attend sa fin.
fn installation(e: &Etat) -> bool {
    e.lu::<Commun>().is_some_and(|x| !x.libre())
}
/// Ses boutons sont ceux de l'onglet Mises à jour.
fn ligne_revo(e: &Etat) -> Option<Ligne> {
    e.lu::<Commun>().filter(|x| x.pret()).map(|x| x.ligne_revo())
}

/// Un dossier temporaire déplacé, « D:\Temp » par exemple, sert parfois aussi à ranger ses affaires.
fn ailleurs(temp: &str) -> Fiche {
    Fiche {
        titre: t("Vider ce dossier ?"),
        texte: tf("Sur ce PC, ton dossier temporaire est %1. Tout ce qu'il contient depuis plus de %2 heures sera effacé pour de bon, sans passer par la Corbeille. Regarde d'abord si tu y as rangé quelque chose.", &[&temp, &HEURES]),
        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Le vider"), true, Action::faire(ICI, "voir temp-oui", json!(temp)))],
        ..Default::default()
    }
}

// ---------------------------------------------------------------- L'onglet ------

#[derive(Default)]
pub struct Ici {
    /// Les étapes décochées, le temps de cette ouverture.
    sans: [bool; 3],
    mesure: Option<Mesure>,
    /// Ce que peut vider le nettoyage de disque, et ce que ça libérerait.
    cases: Vec<Case>,
    disques: Vec<Lecteur>,
    tailles: Option<Tailles>,
    /// Chaque choix a son numéro : une lecture partie avant lui ne remet pas l'ancien.
    choix: u32,
    /// Une mesure des cases est en route, et une autre est voulue après elle.
    pese: (bool, bool),
    lu: Option<Rapport>,
    /// Un nettoyage travaille à part, depuis cette heure.
    debut: Option<i64>,
    /// Le dossier temporaire déplacé que la personne a accepté de vider.
    accepte: Option<std::path::PathBuf>,
}
impl Ici {
    fn etapes(&self) -> Vec<&'static str> {
        ETAPES.into_iter().zip(self.sans).filter(|x| !x.1).map(|x| x.0).collect()
    }
    /// Dit d'avance ce que ça donnerait : juste après une grosse installation, presque tout est trop récent. Windows\Temp et Prefetch ne se lisent qu'avec les droits : pas comptés.
    fn mesurer(&mut self, c: &mut Ctx) {
        if self.debut.is_none() {
            self.peser(c);
            c.faire("mesure", || {
                let temp = nettoyer::temp_ici();
                nettoyer::permis(&temp).then(|| nettoyer::mesurer(&temp, Duration::from_secs(10)))
            });
        }
    }
    fn lire_cases(&self, c: &mut Ctx) {
        if let Some(d) = c.dossier() {
            let n = self.choix;
            c.faire("cases", move || (n, disque::cases(&d), disque::lecteurs(&d)));
        }
    }
    /// Une seule mesure à la fois.
    fn peser(&mut self, c: &mut Ctx) {
        if self.pese.0 {
            self.pese.1 = true;
        } else {
            self.pese = (true, false);
            c.faire("tailles", disque::tailles);
        }
    }
    /// Garde un choix. Faux s'il n'a pas pu être écrit.
    fn choisir(&mut self, cles: &[String], oui: bool, c: &mut Ctx) -> bool {
        let Some(d) = c.dossier() else { return false };
        let fait = cles.is_empty() || self.garder(disque::choisir(&d, cles, oui), c);
        if fait {
            self.cases.iter_mut().filter(|x| cles.contains(&x.cle)).for_each(|x| (x.choisie, x.a_demander) = (oui, false));
        }
        fait
    }
    fn garder(&mut self, r: Result<(), String>, c: &mut Ctx) -> bool {
        self.choix += 1;
        r.map_err(|e| c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e]))).is_ok()
    }
    /// Tout cocher : ce que rien ne ramène est montré à part, avec sa taille.
    fn tout_cocher(&mut self, c: &mut Ctx) {
        let cles = |sans_retour| self.cases.iter().filter(|x| x.sans_retour == sans_retour && !x.choisie).map(|x| x.cle.clone()).collect::<Vec<_>>();
        let (sures, autres) = (cles(false), cles(true));
        if !self.choisir(&sures, true, c) || autres.is_empty() {
            return;
        }
        c.fiche(Fiche {
            titre: t("Cocher aussi ceci ?"),
            texte: t("Tout le reste est coché. Rien ne ramène ce que ces cases vident."),
            blocs: vec![Bloc::Lignes(self.cases.iter().filter(|x| autres.contains(&x.cle)).map(|x| self.avec_taille(Ligne::nouvelle(t(&x.nom), disque::dire_quoi(x)), self.taille_case(x))).collect())],
            boutons: vec![(t("Les cocher aussi"), false, Action::faire(ICI, "voir cases", json!([autres, true]))), (t("Les laisser"), true, Action::FermerVolet)],
            ..Default::default()
        });
    }
    /// Ces cases viennent de l'outil de Windows, et rien ne ramène ce qu'elles vident : la question est posée une fois.
    fn demander(&self) -> Option<Fiche> {
        let v: Vec<&Case> = self.cases.iter().filter(|x| x.choisie && x.a_demander).collect();
        (!v.is_empty()).then(|| Fiche {
            titre: t("Vider aussi ceci ?"),
            texte: t("C'est coché dans l'outil de Windows, et rien ne le ramène une fois vidé. Ta réponse est gardée, et se change dans la liste."),
            blocs: vec![Bloc::Lignes(v.iter().map(|x| Ligne::nouvelle(t(&x.nom), disque::dire_quoi(x))).collect())],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Les vider aussi"), false, Action::faire(ICI, "nettoyer", true)), (t("Les laisser, et nettoyer"), true, Action::faire(ICI, "nettoyer", false))],
            ..Default::default()
        })
    }
    fn voulues(&self) -> Vec<&Case> {
        self.cases.iter().filter(|c| c.choisie).collect()
    }
    fn disques_voulus(&self) -> Vec<&Lecteur> {
        self.disques.iter().filter(|d| d.choisi).collect()
    }
    fn taille(&self, d: &Lecteur, c: &Case) -> u64 {
        self.tailles.as_ref().and_then(|t| t.get(&d.racine)?.get(&c.cle)).copied().unwrap_or(0)
    }
    /// Sur les disques choisis.
    fn taille_case(&self, c: &Case) -> u64 {
        self.disques_voulus().iter().map(|d| self.taille(d, c)).sum()
    }
    fn avec_taille(&self, l: Ligne, n: u64) -> Ligne {
        if n >= 1 << 20 { l.droite(Droite::Etat(pc::taille(n), Ton::Discret)) } else { l }
    }
    /// Ce que les cases choisies libéreraient. Rien à dire tant que ce n'est pas mesuré.
    fn dire_disque(&self) -> String {
        if self.tailles.is_none() || self.cases.is_empty() {
            return String::new();
        }
        let v = self.voulues();
        if v.is_empty() {
            return t("Rien n'est coché dans la liste.");
        }
        let total: u64 = v.iter().map(|c| self.taille_case(c)).sum();
        if total < 1 << 20 {
            return t(if v.iter().any(|c| disque::est_long(&c.cle)) { "Les anciennes mises à jour de Windows se mesurent pendant le nettoyage." } else { "Rien trouvé à libérer." });
        }
        let total = pc::taille(total);
        // Sans les droits, Windows ne voit pas tout, et ne mesure pas ses mises à jour.
        if v.iter().any(|c| disque::est_long(&c.cle)) { tf("Au moins %1 à libérer, sans compter les anciennes mises à jour de Windows : elles se mesurent pendant le nettoyage.", &[&total]) } else { tf("Au moins %1 à libérer.", &[&total]) }
    }
    /// Avec un seul disque, il n'y a rien à choisir.
    fn partie_disques(&self) -> Option<Partie> {
        let ligne = |d: &Lecteur| {
            let lettre = d.racine.trim_end_matches('\\').to_string();
            let titre = if d.windows { tf("%1 (Windows)", &[&lettre]) } else if d.nom.is_empty() { lettre } else { format!("{lettre} {}", d.nom) };
            let n: u64 = self.voulues().iter().map(|c| self.taille(d, c)).sum();
            let l = Ligne::nouvelle(titre, tf("%1 libres sur %2.", &[&pc::taille(d.libre), &pc::taille(d.total)]));
            let l = if self.tailles.is_none() || self.voulues().is_empty() { l } else { l.droite(Droite::Etat(if n >= 1 << 20 { tf("au moins %1", &[&pc::taille(n)]) } else { t("rien trouvé") }, Ton::Discret)) };
            l.bascule(d.choisi, Action::faire(ICI, "voir disque", json!([d.racine, !d.choisi]))).si(!self.sans[2])
        };
        (self.disques.len() > 1).then(|| Partie::lignes(t("Disques à nettoyer"), self.disques.iter().map(ligne).collect()).texte(t("Windows Update, Defender et les fichiers temporaires sont sur le disque de Windows : les autres ont souvent moins à libérer. Les clés USB et les disques en ligne ne sont jamais touchés.")))
    }
    fn partie_cases(&self) -> Option<Partie> {
        let ligne = |c: &Case| {
            let l = Ligne::nouvelle(t(&c.nom), disque::dire_quoi(c)).mots(c.cle.clone());
            // Sans les droits, Windows n'en dit rien.
            let l = if disque::est_long(&c.cle) { l.droite(Droite::Etat(t("mesuré pendant le nettoyage"), Ton::Discret)) } else { self.avec_taille(l, self.taille_case(c)) };
            l.bascule(c.choisie, Action::faire(ICI, "voir case", json!([c.cle, !c.choisie]))).si(!self.sans[2])
        };
        let (n, tout) = (self.voulues().len(), self.cases.len());
        let bouton = |nom: &str, oui: bool, reste: bool| B::simple(t(nom), Action::faire(ICI, "voir tout", oui)).si(reste && !self.sans[2]);
        (tout > 0).then(|| {
            Partie::lignes(tf("Ce qui est vidé (%1 sur %2)", &[&n, &tout]), self.cases.iter().map(ligne).collect())
                .texte(t("Tes cases de l'outil de Windows sont reprises. Changer un choix ici ne change pas les siennes."))
                .tete(vec![bouton("Tout décocher", false, n > 0), bouton("Tout cocher", true, n < tout)])
        })
    }
    fn dire_mesure(&self) -> String {
        let Some(m) = &self.mesure else { return String::new() };
        let combien = if m.complet && m.libere < 1 << 20 { crate::langue::tp("$UI.TailleTemp.Text =", "rien") } else { format!("{} {}", crate::langue::tp("$UI.TailleTemp.Text =", if m.complet { "environ" } else { "au moins" }), pc::taille(m.libere)) };
        let garde = if m.garde >= 1 << 20 { tf(", %1 de moins de %2 heures à garder", &[&pc::taille(m.garde), &HEURES]) } else { String::new() };
        tf("Ton dossier temporaire : %1 à libérer%2.", &[&combien, &garde])
    }
    fn dire_suivi(&self) -> String {
        let Some(debut) = self.debut else {
            return self.lu.as_ref().map_or(String::new(), |r| tf("Dernier nettoyage le %1. %2", &[&dates::format(r.date, &t("dd/MM/yyyy à HH:mm")), &r.bilan()]));
        };
        let minutes = (dates::ici() - debut).max(0) / 60;
        let depuis = if minutes > 0 { tf(" depuis %1 min", &[&minutes]) } else { String::new() };
        let etape = self.lu.as_ref().filter(|r| !r.etape.is_empty()).map_or(String::new(), |r| {
            let mut l = r.etape.chars();
            tf(" : %1%2", &[&l.next().map(|x| x.to_lowercase().to_string()).unwrap_or_default(), &l.as_str()])
        });
        tf("Nettoyage en cours%1%2. Tu peux continuer à te servir d'Opti Monor, ou même le fermer.", &[&depuis, &etape])
    }
    fn fiche(&self, r: &Rapport) -> Fiche {
        let mut blocs = vec![];
        let mut lignes = vec![];
        for l in &r.lignes {
            if let Some(nom) = l.strip_prefix("== ") {
                if !lignes.is_empty() {
                    blocs.push(Bloc::Lignes(std::mem::take(&mut lignes)));
                }
                blocs.push(Bloc::Groupe(nom.into()));
            } else if let Some(s) = l.strip_prefix("[!] ") {
                lignes.push(Ligne::nouvelle(t("À vérifier"), s).ton(Ton::Alerte));
            } else if let Some(s) = l.strip_prefix("[OK] ").or(l.strip_prefix("[--] ")) {
                lignes.push(Ligne::nouvelle(s, ""));
            }
        }
        blocs.push(Bloc::Lignes(lignes));
        Fiche { titre: t("Nettoyage"), texte: r.bilan(), blocs, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], ..Default::default() }
    }
    fn suivre(&self, c: &mut Ctx) {
        if let Some(d) = c.dossier() {
            c.faire("suivi", move || nettoyer::lire(&d));
        }
    }
    /// La fenêtre du compte rendu ne coupe pas ce que l'on fait dans un autre onglet : la bulle le dit, le détail reste ici.
    fn finir(&mut self, c: &mut Ctx) {
        self.debut = None;
        if let Some(d) = c.dossier() {
            c.faire("range", move || nettoyer::ranger(&d));
        }
        let Some(r) = &self.lu else { return c.dire(t("Le nettoyage n'a pas répondu. Réessaie.")) };
        c.dire(tf("Nettoyage terminé. %1", &[&r.bilan()]));
        if c.e.page == ICI && !c.e.occupe && c.e.essai.is_none() {
            c.fiche(self.fiche(r));
            self.mesurer(c);
        }
    }
}
impl Onglet for Ici {
    /// Un nettoyage lancé avant de fermer Opti Monor travaille peut-être encore.
    fn demarrer(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        c.faire("premier", move || nettoyer::lire(&d));
        self.lire_cases(c);
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.lire_cases(c);
        self.mesurer(c);
        c.agir(Action::faire(Page::Maj, "voir-ouvrir", Value::Null));
    }
    fn page(&self, e: &Etat) -> Contenu {
        let ligne = |n: usize, nom: &str, detail: &str| Ligne::nouvelle(t(nom), t(detail)).bascule(!self.sans[n], Action::faire(ICI, "voir etape", json!([n, self.sans[n]])));
        let lignes = vec![
            ligne(0, "Fichiers temporaires", "Vide Windows\\Temp, Prefetch et ton dossier temporaire. Les fichiers temporaires de moins de 12 heures sont gardés : un programme ouvert peut encore s'en servir.").note(self.dire_mesure(), Ton::Texte),
            ligne(1, "Périphériques débranchés", "Retire les traces des appareils qui ne sont plus branchés. Le Bluetooth est laissé, pour garder tes appairages."),
            ligne(2, "Nettoyage de disque", "Tu choisis les disques et ce qui est vidé juste en dessous. Les petits rapports d'écran bleu sont gardés, pour l'onglet Événements.").note(self.dire_disque(), Ton::Texte),
        ];
        let libre = self.debut.is_none() && !e.occupe && e.essai.is_none() && !self.etapes().is_empty();
        let mut boutons = vec![B::plein(t(if self.debut.is_some() { "Nettoyage en cours..." } else { "Nettoyer maintenant" }), Action::faire(ICI, "nettoyer", Value::Null)).si(libre)];
        if self.debut.is_none() && self.lu.is_some() {
            boutons.push(B::simple(t("Voir le détail"), Action::faire(ICI, "voir detail", Value::Null)));
        }
        let mut blocs = vec![Bloc::Lignes(lignes), Bloc::Boutons(boutons)];
        let suivi = self.dire_suivi();
        if !suivi.is_empty() {
            blocs.push(Bloc::Texte(suivi, Ton::Discret));
        }
        let mut parties = vec![Partie::nouvelle("", blocs)];
        parties.extend(self.partie_disques());
        parties.extend(self.partie_cases());
        if let Some(l) = ligne_revo(e) {
            parties.push(Partie::lignes(t("Désinstaller un logiciel"), vec![l]).texte(t("Revo Uninstaller désinstalle un logiciel puis retire les fichiers et les clés de registre qu'il laisse derrière lui.")));
        }
        let intro = t("Reprend Clean Up Tout-en-un. Les fichiers en cours d'utilisation sont gardés. Windows demandera l'autorisation administrateur, puis le nettoyage se fait de son côté : tu peux continuer à te servir d'Opti Monor.");
        Contenu { intro, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "voir etape" => {
                if let Some(x) = v[0].as_u64().and_then(|n| self.sans.get_mut(n as usize)) {
                    *x = !vrai(&v[1]);
                }
            }
            "voir case" => {
                self.choisir(&[mot(&v[0])], vrai(&v[1]), c);
            }
            "voir cases" => {
                c.fermer_fiche();
                self.choisir(&liste(&v[0]).into_iter().map(mot).collect::<Vec<_>>(), vrai(&v[1]), c);
            }
            "voir tout" if vrai(v) => self.tout_cocher(c),
            "voir tout" => {
                let cles: Vec<String> = self.cases.iter().map(|x| x.cle.clone()).collect();
                self.choisir(&cles, false, c);
            }
            "voir disque" => {
                let (Some(d), racine, oui) = (c.dossier(), mot(&v[0]), vrai(&v[1])) else { return };
                if self.garder(disque::choisir_disque(&d, &racine, oui), c) {
                    self.disques.iter_mut().filter(|x| x.racine == racine).for_each(|x| x.choisi = oui);
                }
            }
            "voir temp-oui" => {
                c.fermer_fiche();
                self.accepte = Some(mot(v).into());
                self.agir("nettoyer", &Value::Null, c);
            }
            "nettoyer" => {
                let etapes = self.etapes();
                if etapes.is_empty() || self.debut.is_some() {
                    return;
                }
                if installation(c.e) {
                    return c.dire(t("Une installation est en cours : attends sa fin, elle se sert du dossier temporaire."));
                }
                let temp = nettoyer::temp_ici();
                if etapes.contains(&"Temp") && nettoyer::permis(&temp) && !nettoyer::habituel(&temp) && self.accepte.as_ref() != Some(&temp) {
                    return c.fiche(ailleurs(&temp.display().to_string()));
                }
                if etapes.contains(&"Disque") {
                    if self.cases.is_empty() {
                        self.lire_cases(c);
                        return c.dire(t("La liste de ce qui se vide se charge encore. Réessaie dans un instant."));
                    }
                    if let Some(oui) = v.as_bool() {
                        c.fermer_fiche();
                        let cles: Vec<String> = self.cases.iter().filter(|x| x.choisie && x.a_demander).map(|x| x.cle.clone()).collect();
                        if !self.choisir(&cles, oui, c) {
                            return;
                        }
                    }
                    if self.disques_voulus().is_empty() {
                        return c.dire(t("Choisis au moins un disque, ou décoche le nettoyage de disque."));
                    }
                    if let Some(f) = self.demander() {
                        return c.fiche(f);
                    }
                    if self.voulues().is_empty() {
                        return c.dire(t("Choisis ce qui est vidé, ou décoche le nettoyage de disque."));
                    }
                }
                let cases: Vec<&str> = self.voulues().iter().map(|c| c.cle.as_str()).collect();
                let disques: Vec<&str> = self.disques_voulus().iter().map(|d| d.racine.as_str()).collect();
                c.admin("lance", &t("Nettoyage en cours..."), "nettoyer", json!({ "etapes": etapes, "cases": cases, "disques": disques, "temp": temp.to_string_lossy() }));
            }
            "voir detail" => {
                if let Some(r) = &self.lu {
                    c.fiche(self.fiche(r));
                }
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "premier" => {
                self.lu = prendre::<Option<Rapport>>(r).flatten();
                self.debut = self.lu.as_ref().filter(|r| !r.fini && r.vivant).map(|r| r.debut);
            }
            "lance" => match prendre::<Rendu<Value>>(r) {
                Some(Ok(_)) => {
                    c.dire(t("Nettoyage lancé. Tu peux continuer à te servir d'Opti Monor."));
                    (self.debut, self.lu, self.mesure, self.tailles) = (Some(dates::ici()), None, None, None);
                    self.suivre(c);
                }
                Some(Err(e)) if crate::admin::refuse(&e) => c.dire(t("Autorisation administrateur refusée : rien n'a été nettoyé.")),
                Some(Err(e)) => c.dire(e),
                None => {}
            },
            "suivi" => {
                let Some(debut) = self.debut else { return };
                self.lu = prendre::<Option<Rapport>>(r).flatten();
                // Il met un instant à écrire sa première ligne.
                let parti = self.lu.is_none() && dates::ici() - debut < 10;
                if !parti && self.lu.as_ref().is_none_or(|r| r.fini || !r.vivant) {
                    self.finir(c);
                }
            }
            "mesure" => self.mesure = prendre::<Option<Mesure>>(r).flatten(),
            "cases" => match prendre::<(u32, Vec<Case>, Vec<Lecteur>)>(r) {
                Some((n, v, d)) if n == self.choix => (self.cases, self.disques) = (v, d),
                _ => {}
            },
            "tailles" => {
                let lues = prendre::<Option<Tailles>>(r).flatten();
                if std::mem::take(&mut self.pese).1 {
                    self.peser(c);
                } else if self.debut.is_none() {
                    self.tailles = lues;
                }
            }
            _ => {}
        }
    }
    fn vivant(&self) -> bool {
        self.debut.is_some()
    }
    fn seconde(&mut self, c: &mut Ctx) {
        self.suivre(c);
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn disque_de(racine: &str, choisi: bool) -> Lecteur {
        Lecteur { racine: racine.into(), nom: "Jeux".into(), libre: 5 << 30, total: 9 << 30, windows: racine == "C:\\", choisi }
    }
    fn textes(c: &Contenu) -> String {
        format!("{c:?}")
    }
    /// Une lecture de la liste partie avant un choix ne remet pas l'ancien. Et ce qui ne revient pas est demandé, une seule fois.
    #[test]
    fn les_choix() {
        let d = std::env::temp_dir().join(format!("OptiMonorChoix-{}", std::process::id()));
        std::fs::create_dir_all(d.join("Application").join("Donnees")).unwrap();
        let mut e = Etat::nouveau(Some(crate::donnees::Dossier(d.clone())), d.join("rien.json"));
        let m = Messager::muet();
        let mut o = Ici::default();
        let case = |cle: &str, choisie, a_demander| Case { cle: cle.into(), nom: disque::nom(cle), quoi: String::new(), choisie, sans_retour: cle == "Recycle Bin", a_demander };
        let lues = || vec![case("Recycle Bin", true, true), case("Thumbnail Cache", true, false)];
        let etat = |o: &Ici| o.cases.iter().map(|c| c.choisie).collect::<Vec<_>>();
        let mut c = Ctx::nouveau(&mut e, ICI, &m);
        o.recevoir("cases", Box::new((0u32, lues(), vec![disque_de("C:\\", true)])), &mut c);
        assert_eq!(etat(&o), [true, true]);
        assert!(format!("{:?}", o.demander().unwrap()).contains("Recycle Bin") || format!("{:?}", o.demander().unwrap()).contains("Corbeille"));
        o.agir("voir case", &json!(["Recycle Bin", false]), &mut c);
        assert!(o.demander().is_none() && etat(&o) == [false, true]);
        o.recevoir("cases", Box::new((0u32, lues(), vec![disque_de("C:\\", true)])), &mut c);
        assert_eq!(etat(&o), [false, true], "partie avant le choix : ignorée");
        // « Les laisser » : gardé, et plus jamais demandé.
        o.choix = 9;
        o.recevoir("cases", Box::new((9u32, lues(), vec![disque_de("C:\\", true)])), &mut c);
        assert!(o.demander().is_some() && o.choisir(&["Recycle Bin".into()], false, &mut c) && o.demander().is_none());
        assert_eq!(etat(&o), [false, true]);
        // « Tout décocher », puis « Tout cocher » : la Corbeille est demandée à part.
        o.agir("voir tout", &json!(false), &mut c);
        assert_eq!(etat(&o), [false, false]);
        c.suites.clear();
        o.agir("voir tout", &json!(true), &mut c);
        assert_eq!(etat(&o), [false, true]);
        let Some(Suite::Fiche(f)) = c.suites.pop() else { panic!() };
        assert_eq!((f.titre.as_str(), f.boutons[1].1), (t("Cocher aussi ceci ?").as_str(), true), "les laisser est mis en avant");
        let Action::Faire(_, quoi, v) = &f.boutons[0].2 else { panic!("{:?}", f.boutons[0].2) };
        o.agir(quoi, v, &mut c);
        assert_eq!(etat(&o), [true, true]);
        assert!(o.demander().is_none(), "déjà répondu");
        c.suites.clear();
        o.agir("voir tout", &json!(true), &mut c);
        assert!(c.suites.is_empty(), "plus rien à demander");
        // Les disques : aucun, rien n'est lancé.
        o.agir("voir disque", &json!(["C:\\", false]), &mut c);
        assert!(!o.disques[0].choisi);
        o.agir("nettoyer", &Value::Null, &mut c);
        assert!(matches!(&c.suites[..], [Suite::Dire(x)] if *x == t("Choisis au moins un disque, ou décoche le nettoyage de disque.")));
        let _ = std::fs::remove_dir_all(d);
    }
    #[test]
    fn la_page() {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("rien.json"));
        let mut o = Ici::default();
        let p = o.page(&e);
        assert_eq!(p.parties.len(), 1, "Revo pas encore lu");
        assert!(!textes(&p).contains("Voir le détail"));
        // Tout décocher : plus rien à lancer.
        for n in 0..3 {
            let m = Messager::muet();
            let mut c = Ctx::nouveau(&mut e, ICI, &m);
            o.agir("voir etape", &json!([n, false]), &mut c);
        }
        assert!(o.etapes().is_empty());
        let Bloc::Boutons(b) = &o.page(&e).parties[0].blocs[1] else { panic!() };
        assert!(!b[0].actif);
        o.sans = [false, true, false];
        assert_eq!(o.etapes(), ["Temp", "Disque"]);
        // La mesure.
        let mut dire = |libere, garde, complet| {
            o.mesure = Some(Mesure { libere, garde, complet });
            o.dire_mesure()
        };
        assert_eq!(dire(100, 0, true), "Ton dossier temporaire : rien à libérer.");
        assert_eq!(dire(5 << 20, 3 << 30, true), "Ton dossier temporaire : environ 5 Mo à libérer, 3,0 Go de moins de 12 heures à garder.");
        assert_eq!(dire(11 << 30, 0, false), "Ton dossier temporaire : au moins 11,0 Go à libérer.");
        // Les cases.
        assert!(!textes(&o.page(&e)).contains("Ce qui est vidé"), "pas encore lues");
        let case = |cle: &str, choisie| Case { cle: cle.into(), nom: disque::nom(cle), quoi: String::new(), choisie, sans_retour: false, a_demander: false };
        o.cases = vec![case("Update Cleanup", false), case("Thumbnail Cache", true), case("Recycle Bin", false)];
        assert_eq!(o.dire_disque(), "", "pas encore mesuré");
        o.disques = vec![disque_de("C:\\", true), disque_de("D:\\", true)];
        o.tailles = Some([("C:\\".to_string(), [("Thumbnail Cache".to_string(), 10 << 20), ("Recycle Bin".to_string(), 1 << 30)].into()), ("D:\\".to_string(), [("Recycle Bin".to_string(), 2 << 30)].into())].into());
        assert_eq!(o.dire_disque(), "Au moins 10 Mo à libérer.");
        o.cases[1].choisie = false;
        assert!(!format!("{:?}", o.partie_disques()).contains("rien trouvé"), "rien de coché : rien à en dire");
        assert_eq!(o.dire_disque(), "Rien n'est coché dans la liste.");
        o.cases[0].choisie = true;
        assert_eq!(o.dire_disque(), "Les anciennes mises à jour de Windows se mesurent pendant le nettoyage.");
        o.cases[0].choisie = false;
        o.cases[1].choisie = true;
        o.cases[0].choisie = true;
        assert!(o.dire_disque().starts_with("Au moins 10 Mo à libérer, sans compter"));
        // La page montre toujours les disques et les cases, avec leurs tailles.
        let p = o.page(&e);
        assert_eq!(p.parties.iter().map(|p| p.titre.as_str()).collect::<Vec<_>>(), ["", "Disques à nettoyer", "Ce qui est vidé (2 sur 3)"]);
        assert!(textes(&p).contains("3,0 Go"), "la Corbeille des deux disques");
        let ligne = |o: &Ici, n: usize| o.partie_disques().map(|p| format!("{:?}", p.blocs)).unwrap().matches("au moins").count() == n;
        assert!(ligne(&o, 1) && textes(&p).contains("rien trouvé") && format!("{:?}", o.partie_disques()).contains("C: (Windows)") && format!("{:?}", o.partie_disques()).contains("D: Jeux"));
        o.disques[1].choisi = false;
        assert!(textes(&o.page(&e)).contains("1,0 Go") && !textes(&o.page(&e)).contains("3,0 Go"), "seulement les disques choisis");
        // Un seul disque : rien à choisir.
        o.disques.pop();
        assert_eq!(o.page(&e).parties.len(), 2);
        // Plus aucune case : rien n'est lancé.
        o.cases.iter_mut().for_each(|c| c.choisie = false);
        {
            let m = Messager::muet();
            let mut c = Ctx::nouveau(&mut e, ICI, &m);
            o.agir("nettoyer", &Value::Null, &mut c);
            assert!(matches!(&c.suites[..], [Suite::Dire(_)]));
        }
        assert!(o.debut.is_none() && !e.occupe);
        // Le suivi, puis la fin.
        let r = Rapport { lignes: ["PID 4", "== Fichiers temporaires", "[OK] C:\\T : 1 Mo libérés", "== Périphériques débranchés", "[--] Non retiré : Clé", "[!] Raté", "ESPACE 10.5 12", "FIN"].map(String::from).into(), etape: "Périphériques débranchés".into(), fini: true, ..Default::default() };
        o.lu = Some(r.clone());
        o.debut = Some(dates::ici() - 185);
        assert_eq!(o.dire_suivi(), "Nettoyage en cours depuis 3 min : périphériques débranchés. Tu peux continuer à te servir d'Opti Monor, ou même le fermer.");
        let m = Messager::muet();
        let mut c = Ctx::nouveau(&mut e, ICI, &m);
        o.recevoir("suivi", Box::new(Some(r)), &mut c);
        assert!(o.debut.is_none());
        assert!(matches!(&c.suites[0], Suite::Dire(s) if s.starts_with("Nettoyage terminé. Espace libre sur ")), "l'onglet n'est pas montré : pas de fiche");
        assert_eq!(c.suites.len(), 1);
        let f = o.fiche(o.lu.as_ref().unwrap());
        assert_eq!(f.blocs.len(), 4);
        assert!(matches!(&f.blocs[3], Bloc::Lignes(l) if l.len() == 2 && l[1].titre == "À vérifier" && l[1].detail == "Raté"));
        assert!(o.dire_suivi().starts_with("Dernier nettoyage le "));
    }
}
