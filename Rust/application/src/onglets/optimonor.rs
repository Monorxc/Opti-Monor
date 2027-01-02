//! Onglet Opti Monor : sa version, la langue, les raccourcis, la copie des réglages, signaler un problème, retirer.
//! Même contenu que MajApp.ps1, ChoixLangue.ps1, Liens.ps1, Copie.ps1, Signaler.ps1 et Retirer.ps1 ; le travail lui-même est dans `remplacer.rs`, `liens.rs`, `copie.rs`, `signaler.rs` et `retirer.rs`.
use super::maj::Commun;
use super::*;
use crate::app::{Phrase, OUVERTE};
use crate::batteries::Logos;
use crate::copie::{self, Copie};
use crate::donnees::{effet, mot, vrai, Mode};
use crate::liens::{self, Lus, Place, PLACES};
use crate::maj::EtatMaj;
use crate::moteur::{self, Demande, Reglages, Voulu};
use crate::pc::Rendu;
use crate::profil::{self, Pc};
use crate::maj::OPTI;
use crate::remplacer::{self, Derniere};
use crate::reprise;
use crate::retirer::{self, enumerer, Restes};
use crate::signaler::{self, Rapport};
use crate::{automatique, dates, langue, pc, systeme};
use serde_json::json;
use std::path::Path;

pub const TEXTES: &[(&str, &str)] = &[
    ("%1 Télécharge Opti Monor sur le site, puis extrais-le par-dessus ce dossier : tes réglages ne bougent pas.", "%1 Download Opti Monor from the site, then extract it over this folder: your settings stay as they are."),
    ("La mise à jour s'est arrêtée au milieu", "The update stopped halfway"),
    ("Un fichier de la mise à jour d'avant n'est pas revenu à sa place. Redémarre le PC, puis réessaie.", "A file from the previous update did not return to its place. Restart the PC, then try again."),
    ("elle s'est arrêtée aussitôt (code %1)", "it stopped right away (code %1)"),
    ("Opti Monor n'est pas retiré", "Opti Monor is not removed"),
    ("Le gestionnaire des tâches d'Opti Monor n'est pas encore enlevé : Windows demande ton accord pour cela. Le reste n'a pas bougé : garde le dossier, recommence, et réponds « Oui » à la question de Windows.", "Opti Monor's Task Manager is not removed yet: Windows needs your approval for that. Nothing else has changed: keep the folder, try again, and answer \"Yes\" to the Windows question."),
    ("Windows n'a pas répondu.", "Windows did not answer."),
    ("Version %1", "Version %1"),
    ("Prends le fichier ZIP « Opti-Monor-Rust ». Ferme Opti Monor, puis extrais-le par-dessus l'ancien dossier.%1", "Get the \"Opti-Monor-Rust\" ZIP file. Close Opti Monor, then extract it over the old folder.%1"),
    ("Prends le fichier ZIP « Opti-Monor-Rust ». %1 Opti Monor, puis extrais-le par-dessus l'ancien dossier.%2", "Get the \"Opti-Monor-Rust\" ZIP file. %1 Opti Monor, then extract it over the old folder.%2"),
    ("(numéro)", "(number)"),
    ("la réponse du site est illisible", "the website's answer is unreadable"),
    ("Raconte ce qui s'est passé. Dessous, ce qui aidera à comprendre : ton nom, celui du PC et tes dossiers en sont retirés, et tu peux décocher ce que tu veux. Rien ne part tout seul : tu copies le message ou tu l'enregistres dans un fichier, puis tu l'envoies où tu veux.", "Describe what happened. Below is what will help make sense of it: your name, the PC's name and your folders are removed from it, and you can uncheck whatever you want. Nothing is sent by itself: you copy the message or save it to a file, then send it where you want."),
    ("Vérifie ton PC (écrans, barre des tâches, batteries, carte graphique) et prépare un message avec les dernières erreurs, sans ton nom ni tes dossiers. Tu le relis avant de l'envoyer.", "Checks your PC (displays, taskbar, batteries, graphics card) and prepares a message with the latest errors, without your name or your folders. You read it before sending it."),
    ("Je vérifie ton PC : une dizaine de secondes au plus.", "Checking your PC: ten seconds or so at most."),
    ("Enregistrer un fichier", "Save a file"),
    ("Reprendre tes réglages ?", "Bring your settings over?"),
    ("Tu avais déjà Opti Monor dans un autre dossier :", "You already had Opti Monor in another folder:"),
    ("Cette version-ci démarre à zéro : sans l'ancien dossier, elle n'a ni tes profils, ni tes logos de batteries, ni l'icône d'Opti Monor près de l'horloge. Rien n'est changé dans l'ancien dossier.", "This version starts from scratch: without the old folder, it has neither your profiles, nor your battery logos, nor the Opti Monor icon near the clock. Nothing is changed in the old folder."),
    ("Tes profils et tes jeux", "Your profiles and games"),
    ("Les logos et l'icône près de l'horloge", "The logos and the icon near the clock"),
    ("Ils s'ouvriront depuis ce dossier-ci, même au démarrage de Windows.", "They will open from this folder, including when Windows starts."),
    ("L'état d'origine de Windows", "The original state of Windows"),
    ("Pour pouvoir encore tout remettre comme avant.", "So that everything can still be put back as before."),
    ("Non, repartir à zéro", "No, start from scratch"),
    ("%1 (nouveau)", "%1 (new)"),
    ("Si tu repars à zéro, le programme des logos de l'ancien dossier s'arrête et ne s'ouvre plus avec Windows : à deux, ils se contredisent, et la souris revient toute seule à son ancienne vitesse.", "If you start from scratch, the logo program of the old folder stops and no longer opens with Windows: the two contradict each other, and the mouse goes back to its old rate by itself."),
    ("L'ancien programme des logos n'a pas pu être arrêté : %1", "The old logo program could not be stopped: %1"),
    ("Reprendre", "Bring them over"),
    ("La barre, l'explorateur, les tâches et le lecteur", "The taskbar, the file explorer, the task manager and the player"),
    ("Réglés comme avant, sauf ceux que tu as déjà ouverts d'ici.", "Set up as before, except those you have already opened from here."),
    ("Si tu as déjà choisi ici des logos, des jeux ou une apparence, ceux de l'ancien dossier les remplacent. Tes profils faits ici restent.", "If you have already chosen logos, games or an appearance here, those of the old folder replace them. The profiles you made here stay."),
    ("Tes anciens réglages", "Your old settings"),
    ("Tes profils, tes logos et l'icône près de l'horloge sont restés dans un autre dossier : %1", "Your profiles, logos and the icon near the clock are still in another folder: %1"),
    ("Je reprends tes réglages...", "Bringing your settings over..."),
    ("C'est repris : tes profils, tes logos et l'icône près de l'horloge sont là. L'ancien dossier n'a pas bougé.", "Done: your profiles, your logos and the icon near the clock are here. The old folder has not changed."),
    ("Tes réglages n'ont pas pu être repris, rien n'a changé : %1", "Your settings could not be brought over, nothing changed: %1"),
    ("Tu pourras encore les reprendre ici, dans l'onglet Opti Monor.", "You can still bring them over here, in the Opti Monor tab."),
    ("Le fichier %1 est illisible.", "The file %1 cannot be read."),
    ("L'ancien Opti Monor est encore en mode Jeu : ouvre-le, repasse en Bureautique, puis recommence.", "The old Opti Monor is still in Game mode: open it, switch back to Desktop, then try again."),
    ("Où enregistrer le diagnostic ?", "Where should the diagnostic be saved?"),
    ("Diagnostic Opti Monor %1.txt", "Opti Monor diagnostic %1.txt"),
    ("Fichier texte", "Text file"),
    ("Diagnostic enregistré dans « %1 » : tu peux l'envoyer sur Discord ou ailleurs.", "Diagnostic saved to \"%1\": you can send it on Discord or elsewhere."),
    ("Le diagnostic n'a pas pu être enregistré : %1", "The diagnostic could not be saved: %1"),
    ("Prends le fichier ZIP « Opti-Monor-Rust ». Ferme Opti Monor, puis extrais-le par-dessus l'ancien dossier.%1", "Get the \"Opti-Monor\" ZIP file. Close Opti Monor, then extract it over the old folder.%1"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("retirer", retirer::avec_droits)];
const ICI: Page = Page::OptiMonor;
/// Ce que la personne raconte.
const HISTOIRE: &str = "histoire";
const LANGUES: [(&str, &str); 3] = [("", "Comme Windows"), ("fr", "Français"), ("en", "English")];

fn faire(quoi: &str, v: impl Into<Value>) -> Action {
    Action::faire(ICI, quoi, v)
}
/// Un arrêt brusque compte comme « pas de réponse ».
fn sauf<T>(f: impl FnOnce() -> T) -> Option<T> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).ok()
}
pub fn etat_maj(e: &Etat) -> EtatMaj {
    e.lu::<Commun>().map_or_else(|| EtatMaj { ici: crate::maj::version_ici(), ..Default::default() }, |x| x.lu.etat(OPTI))
}
fn installation(e: &Etat) -> bool {
    e.lu::<Commun>().is_some_and(|x| !x.libre())
}
fn nouveautes(d: Option<&Dossier>) -> Vec<Ligne> {
    d.map(|d| remplacer::nouveautes(&Derniere::lire(d).notes)).unwrap_or_default().into_iter().map(|(nom, detail)| Ligne::nouvelle(nom, detail)).collect()
}
fn blocs(lignes: Vec<Ligne>) -> Vec<Bloc> {
    if lignes.is_empty() { vec![] } else { vec![Bloc::Lignes(lignes)] }
}

// ------------------------------------------------------------------- Langue ------

fn langue_voulue(d: &Dossier) -> String {
    let s = std::fs::read_to_string(d.donnee("langue.txt")).unwrap_or_default().trim().trim_start_matches('\u{feff}').to_lowercase();
    LANGUES.iter().map(|x| x.0).find(|x| *x == s).unwrap_or_default().into()
}
/// « windows » est écrit aussi : c'est un choix, plus rien ne décide à la place de la personne.
fn garder_langue(d: &Dossier, code: &str) -> std::io::Result<()> {
    let f = d.donnee("langue.txt");
    std::fs::create_dir_all(f.parent().unwrap_or(&f))?;
    std::fs::write(f, if code.is_empty() { "windows" } else { code })
}

// -------------------------------------------------------------- La nouvelle version ------

fn fiche_nouveautes(e: &Etat) -> Fiche {
    let (m, d) = (etat_maj(e), e.dossier.as_ref());
    let obstacle = d.filter(|_| m.nouveau).and_then(|d| remplacer::obstacle(d, &Derniere::lire(d)));
    let mut f = Fiche { blocs: blocs(nouveautes(d)), ..Default::default() };
    if !m.nouveau {
        f.titre = tf("Nouveautés d'Opti Monor %1", &[&m.derniere]);
        f.boutons = vec![(t("Fermer"), false, Action::FermerVolet)];
        return f;
    }
    f.titre = tf("Opti Monor %1 est disponible", &[&m.derniere]);
    f.texte = match &obstacle {
        Some(o) => tf("Tu as la version %1. %2", &[&m.ici, o]),
        None => tf("Tu as la version %1. L'application se ferme, se remplace et se rouvre en quelques secondes. Tes profils et tes réglages sont gardés.", &[&m.ici]),
    };
    if f.blocs.is_empty() {
        f.blocs.push(Bloc::Texte(t("Les nouveautés sont sur la page de téléchargement."), Ton::Discret));
    }
    f.boutons = vec![(t("Télécharger sur le site"), false, faire("voir site", Value::Null)), (t("Plus tard"), false, Action::FermerVolet)];
    if obstacle.is_none() {
        f.boutons.push((t("Mettre à jour"), true, faire("maj", Value::Null)));
    }
    f
}
/// Comment faire à la main : quand le clic unique ne marche pas, ou pour ceux qui préfèrent.
fn a_la_main(l: &Logos, liste_modifiee: bool) -> String {
    let couper: Vec<String> = [(l.oui("Actif"), "les logos dans Batteries"), (l.oui("Jeux"), "« Changer de profil tout seul » dans Profils"), (l.oui("Icones"), "« Toujours visibles » dans Barre des tâches"), (l.raccourcis(), "« Icône d'Opti Monor » dans Barre des tâches")].into_iter().filter(|x| x.0).map(|x| t(x.1)).collect(); // leur programme tourne depuis ce dossier
    let liste = if liste_modifiee { t(" Tu as modifié la liste du mode Jeu : garde avant une copie de Config.psd1.") } else { String::new() };
    if couper.is_empty() {
        return tf("Prends le fichier ZIP « Opti-Monor-Rust ». Ferme Opti Monor, puis extrais-le par-dessus l'ancien dossier.%1", &[&liste]);
    }
    tf("Prends le fichier ZIP « Opti-Monor-Rust ». %1 Opti Monor, puis extrais-le par-dessus l'ancien dossier.%2", &[&tf("Coupe %1, ferme", &[&couper.join(&t(" et "))]), &liste])
}
fn fiche_faite(e: &Etat, b: &remplacer::Bilan, version: &str) -> Fiche {
    if !b.ok {
        return Fiche {
            titre: t("La mise à jour n'a pas marché"),
            texte: if b.incomplet { tf("%1 Télécharge Opti Monor sur le site, puis extrais-le par-dessus ce dossier : tes réglages ne bougent pas.", &[&b.message]) } else { tf("%1 Rien n'a changé : tu as toujours la version %2.", &[&b.message, &b.avant]) },
            boutons: vec![(t("Télécharger sur le site"), false, faire("voir site", Value::Null)), (t("Fermer"), false, Action::FermerVolet)],
            ..Default::default()
        };
    }
    let liste = if b.liste { t(" Ta liste d'applis modifiée a été gardée ; la nouvelle est à côté, dans « Config (nouvelle liste).psd1 ».") } else { String::new() };
    Fiche {
        titre: tf("Opti Monor %1 est installé", &[&version]),
        texte: tf("Tes profils et tes réglages sont là.%1", &[&liste]),
        // Ce que GitHub a annoncé vaut pour sa version à lui, pas pour une autre posée par l'installateur.
        blocs: blocs(nouveautes(e.dossier.as_ref().filter(|d| Derniere::lire(d).version == version))),
        boutons: vec![(t("Fermer"), false, Action::FermerVolet)],
        ..Default::default()
    }
}

// ----------------------------------------------------------- Retrouver une copie ------

const PROFILS: &str = "Profils";
const ALLURE: &str = "Allure";
const REGLAGES: &str = "Reglages";
const PROTECTIONS: &str = "Protections";
struct Lue {
    copie: Copie,
    /// Les parties cochées.
    voulues: Vec<&'static str>,
}
impl Lue {
    fn nouvelle(copie: Copie) -> Lue {
        Lue { copie, voulues: vec![PROFILS, ALLURE, REGLAGES] }
    }
    fn veut(&self, cle: &str) -> bool {
        self.voulues.contains(&cle)
    }
    fn fiche(&self, e: &Etat) -> Fiche {
        let c = &self.copie;
        let nom = |id: &str| e.lu::<Reglages>().and_then(|r| r.catalogue.trouver(id)).map_or(id.to_string(), |r| r.nom_affiche());
        let etats = |v: &[Demande]| v.iter().map(|x| format!("{} ({})", nom(&x.0), if x.1 == Voulu::Active { moteur::Lu::Active } else { moteur::Lu::Desactive }.dire())).collect::<Vec<_>>();
        let ligne = |cle: &str, titre: String, detail: String| {
            let l = Ligne::nouvelle(titre.clone(), detail);
            l.droite(Droite::Bascule(Some(self.veut(cle)), tf("Reprendre : %1", &[&titre]), faire("voir reprendre", cle)))
        };
        let mut lignes = vec![];
        let n = c.profils.len();
        if n > 0 {
            let noms: Vec<String> = c.profils.iter().map(|p| {
                let (nom, mode) = (mot(&p["Nom"]), t(if p["Mode"] == "Jeu" { "Jeu" } else { "Bureautique" }));
                if nom == mode { nom } else { format!("{nom} ({mode})") }
            }).collect();
            let mut s = format!("{}.", enumerer(&noms));
            let remplaces: Vec<String> = copie::remplaces(c, &e.profils).into_iter().map(|x| x.1).collect();
            if !remplaces.is_empty() {
                s += &tf(" Ceux qui ont le même nom ici sont remplacés : %1.", &[&enumerer(&remplaces)]);
            }
            if !c.jeux.is_empty() {
                s += &t(" Avec le profil choisi pour chaque jeu.");
            }
            lignes.push(ligne(PROFILS, tf("%1 profil%2", &[&n, &if n > 1 { "s" } else { "" }]), s));
        }
        lignes.push(ligne(ALLURE, t("Apparence et options"), t("Thème, transparence, et mises à jour laissées de côté.")));
        if !c.reglages.is_empty() {
            lignes.push(ligne(REGLAGES, t("Réglages de Windows"), format!("{}.", enumerer(&etats(&c.reglages)))));
        }
        let mut dedans: Vec<String> = c.proteges.iter().map(|x| nom(&x.1)).collect();
        dedans.sort();
        dedans.dedup();
        let risque: Vec<String> = [(!c.protections.is_empty()).then(|| format!("{}.", etats(&c.protections).join(", "))), (!dedans.is_empty()).then(|| tf("Dans les profils : %1.", &[&dedans.join(", ")]))].into_iter().flatten().collect();
        if !risque.is_empty() {
            lignes.push(ligne(PROTECTIONS, t("Réglages à risque"), risque.join(" ")).note(t("Coche seulement si cette copie est bien la tienne."), Ton::Alerte));
        }
        let date = c.date.filter(|d| dates::format(*d, "yyyy") >= "2020".into()).map_or(String::new(), |d| dates::dans(" du {0:dd/MM/yyyy}", d));
        let version = if c.application.is_empty() { String::new() } else { tf(", faite avec la version %1", &[&c.application]) };
        let suite = t(if e.logos.oui("Jeux") { "Comme « Changer de profil tout seul » est activé, les profils repris s'appliqueront dès qu'un jeu s'ouvrira ou se fermera." } else { "Un profil ne change rien tant qu'il n'est pas appliqué." });
        Fiche {
            titre: t("Retrouver mes réglages"),
            texte: tf("Copie%1%2. Décoche ce que tu ne veux pas. %3", &[&date, &version, &suite]),
            blocs: blocs(lignes),
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (langue::tp("Valider=", "Retrouver"), true, faire("retrouver", Value::Null))],
            ..Default::default()
        }
    }
}

// ----------------------------------------------------------------- Retirer ------

struct Retrait {
    restes: Restes,
    /// Les parties décochées.
    gardes: Vec<&'static str>,
    /// La copie faite d'ici : son nom, ou ce qui ne va pas.
    copie: Option<Rendu<String>>,
    fini: Option<retirer::Bilan>,
}
impl Retrait {
    fn ligne_copie(&self) -> Option<Ligne> {
        let l = |detail: String| Ligne::nouvelle(t("Copie de tes réglages"), detail);
        Some(match self.copie.as_ref()? {
            Ok(s) => l(s.clone()),
            Err(e) => l(e.clone()).ton(Ton::Alerte),
        })
    }
    fn copier(&self) -> Option<(String, bool, Action)> {
        (!matches!(self.copie, Some(Ok(_)))).then(|| (t("Garder une copie"), false, faire("voir garder", true)))
    }
    fn voulues(&self) -> Vec<&'static str> {
        self.restes.parties().into_iter().map(|x| x.0).filter(|x| !self.gardes.contains(x)).collect()
    }
    fn fiche(&self) -> Fiche {
        let parties = self.restes.parties();
        if self.fini.is_some() || parties.is_empty() {
            return self.fin();
        }
        let lignes = parties.into_iter().map(|(cle, nom, noms)| {
            // Le programme est dans le dossier à supprimer : il s'arrête dans tous les cas. Le reste marche aussi sans Opti Monor.
            if cle == retirer::PROGRAMME {
                return Ligne::nouvelle(nom, tf("Il s'arrête dans tous les cas : %1.", &[&noms]));
            }
            Ligne::nouvelle(nom.clone(), format!("{noms}.")).droite(Droite::Bascule(Some(!self.gardes.contains(&cle)), tf("Remettre : %1", &[&nom]), faire("voir remettre", cle)))
        });
        let mut boutons: Vec<_> = self.copier().into_iter().collect(); // avant de remettre : la copie contient encore les réglages de Windows
        boutons.extend([(t("Annuler"), false, Action::FermerVolet), (t("Remettre comme avant"), true, faire("remettre", Value::Null))]);
        Fiche {
            titre: t("Retirer Opti Monor"),
            texte: tf("Voici ce qu'Opti Monor a changé et peut remettre comme avant. Décoche ce que tu veux garder. %1", &[&t("La souris, les écrans, l'alimentation, la carte graphique, les programmes au démarrage et les éléments de la barre gardent ce que tu as choisi : ce sont tes réglages, ils marchent sans Opti Monor.")]),
            blocs: blocs(lignes.chain(self.ligne_copie()).collect()),
            boutons,
            ..Default::default()
        }
    }
    /// Ce qui vient d'être fait, ou rien : il n'y avait rien à remettre.
    fn fin(&self) -> Fiche {
        let vide = retirer::Bilan::default();
        let b = self.fini.as_ref().unwrap_or(&vide);
        if b.arrete {
            return Fiche {
                titre: t("Opti Monor n'est pas retiré"),
                texte: if b.d_abord.is_empty() { t("Le gestionnaire des tâches d'Opti Monor n'est pas encore enlevé : Windows demande ton accord pour cela. Le reste n'a pas bougé : garde le dossier, recommence, et réponds « Oui » à la question de Windows.") } else { b.d_abord.clone() },
                blocs: blocs(b.faits.iter().map(|f| Ligne::nouvelle(f.nom.clone(), f.texte.clone()).ton(Ton::Alerte)).collect()),
                boutons: vec![(t("Garder Opti Monor"), false, Action::FermerVolet), (t("Recommencer"), true, faire("retirer", Value::Null))],
                ..Default::default()
            };
        }
        let rate = b.faits.iter().any(|f| f.souci);
        let ou = |oui: bool, s: &str| if oui { t(s) } else { String::new() };
        let lignes = b.faits.iter().map(|f| Ligne::nouvelle(f.nom.clone(), f.texte.clone()).ton(if f.souci { Ton::Alerte } else { Ton::Discret }));
        let mut boutons: Vec<_> = if rate { Some((t("Recommencer"), false, faire("retirer", Value::Null))) } else { self.copier() }.into_iter().collect();
        boutons.extend([(t("Garder Opti Monor"), false, Action::FermerVolet), (t("Fermer et montrer le dossier"), true, faire("voir fermer", Value::Null))]);
        Fiche {
            titre: t(if rate { "Il reste quelque chose à remettre" } else if b.faits.is_empty() { "Il n'y a rien à remettre" } else { "C'est fait" }),
            texte: tf("%1Pour finir, supprime le dossier d'Opti Monor%2.%3%4", &[
                &ou(rate, "Tu peux recommencer, ou continuer quand même. "),
                &ou(b.redemarrer && !b.faits.is_empty(), " et redémarre le PC"),
                &ou(!matches!(self.copie, Some(Ok(_))), " Tes profils sont dedans : gardes-en une copie si tu comptes revenir."),
                &ou(self.restes.spotify, " Spotify a encore ses thèmes : « Revenir au Spotify normal », dans l'onglet Applis, avant de supprimer le dossier."),
            ]),
            blocs: blocs(lignes.chain(self.ligne_copie()).collect()),
            boutons,
            ..Default::default()
        }
    }
}

// ----------------------------------------------------------------- L'onglet ------

#[derive(Default)]
pub struct Ici {
    langue: String,
    liens: Option<Lus>,
    /// La dernière lecture n'a rien donné.
    sans_reponse: bool,
    /// Une lecture partie avant un clic dirait l'état d'avant.
    lecture: u32,
    rapport: Option<Rapport>,
    /// Les parties du message laissées de côté.
    sans: Vec<usize>,
    recoit: bool,
    lue: Option<Lue>,
    retrait: Option<Retrait>,
    /// Ce qui se prépare : son bouton attend.
    prepare: Option<&'static str>,
    /// L'ancien dossier d'où cette version peut reprendre les réglages.
    ancien: Option<Dossier>,
}
fn fiche_ancien(a: &Dossier) -> Fiche {
    let l = |nom: &str, detail: &str| Ligne::nouvelle(t(nom), if detail.is_empty() { String::new() } else { t(detail) });
    Fiche {
        titre: t("Reprendre tes réglages ?"),
        texte: format!("{} {}", t("Tu avais déjà Opti Monor dans un autre dossier :"), a.0.display()),
        blocs: vec![
            Bloc::Lignes(vec![
                l("Tes profils et tes jeux", ""),
                l("Les logos et l'icône près de l'horloge", "Ils s'ouvriront depuis ce dossier-ci, même au démarrage de Windows."),
                l("La barre, l'explorateur, les tâches et le lecteur", "Réglés comme avant, sauf ceux que tu as déjà ouverts d'ici."),
                l("L'état d'origine de Windows", "Pour pouvoir encore tout remettre comme avant."),
            ]),
            Bloc::Texte(t("Cette version-ci démarre à zéro : sans l'ancien dossier, elle n'a ni tes profils, ni tes logos de batteries, ni l'icône d'Opti Monor près de l'horloge. Rien n'est changé dans l'ancien dossier."), Ton::Discret),
            Bloc::Texte(t("Si tu as déjà choisi ici des logos, des jeux ou une apparence, ceux de l'ancien dossier les remplacent. Tes profils faits ici restent."), Ton::Discret),
            Bloc::Texte(t("Si tu repars à zéro, le programme des logos de l'ancien dossier s'arrête et ne s'ouvre plus avec Windows : à deux, ils se contredisent, et la souris revient toute seule à son ancienne vitesse."), Ton::Discret),
        ],
        boutons: vec![(t("Plus tard"), false, Action::FermerVolet), (t("Non, repartir à zéro"), false, faire("ancien non", Value::Null)), (t("Reprendre"), true, faire("ancien", Value::Null))],
        ..Default::default()
    }
}
impl Ici {
    fn reprendre_ancien(&mut self, c: &mut Ctx) {
        let (Some(d), Some(a)) = (c.dossier(), self.ancien.clone()) else { return };
        c.fermer_fiche();
        if !c.e.libre() || installation(c.e) {
            return c.dire(t("Encore un instant : un changement est en cours."));
        }
        if crate::app::ouverte_ailleurs() {
            return c.dire(t(OUVERTE));
        }
        if c.e.mode() == Mode::Jeu {
            return c.dire(t("Repasse d'abord en Bureautique, puis recommence."));
        }
        c.occuper(&t("Je reprends tes réglages..."));
        c.faire("ancien repris", move || sauf(|| reprise::reprendre(&d, &a).map(|()| (crate::batteries::revenir(&d), crate::compagnons::suivre(&d, &a)).0)).unwrap_or_else(|| Err(t("Windows n'a pas répondu."))));
    }
    fn version(&self, e: &Etat) -> Ligne {
        let m = etat_maj(e);
        let l = if m.nouveau {
            Ligne::nouvelle(tf("Version %1", &[&m.ici]), tf("La version %1 est disponible.", &[&m.derniere])).ton(Ton::Alerte)
        } else {
            Ligne::nouvelle(tf("Version %1", &[&m.ici]), t(if m.derniere.is_empty() { "La dernière version n'a pas encore été cherchée." } else { "C'est la dernière." }))
        };
        let c = e.lu::<Commun>();
        let l = c.into_iter().fold(l, |l, x| l.bouton(x.fleche(OPTI, "Opti Monor", OPTI)));
        if m.nouveau {
            return l.bouton(B::simple(t("Télécharger sur le site"), faire("voir site", Value::Null))).bouton(B::plein(t("Mettre à jour"), faire("maj", Value::Null)).si(!self.recoit));
        }
        if c.is_some_and(|c| c.lu.a_des_nouveautes()) { l.bouton(B::simple(t("Nouveautés"), faire("voir nouveautes", Value::Null))) } else { l }
    }
    fn raccourci(&self, p: Place) -> Ligne {
        let lus = self.liens.as_ref().map(|l| &l[p as usize]);
        let ici = lus.is_some_and(|v| v.iter().any(|l| l.ici));
        let perdu = !ici && lus.is_some_and(|v| !v.is_empty());
        let detail = match (lus, p) {
            (None, _) if self.sans_reponse => "Windows n'a pas répondu. Rouvre cet onglet pour réessayer.",
            (None, _) => "Je regarde…",
            _ if perdu => "Celui que tu as mène à un ancien dossier. Active-le pour le réparer.",
            (_, Place::Bureau) => "Pour ouvrir Opti Monor sans passer par son dossier.",
            _ => "Pour l'ouvrir en tapant son nom. De là, un clic droit permet aussi de l'épingler.",
        };
        Ligne::nouvelle(t(p.nom()), t(detail)).ton(if perdu { Ton::Alerte } else { Ton::Discret }).bascule(ici, faire("lien", json!([p.cle(), !ici]))).si(lus.is_some())
    }
    fn lire_liens(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.lecture += 1;
        let n = self.lecture;
        c.faire("liens", move || (n, sauf(|| liens::lire(&d))));
    }
    fn site(&self, c: &mut Ctx) {
        c.page_web(&c.dossier().map_or_else(Derniere::default, |d| Derniere::lire(&d)).site());
        c.dire(a_la_main(&c.e.logos, c.dossier().is_some_and(|d| remplacer::liste_modifiee(&d))));
    }
    fn mettre_a_jour(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| !self.recoit) else { return };
        c.fermer_fiche();
        let m = Derniere::lire(&d);
        if let Some(o) = remplacer::obstacle(&d, &m) {
            return c.dire(tf("%1 Essaie « Télécharger sur le site ».", &[&o]));
        }
        self.recoit = true;
        c.faire_suivi("recu", move |s| sauf(|| if remplacer::recue(&d, &m) { Ok(()) } else { remplacer::recevoir(&d, &m, &mut |x| s.dire(x)) }).unwrap_or_else(|| Err(t("Windows n'a pas répondu."))));
    }
    /// Le fichier est le bon : on le déballe, on vérifie qu'il est complet, puis il prend la place de l'ancienne version.
    fn installer(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        if !c.e.libre() || installation(c.e) {
            return c.dire(t("La nouvelle version est prête : clique encore sur « Mettre à jour » quand le changement en cours est fini."));
        }
        if crate::app::ouverte_ailleurs() {
            return c.dire(t(OUVERTE));
        }
        if let Some(f) = c.e.question("de mettre à jour", faire("maj", Value::Null)) {
            return c.fiche(f);
        }
        c.occuper(&t("Installation de la nouvelle version..."));
        c.faire("installe", move || {
            let (m, avant) = (Derniere::lire(&d), crate::maj::version_ici());
            let r = sauf(|| remplacer::installer(&d, &m)).unwrap_or_else(|| Err(t("Windows n'a pas répondu.")));
            // Une fenêtre qui reste ouverte dit elle-même comment ça s'est passé.
            let bilan = match &r {
                Ok(false) => remplacer::bilan(&d).or(pc::a_blanc().then(|| remplacer::Bilan { ok: true, avant, liste: false, message: String::new(), incomplet: false })),
                _ => None,
            };
            (r, bilan, if pc::a_blanc() { m.version } else { crate::maj::version_ici() })
        });
    }

    /// Une mise à jour a éteint « Ouvrir Windows sans l'Explorateur » : il revient quand la barre tient de nouveau la place. Rien s'il ne l'était pas avant.
    /// Et s'il n'a pas marché à cette ouverture de Windows, il s'éteint.
    fn rallumer(&self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| !pc::a_blanc()) else { return };
        c.faire("depart", move || sauf(|| crate::ouverture::a_l_ouverture(&mut crate::ouverture::Vrai::nouveau(&d))).flatten());
    }
    fn garder(&mut self, retrait: bool, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        let (f, version, profils, prefs, reglages) = (c.messager.fenetre().0 as isize, c.e.version.clone(), c.e.profils.clone(), c.e.prefs.clone(), c.e.lu::<Reglages>().cloned());
        c.faire(if retrait { "garde retrait" } else { "garde" }, move || -> Option<Rendu<(String, bool)>> {
            let fichier = copie::choisir(f)?;
            let nom = Path::new(&fichier).file_name().unwrap_or_default().to_string_lossy().into_owned();
            let v = copie::composer(&d, &version, &profils, &prefs, &reglages.unwrap_or_else(|| moteur::lire(&d, None)));
            Some(copie::garder(&d, Path::new(&fichier), &v).map(|dedans| (nom, dedans)))
        });
    }
    fn reprendre(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        if c.e.mode() == Mode::Jeu {
            return c.dire(t("Repasse d'abord en Bureautique, puis recommence."));
        }
        if let Some(f) = c.e.question("de reprendre une copie", faire("reprendre", Value::Null)) {
            return c.fiche(f);
        }
        let (f, titre, genre, config) = (c.messager.fenetre().0 as isize, t("Choisis ta copie"), copie::genre(), c.e.config.clone());
        c.faire("copie", move || -> Option<Rendu<(Pc, Copie)>> {
            let fichier = systeme::choisir_fichier(f, &titre, &genre, "*.json")?;
            Some(sauf(|| {
                let pc = profil::lire_pc(&d, None);
                copie::lire(Path::new(&fichier), &pc.ecrans, &config, &pc.reglages).map(|x| (pc, x))
            }).unwrap_or_else(|| Err(t("Windows n'a pas répondu."))))
        });
    }
    fn retrouver(&mut self, c: &mut Ctx) {
        let (Some(d), Some(lue)) = (c.dossier(), self.lue.take()) else { return };
        c.fermer_fiche();
        if lue.voulues.is_empty() {
            return;
        }
        if crate::app::ouverte_ailleurs() {
            return c.dire(t(OUVERTE));
        }
        let x = &lue.copie;
        let reglages = c.e.lu::<Reglages>().cloned().unwrap_or_default();
        let fait = copie::garder_avant(&d, &copie::composer(&d, &c.e.version, &c.e.profils, &c.e.prefs, &reglages)).and_then(|_| if lue.veut(PROFILS) { copie::reprendre_profils(c.e, x, lue.veut(PROTECTIONS)) } else { Ok(()) }).and_then(|_| if lue.veut(ALLURE) { copie::reprendre_options(&d, x) } else { Ok(()) });
        if let Err(e) = fait {
            return c.dire(tf("Ta copie n'a pas pu être reprise en entier : %1", &[&e]));
        }
        if lue.veut(ALLURE) {
            c.e.prefs = copie::apparence(x, &c.e.prefs);
            c.agir(Action::Fond(c.e.prefs.ambiance)); // repeint la fenêtre et garde le tout
        }
        c.dire(t("Ta copie est reprise. Ce qu'il y avait avant est gardé dans « Application\\Donnees\\avant-copie.json »."));
        let demandes: Vec<Demande> = [(REGLAGES, &x.reglages), (PROTECTIONS, &x.protections)].into_iter().filter(|p| lue.veut(p.0)).flat_map(|p| p.1.clone()).collect();
        if !demandes.is_empty() {
            c.agir(Action::ReglerWindows(demandes));
        }
    }

    fn signaler(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| self.prepare.is_none()) else { return };
        self.prepare = Some("rapport");
        c.dire(t("Je vérifie ton PC : une dizaine de secondes au plus."));
        let contexte = signaler::Contexte {
            mode: t(if c.e.mode() == Mode::Jeu { "Jeu" } else { "Bureautique" }),
            version: c.e.version.clone(),
            fenetre: taille(c.messager.fenetre()),
            reglages: c.e.lu::<Reglages>().cloned(),
            pc: crate::conseilles::ton_pc(c.e).into_iter().map(|l| format!("{} - {}", l.titre, l.detail)).collect(),
        };
        c.faire("rapport", move || sauf(|| signaler::preparer(&d, contexte)));
    }
    fn fiche_message(&self) -> Option<Fiche> {
        let r = self.rapport.as_ref()?;
        let parties = r.parties.iter().enumerate().map(|(n, (titre, texte))| {
            let oui = !self.sans.contains(&n);
            Ligne::nouvelle(titre.clone(), if oui { texte.clone() } else { String::new() }).bascule(oui, faire("voir partie", n))
        }).collect();
        Some(Fiche {
            titre: t("Signaler un problème"),
            texte: t("Raconte ce qui s'est passé. Dessous, ce qui aidera à comprendre : ton nom, celui du PC et tes dossiers en sont retirés, et tu peux décocher ce que tu veux. Rien ne part tout seul : tu copies le message ou tu l'enregistres dans un fichier, puis tu l'envoies où tu veux."),
            blocs: vec![
                Bloc::Groupe(t("Ce que tu faisais, et ce qui ne va pas")),
                Bloc::Champ(HISTOIRE, t("Ce qui s'est passé"), 2000.0, vec![]),
                Bloc::Groupe(t("Ce qui sera copié avec")),
                Bloc::Texte(r.titre.clone(), Ton::Discret),
                Bloc::Lignes(parties),
            ],
            boutons: vec![(t("Fermer"), false, Action::FermerVolet), (t("Enregistrer un fichier"), false, faire("voir enregistrer", Value::Null)), (t("Copier"), false, faire("voir copier", false)), (t("Copier et ouvrir GitHub"), true, faire("voir copier", true))],
            ..Default::default()
        })
    }
    fn enregistrer(&mut self, c: &mut Ctx) {
        let Some(r) = &self.rapport else { return };
        let histoire = c.e.champs.get(HISTOIRE).cloned().unwrap_or_default();
        let texte = signaler::fichier(&signaler::message(&histoire, r, |n| !self.sans.contains(&n)));
        let (f, titre, genre) = (c.messager.fenetre().0 as isize, t("Où enregistrer le diagnostic ?"), t("Fichier texte"));
        let nom = t("Diagnostic Opti Monor %1.txt").replace("%1", &dates::format(dates::ici(), "yyyy-MM-dd"));
        c.faire("diagnostic", move || -> Option<Rendu<String>> {
            let ou = copie::enregistrer_sous(f, &titre, &genre, "txt", &nom)?;
            Some(std::fs::write(&ou, texte).map(|_| Path::new(&ou).file_name().unwrap_or_default().to_string_lossy().into_owned()).map_err(|e| e.to_string()))
        });
    }
    fn copier(&mut self, ouvrir: bool, c: &mut Ctx) {
        let Some(r) = &self.rapport else { return };
        let histoire = c.e.champs.get(HISTOIRE).cloned().unwrap_or_default();
        if !c.copier_maintenant(&signaler::message(&histoire, r, |n| !self.sans.contains(&n))) {
            return c.dire(t("Le message n'a pas pu être copié : une autre appli utilise le presse-papiers. Réessaie."));
        }
        c.fermer_fiche();
        if ouvrir {
            c.page_web(&format!("{}/issues/new", signaler::PAGE));
        }
        c.dire(t(if ouvrir { "Message copié. Sur la page qui s'ouvre, donne un titre et colle-le avec Ctrl + V. Il faut un compte GitHub." } else { "Message copié : colle-le avec Ctrl + V, sur Discord ou ailleurs." }));
    }

    /// `passer` : la personne veut continuer même si des valeurs d'avant le jeu attendent encore.
    fn retirer(&mut self, passer: bool, c: &mut Ctx) {
        let Some(d) = c.dossier().filter(|_| self.prepare.is_none()) else { return };
        let bureau = (t("Repasser en Bureautique"), true, Action::Passer(Mode::Bureau));
        let annuler = (t("Annuler"), false, Action::FermerVolet);
        let fiche = |texte: &str, boutons| Fiche { titre: t("Repasse d'abord en Bureautique"), texte: t(texte), boutons, ..Default::default() };
        if c.e.mode() == Mode::Jeu {
            return c.fiche(fiche("Le mode Jeu est actif : des services sont en pause et des applis attendent d'être rouvertes. Reviens ici ensuite.", vec![annuler, bureau]));
        }
        // Un profil de jeu s'est appliqué tout seul, ou une valeur d'avant n'a pas encore pu être remise : après, plus rien ne le ferait.
        if !passer && (automatique::partie(&d).is_some() || c.e.profils.a_remettre(&c.e.ecrans, c.e.souris_prete())) {
            return c.fiche(fiche("La souris, les écrans ou l'alimentation ont encore les valeurs de ton jeu. Repasse en Bureautique pour retrouver celles d'avant, puis reviens ici.", vec![(t("Continuer quand même"), false, faire("retirer", true)), annuler, bureau]));
        }
        if let Some(f) = c.e.question("de retirer Opti Monor", faire("retirer", true)) {
            return c.fiche(f);
        }
        if crate::app::ouverte_ailleurs() {
            return c.dire(t(OUVERTE));
        }
        c.fermer_fiche();
        self.prepare = Some("restes");
        c.dire(t("Je regarde ce qu'Opti Monor a changé…"));
        let lus = c.e.lu::<Reglages>().cloned();
        c.faire("restes", move || sauf(|| retirer::lire(&d, lus.unwrap_or_else(|| moteur::lire(&d, None)))));
    }
    fn remettre(&mut self, c: &mut Ctx) {
        let (Some(d), Some(r)) = (c.dossier(), &self.retrait) else { return };
        let (restes, parties) = (r.restes.clone(), r.voulues());
        c.fermer_fiche();
        c.occuper(&t("Tout revient comme avant. La virtualisation peut prendre quelques minutes."));
        c.faire_suivi("remis", move |s| {
            let b = retirer::remettre(&d, &restes, &parties, &mut |x| s.dire(Phrase(x)));
            s.dire(crate::app::Libre);
            b
        });
    }
}
/// Une fiche qui répond à « Je regarde… » : la bulle n'a plus rien à dire, et cacherait ses boutons.
fn repondre(c: &mut Ctx, f: Fiche) {
    c.messager.suite(|a| a.taire());
    c.fiche(f);
}
/// Sa largeur, sa hauteur et l'échelle de Windows, en pourcents.
fn taille(f: windows::Win32::Foundation::HWND) -> (i32, i32, u32) {
    use windows::Win32::UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::GetWindowRect};
    let mut r = Default::default();
    let _ = unsafe { GetWindowRect(f, &mut r) };
    let k = unsafe { GetDpiForWindow(f) }.max(96);
    let au = |v: i32| (v as f32 * 96.0 / k as f32).round() as i32;
    (au(r.right - r.left), au(r.bottom - r.top), (k as f32 / 0.96).round() as u32)
}

impl Onglet for Ici {
    fn demarrer(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.langue = langue_voulue(&d);
        let ici = d.clone();
        c.faire("ancien", move || sauf(|| reprise::trouver(&ici).map(|a| (a, crate::batteries::autre_ouvert(&ici)))).flatten());
        c.faire("bilan", move || remplacer::bilan(&d).map(|b| (b, crate::maj::version_ici())));
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.lire_liens(c);
    }
    fn page(&self, e: &Etat) -> Contenu {
        let choix = LANGUES.iter().map(|(code, nom)| Choix::nouveau(t(nom), *code == self.langue, faire("langue", *code))).collect();
        let langue = Ligne::nouvelle(t("Langue (Language)"), t("Sans choix de ta part : en français si Windows est en français, en anglais sinon.")).droite(Droite::Menu(t("Langue (Language)"), choix, 170.0, true));
        let mut version = vec![self.version(e), Ligne::nouvelle(t("La page du projet"), t("Sur GitHub : le mode d'emploi, le code et toutes les versions.")).bouton(B::simple(t("Ouvrir"), faire("voir projet", "")))];
        version.extend(PLACES.map(|p| self.raccourci(p)));
        version.push(langue);
        let rien = Value::Null;
        let ancien = self.ancien.iter().map(|a| Ligne::nouvelle(t("Tes anciens réglages"), tf("Tes profils, tes logos et l'icône près de l'horloge sont restés dans un autre dossier : %1", &[&a.0.display()])).ton(Ton::Alerte).bouton(B::plein(t("Reprendre"), faire("voir ancien", Value::Null))));
        Contenu {
            intro: t("La version que tu as, une copie de tes réglages, et quoi faire quand quelque chose ne va pas."),
            parties: vec![
                Partie::lignes(t("Ta version"), version),
                Partie::lignes(t("Tes réglages"), ancien.chain(vec![
                    Ligne::nouvelle(t("Garder une copie"), t("Tes profils, l'apparence et les réglages de Windows que tu as changés, dans un fichier. Pour un nouveau PC, ou avant de réinstaller Windows.")).bouton(B::simple(t("Enregistrer"), faire("voir garder", false))),
                    Ligne::nouvelle(t("Retrouver une copie"), t("Tu vois ce qu'elle contient et tu choisis ce que tu reprends. Les logos des batteries et la taille de la barre se remettent dans leur onglet.")).bouton(B::simple(t("Choisir le fichier"), faire("reprendre", rien.clone()))),
                ]).collect()),
                Partie::lignes(t("Un souci ?"), vec![
                    Ligne::nouvelle(t("Signaler un problème"), t("Vérifie ton PC (écrans, barre des tâches, batteries, carte graphique) et prépare un message avec les dernières erreurs, sans ton nom ni tes dossiers. Tu le relis avant de l'envoyer.")).bouton(B::plein(t("Préparer"), faire("voir signaler", rien.clone())).si(self.prepare != Some("rapport"))),
                    Ligne::nouvelle(t("Problèmes déjà signalés"), t("Quelqu'un a peut-être déjà le même, avec la solution.")).bouton(B::simple(t("Voir"), faire("voir projet", "/issues?q=is%3Aissue"))),
                ]),
                Partie::lignes(t("Tu n'en veux plus ?"), vec![Ligne::nouvelle(t("Retirer Opti Monor"), t("Remet le PC comme avant : réglages de Windows, services, appareils, programme en arrière-plan et barre des tâches. Tu choisis quoi, puis tu supprimes le dossier.")).bouton(B::simple(t("Commencer"), faire("retirer", rien)).si(self.prepare != Some("restes")))]),
            ],
            ..Default::default()
        }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi.trim_start_matches("voir ") {
            "projet" => c.page_web(&format!("{}{}", signaler::PAGE, if v == "" { "" } else { "/issues?q=is%3Aissue" })),
            "site" => self.site(c),
            "nouveautes" => c.fiche(fiche_nouveautes(c.e)),
            "maj" => self.mettre_a_jour(c),
            "lien" => {
                let (Some(p), Some(d)) = (Place::de(&mot(&v[0])), c.dossier()) else { return };
                let oui = vrai(&v[1]);
                self.lecture += 1;
                let n = self.lecture;
                c.faire("lien", move || {
                    let r = sauf(|| liens::regler(p, &d, oui)).unwrap_or_else(|| Err(t("Windows n'a pas répondu.")));
                    let mut lus = sauf(|| liens::lire(&d));
                    if let Some(l) = lus.as_mut().filter(|_| pc::a_blanc()) {
                        l[p as usize] = if oui { vec![liens::Lien { fichier: Default::default(), ici: true }] } else { vec![] };
                    }
                    (n, p, oui, r, lus)
                });
            }
            "langue" => {
                let (Some(d), code) = (c.dossier(), mot(v)) else { return };
                if installation(c.e) {
                    return c.dire(t("Encore un instant : un changement est en cours."));
                }
                if let Err(e) = garder_langue(&d, &code) {
                    return c.dire(tf("La langue n'a pas pu être changée : %1", &[&e]));
                }
                self.langue = code;
                let avant = langue::anglais();
                langue::charger(&d.0);
                if langue::anglais() == avant {
                    return c.dire(t("C'est la langue affichée en ce moment."));
                }
                c.messager.suite(|a| a.tout_refaire());
            }
            "garder" => self.garder(vrai(v), c),
            "reprendre" if quoi == "reprendre" => self.reprendre(c),
            "reprendre" => {
                let Some(l) = &mut self.lue else { return };
                basculer(&mut l.voulues, &[PROFILS, ALLURE, REGLAGES, PROTECTIONS], v);
                c.fiche(l.fiche(c.e));
            }
            "retrouver" => self.retrouver(c),
            "ancien" if quoi == "ancien" => self.reprendre_ancien(c),
            "ancien" => self.ancien.iter().for_each(|a| c.fiche(fiche_ancien(a))),
            "ancien non" => {
                c.fermer_fiche();
                let (Some(d), Some(a)) = (c.dossier(), self.ancien.clone()) else { return };
                c.faire("ancien écarté", move || sauf(|| reprise::refuser(&d, &a)).unwrap_or_else(|| Err(t("Windows n'a pas répondu."))));
            }
            "signaler" => self.signaler(c),
            "enregistrer" => self.enregistrer(c),
            "partie" => {
                let n = v.as_u64().unwrap_or(0) as usize;
                match self.sans.iter().position(|x| *x == n) {
                    Some(i) => drop(self.sans.remove(i)),
                    None => self.sans.push(n),
                }
                self.fiche_message().into_iter().for_each(|f| c.fiche(f));
            }
            "copier" => self.copier(vrai(v), c),
            "retirer" => self.retirer(vrai(v), c),
            "remettre" if quoi == "remettre" => self.remettre(c),
            "remettre" => {
                let Some(r) = &mut self.retrait else { return };
                basculer(&mut r.gardes, &retirer::PARTIES.map(|x| x.0), v);
                c.fiche(r.fiche());
            }
            "fermer" => {
                let Some(d) = c.dossier() else { return };
                c.faire("montre", move || {
                    let (programme, arguments) = (format!("{}\\explorer.exe", pc::etendre("%SystemRoot%")), format!("/select,\"{}\"", d.exe().display()));
                    drop(effet(&format!("ouvrir {programme} {arguments}"), || systeme::ouvrir(&programme, &arguments)));
                });
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        let ici = c.e.page == ICI;
        match quoi {
            "bilan" => {
                if let Some((b, version)) = prendre::<Option<(remplacer::Bilan, String)>>(r).flatten() {
                    c.fiche(fiche_faite(c.e, &b, &version));
                }
                self.rallumer(c);
            }
            "depart" => prendre::<Option<String>>(r).flatten().into_iter().for_each(|s| c.dire(s)),
            "liens" => {
                let Some((_, lus)) = prendre::<(u32, Option<Lus>)>(r).filter(|x| x.0 == self.lecture) else { return };
                self.sans_reponse = lus.is_none();
                self.liens = lus.or(self.liens.take());
            }
            "lien" => {
                let Some((n, p, oui, fait, lus)) = prendre::<(u32, Place, bool, Rendu<()>, Option<Lus>)>(r) else { return };
                if n == self.lecture {
                    self.liens = lus.or(self.liens.take());
                }
                c.dire(match (fait, p) {
                    (Err(e), _) => tf("Windows n'a pas laissé changer ce raccourci : %1", &[&e]),
                    _ if !oui => t("Raccourci enlevé."),
                    (_, Place::Bureau) => t("Le raccourci est sur ton bureau."),
                    _ => t("C'est fait : ouvre le menu Démarrer et tape « Opti Monor »."),
                });
            }
            "+recu" => prendre::<String>(r).into_iter().for_each(|s| c.dire(s)),
            "recu" => {
                self.recoit = false;
                match prendre::<Rendu<()>>(r) {
                    Some(Ok(())) => self.installer(c),
                    Some(Err(e)) => c.dire(e),
                    None => {}
                }
            }
            "installe" => {
                c.liberer();
                match prendre::<(Rendu<bool>, Option<remplacer::Bilan>, String)>(r) {
                    Some((Ok(true), ..)) => c.agir(Action::Fermer),
                    Some((Ok(false), b, version)) => {
                        c.e.lu_mut::<Commun>().into_iter().for_each(|x| x.lu.version_opti = version.clone());
                        b.map(|b| fiche_faite(c.e, &b, &version)).into_iter().for_each(|f| repondre(c, f));
                        self.rallumer(c);
                    }
                    Some((Err(e), ..)) => {
                        c.dire(tf("La mise à jour n'a pas commencé : %1. Essaie « Télécharger sur le site ».", &[&e.trim_end_matches('.')]));
                        self.rallumer(c);
                    }
                    None => {}
                }
            }
            "garde" | "garde retrait" => {
                let Some(x) = prendre::<Option<Rendu<(String, bool)>>>(r).flatten() else { return };
                c.dire(match &x {
                    Ok((_, true)) => t("Copie gardée, mais dans le dossier d'Opti Monor : mets-la ailleurs, elle partirait avec lui."),
                    Ok((nom, _)) => tf("Copie gardée : %1. Mets-la sur une clé USB ou dans ton espace en ligne avant de changer de PC.", &[nom]),
                    Err(e) => tf("La copie n'a pas pu être enregistrée : %1", &[e]),
                });
                if let Some(retrait) = self.retrait.as_mut().filter(|_| quoi == "garde retrait") {
                    retrait.copie = Some(match x {
                        Ok((_, true)) => Err(t("Elle est dans le dossier d'Opti Monor : elle partirait avec lui. Garde-la ailleurs.")),
                        Ok((nom, _)) => Ok(tf("Gardée : %1.", &[&nom])),
                        Err(e) => Err(tf("Pas enregistrée : %1", &[&e])),
                    });
                    c.fiche(retrait.fiche());
                }
            }
            "copie" => match prendre::<Option<Rendu<(Pc, Copie)>>>(r).flatten() {
                Some(Ok((pc, copie))) => {
                    c.e.recevoir_pc(pc);
                    let lue = Lue::nouvelle(copie);
                    c.fiche(lue.fiche(c.e));
                    self.lue = Some(lue);
                }
                Some(Err(e)) => c.dire(e),
                None => {}
            },
            "rapport" => {
                self.prepare = None;
                let Some(r) = prendre::<Option<Rapport>>(r).flatten() else { return c.dire(t("Windows n'a pas répondu.")) };
                if !ici {
                    return; // parti ailleurs entre-temps : rien ne s'ouvre par-dessus
                }
                (self.rapport, self.sans) = (Some(r), vec![]);
                c.e.champs.remove(HISTOIRE);
                self.fiche_message().into_iter().for_each(|f| repondre(c, f));
            }
            // La petite fenêtre reste ouverte : la personne peut encore copier le message.
            "diagnostic" => match prendre::<Option<Rendu<String>>>(r).flatten() {
                Some(Ok(nom)) => c.dire(tf("Diagnostic enregistré dans « %1 » : tu peux l'envoyer sur Discord ou ailleurs.", &[&nom])),
                Some(Err(e)) => c.dire(tf("Le diagnostic n'a pas pu être enregistré : %1", &[&e])),
                None => {}
            },
            "restes" => {
                self.prepare = None;
                let Some(restes) = prendre::<Option<Restes>>(r).flatten() else { return c.dire(t("Windows n'a pas répondu.")) };
                if !ici {
                    return;
                }
                let r = Retrait { restes, gardes: vec![], copie: None, fini: None };
                repondre(c, r.fiche());
                self.retrait = Some(r);
            }
            "remis" => {
                let (Some(b), Some(r)) = (prendre::<retirer::Bilan>(r), &mut self.retrait) else { return };
                c.e.poser(b.restes.lus.clone());
                if let Some(d) = c.dossier() {
                    c.e.logos = Logos::lire(&d);
                }
                r.restes = b.restes.clone();
                r.fini = Some(b);
                repondre(c, r.fiche());
                self.lire_liens(c);
            }
            "montre" => c.agir(Action::Fermer),
            "ancien" => {
                let Some((a, ouvert)) = prendre::<Option<(Dossier, bool)>>(r).flatten() else { return };
                let a = &*self.ancien.insert(a);
                // Une seule fois, en s'ouvrant, et jamais par-dessus ce que la personne fait.
                if matches!(c.e.page, Page::Accueil | ICI) && !automatique::sans_fenetre() && c.dossier().is_some_and(|d| reprise::a_proposer(&d, ouvert)) {
                    c.fiche(fiche_ancien(a));
                }
            }
            "ancien écarté" => c.dire(match prendre::<Rendu<()>>(r) {
                Some(Err(e)) => tf("L'ancien programme des logos n'a pas pu être arrêté : %1", &[&e]),
                _ => t("Tu pourras encore les reprendre ici, dans l'onglet Opti Monor."),
            }),
            "ancien repris" => {
                c.liberer();
                match prendre::<Rendu<()>>(r) {
                    Some(Ok(())) => {
                        c.messager.suite(|a| a.tout_refaire());
                        c.dire(t("C'est repris : tes profils, tes logos et l'icône près de l'horloge sont là. L'ancien dossier n'a pas bougé."));
                    }
                    Some(Err(e)) => c.dire(tf("Tes réglages n'ont pas pu être repris, rien n'a changé : %1", &[&e])),
                    None => {}
                }
            }
            _ => {}
        }
    }
}
/// Ajoute la partie, ou l'enlève. Seulement une partie connue.
fn basculer(v: &mut Vec<&'static str>, connues: &[&'static str], cle: &Value) {
    let Some(cle) = connues.iter().find(|x| *cle == **x) else { return };
    match v.iter().position(|x| x == cle) {
        Some(n) => drop(v.remove(n)),
        None => v.push(cle),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::app::Messager;
    fn dossier(nom: &str) -> Dossier {
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-{nom}-{}", std::process::id())));
        let _ = std::fs::remove_dir_all(&d.0);
        std::fs::create_dir_all(d.donnee("")).unwrap();
        d
    }
    fn etat(d: &Dossier) -> Etat {
        Etat::nouveau(Some(d.clone()), d.0.join("rien.json"))
    }
    fn fiches(c: &mut Ctx) -> Vec<Fiche> {
        std::mem::take(&mut c.suites).into_iter().filter_map(|s| if let Suite::Fiche(f) = s { Some(*f) } else { None }).collect()
    }
    fn boutons(f: &Fiche) -> Vec<&str> {
        f.boutons.iter().map(|b| b.0.as_str()).collect()
    }
    fn lignes(f: &Fiche) -> Vec<String> {
        f.blocs.iter().filter_map(|b| if let Bloc::Lignes(v) = b { Some(v) } else { None }).flatten().map(|l| format!("{} : {}", l.titre, l.detail)).collect()
    }
    #[test]
    fn la_page() {
        langue::forcer(None);
        let d = dossier("page");
        let e = etat(&d);
        let mut o = Ici::default();
        let dit = |o: &Ici, p: Place| (o.raccourci(p).detail, o.raccourci(p).inactif);
        assert_eq!(dit(&o, Place::Bureau), ("Je regarde…".into(), true));
        o.sans_reponse = true;
        assert!(dit(&o, Place::Demarrer).0.starts_with("Windows n'a pas répondu. Rouvre"));
        let l = |ici| liens::Lien { fichier: Default::default(), ici };
        o.liens = Some([vec![l(false)], vec![l(false), l(true)]]);
        assert_eq!((dit(&o, Place::Bureau), o.raccourci(Place::Bureau).ton), (("Celui que tu as mène à un ancien dossier. Active-le pour le réparer.".into(), false), Ton::Alerte));
        assert!(matches!(&o.raccourci(Place::Demarrer).droite[0], Droite::Bascule(Some(true), _, a) if *a == faire("lien", json!(["Demarrer", false]))));
        let p = o.page(&e);
        assert_eq!(p.parties.iter().map(|p| p.titre.as_str()).collect::<Vec<_>>(), ["Ta version", "Tes réglages", "Un souci ?", "Tu n'en veux plus ?"]);
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn la_langue() {
        let d = dossier("langue");
        assert_eq!(langue_voulue(&d), "");
        for (code, ecrit) in [("en", "en"), ("", "windows"), ("fr", "fr")] {
            garder_langue(&d, code).unwrap();
            assert_eq!((std::fs::read_to_string(d.donnee("langue.txt")).unwrap().as_str(), langue_voulue(&d).as_str()), (ecrit, code));
        }
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn mise_a_jour() {
        langue::forcer(None);
        assert_eq!(a_la_main(&Logos(json!({})), false), "Prends le fichier ZIP « Opti-Monor-Rust ». Ferme Opti Monor, puis extrais-le par-dessus l'ancien dossier.");
        let s = a_la_main(&Logos(json!({ "Actif": true, "Raccourcis": false, "Jeux": true })), true);
        assert_eq!(s, "Prends le fichier ZIP « Opti-Monor-Rust ». Coupe les logos dans Batteries et « Changer de profil tout seul » dans Profils, ferme Opti Monor, puis extrais-le par-dessus l'ancien dossier. Tu as modifié la liste du mode Jeu : garde avant une copie de Config.psd1.");
        let d = dossier("maj");
        let mut e = etat(&d);
        let b = |ok, message: &str| remplacer::Bilan { ok, avant: "1.11.3".into(), liste: ok, message: message.into(), incomplet: false };
        let f = fiche_faite(&e, &b(false, "Un fichier est protégé."), "1.11.3");
        assert_eq!((f.titre.as_str(), f.texte.as_str()), ("La mise à jour n'a pas marché", "Un fichier est protégé. Rien n'a changé : tu as toujours la version 1.11.3."));
        assert!(!fiche_faite(&e, &remplacer::Bilan { incomplet: true, ..b(false, "x.") }, "1.11.3").texte.contains("Rien n'a changé"));
        let f = fiche_faite(&e, &b(true, ""), "1.12");
        assert_eq!((f.titre.as_str(), f.texte.contains("(nouvelle liste)")), ("Opti Monor 1.12 est installé", true));
        // Sans empreinte publiée, rien n'est reçu.
        let m = Messager::muet();
        let mut o = Ici::default();
        let mut c = Ctx::nouveau(&mut e, ICI, &m);
        o.agir("maj", &Value::Null, &mut c);
        assert!(!o.recoit && c.suites.iter().any(|s| matches!(s, Suite::Dire(x) if x.contains("l'empreinte du fichier") && x.ends_with("Essaie « Télécharger sur le site »."))));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn retrouver() {
        langue::forcer(None);
        let d = dossier("retrouver");
        let e = etat(&d);
        let mut copie = Copie::default();
        (copie.date, copie.application) = (dates::lire("2026-12-01T10:00:00"), "1.11.3".into());
        copie.profils = vec![json!({ "Id": "00000001", "Mode": "Jeu", "Nom": "Tir" }), json!({ "Id": "00000002", "Mode": "Bureau", "Nom": "Bureautique" })];
        copie.protections = vec![("VBS".into(), Voulu::Desactive)];
        copie.proteges = vec![("00000001".into(), "VBS".into(), "Desactive".into())];
        let mut l = Lue::nouvelle(copie);
        let f = l.fiche(&e);
        assert_eq!(f.texte, "Copie du 01/12/2026, faite avec la version 1.11.3. Décoche ce que tu ne veux pas. Un profil ne change rien tant qu'il n'est pas appliqué.");
        assert_eq!(lignes(&f)[0], "2 profils : Tir (Jeu), Bureautique. Ceux qui ont le même nom ici sont remplacés : Bureautique.");
        assert_eq!(lignes(&f)[2], "Réglages à risque : VBS (désactivé). Dans les profils : VBS.");
        assert_eq!([PROFILS, ALLURE, PROTECTIONS].map(|x| l.veut(x)), [true, true, false], "ce qui est à risque n'est jamais coché d'avance");
        basculer(&mut l.voulues, &[PROFILS, PROTECTIONS], &json!(PROTECTIONS));
        basculer(&mut l.voulues, &[PROFILS, PROTECTIONS], &json!(PROFILS));
        basculer(&mut l.voulues, &[PROFILS, PROTECTIONS], &json!("autre"));
        assert_eq!([PROFILS, PROTECTIONS].map(|x| l.veut(x)), [false, true]);
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn retirer() {
        langue::forcer(None);
        let mut r = Retrait { restes: Restes::default(), gardes: vec![], copie: None, fini: None };
        let f = r.fiche();
        assert_eq!((f.titre.as_str(), boutons(&f)), ("Il n'y a rien à remettre", vec!["Garder une copie", "Garder Opti Monor", "Fermer et montrer le dossier"]));
        assert_eq!(f.texte, "Pour finir, supprime le dossier d'Opti Monor. Tes profils sont dedans : gardes-en une copie si tu comptes revenir.");
        r.copie = Some(Ok("Gardée : x.json.".into()));
        r.restes.spotify = true;
        let fait = |souci| retirer::Fait { nom: "Services".into(), texte: "Comme avant.".into(), souci };
        r.fini = Some(retirer::Bilan { faits: vec![fait(false)], redemarrer: true, ..Default::default() });
        let f = r.fiche();
        assert_eq!((f.titre.as_str(), boutons(&f)), ("C'est fait", vec!["Garder Opti Monor", "Fermer et montrer le dossier"]));
        assert_eq!(f.texte, "Pour finir, supprime le dossier d'Opti Monor et redémarre le PC. Spotify a encore ses thèmes : « Revenir au Spotify normal », dans l'onglet Applis, avant de supprimer le dossier.");
        assert_eq!(lignes(&f), ["Services : Comme avant.", "Copie de tes réglages : Gardée : x.json."]);
        r.fini = Some(retirer::Bilan { faits: vec![fait(true)], ..Default::default() });
        r.copie = Some(Err("Pas enregistrée : plein".into()));
        let f = r.fiche();
        assert_eq!((f.titre.as_str(), boutons(&f)[0], f.texte.starts_with("Tu peux recommencer, ou continuer quand même. Pour finir")), ("Il reste quelque chose à remettre", "Recommencer", true));
        // Le nôtre n'est pas enlevé : supprimer le dossier n'est jamais proposé.
        r.fini = Some(retirer::Bilan { faits: vec![fait(true)], arrete: true, ..Default::default() });
        let f = r.fiche();
        assert_eq!((f.titre.as_str(), boutons(&f)), ("Opti Monor n'est pas retiré", vec!["Garder Opti Monor", "Recommencer"]));
        // Il ne reste parfois que nos fichiers, Ctrl + Maj + Échap ouvrant déjà celui de Windows : le texte est juste dans les deux cas.
        assert!(f.texte.starts_with("Le gestionnaire des tâches d'Opti Monor n'est pas encore enlevé") && !f.texte.contains("Ctrl + Maj + Échap"), "{}", f.texte);
        // Pareil quand la session de Windows s'ouvre encore avec nous.
        r.fini = Some(retirer::Bilan { faits: vec![fait(true)], arrete: true, d_abord: "D'abord.".into(), ..Default::default() });
        let f = r.fiche();
        assert_eq!((f.texte.as_str(), boutons(&f)), ("D'abord.", vec!["Garder Opti Monor", "Recommencer"]));
    }
    #[test]
    fn rien_par_dessus() {
        langue::forcer(None);
        let d = dossier("dessus");
        let mut e = etat(&d);
        let m = Messager::muet();
        let mut o = Ici { prepare: Some("rapport"), ..Default::default() };
        let r = || Box::new(Some(Rapport { titre: "Opti Monor".into(), parties: vec![("PC".into(), "a\nb".into()), ("Erreurs".into(), "c".into())] })) as Resultat;
        e.page = Page::Accueil;
        let mut c = Ctx::nouveau(&mut e, ICI, &m);
        o.recevoir("rapport", r(), &mut c);
        assert!(fiches(&mut c).is_empty() && o.prepare.is_none(), "parti ailleurs entre-temps");
        c.e.page = ICI;
        o.recevoir("rapport", r(), &mut c);
        assert_eq!(boutons(&fiches(&mut c)[0]), ["Fermer", "Enregistrer un fichier", "Copier", "Copier et ouvrir GitHub"]);
        o.agir("voir partie", &json!(0), &mut c);
        assert_eq!(lignes(&fiches(&mut c)[0]), ["PC : ", "Erreurs : c"]);
        assert!(!signaler::message("", o.rapport.as_ref().unwrap(), |n| !o.sans.contains(&n)).contains("[PC]"));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
