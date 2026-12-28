//! Onglet Nettoyage : trois étapes au choix, puis Revo Uninstaller pour désinstaller un logiciel. Même contenu que Nettoyage.ps1 ; le travail lui-même est dans `nettoyer.rs`.
use super::maj::Commun;
use super::*;
use crate::donnees::vrai;
use crate::nettoyer::{self, Mesure, Rapport, ETAPES, HEURES};
use crate::{dates, pc};
use serde_json::json;
use std::time::Duration;

pub const TEXTES: &[(&str, &str)] = &[];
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

// ---------------------------------------------------------------- L'onglet ------

#[derive(Default)]
pub struct Ici {
    /// Les étapes décochées, le temps de cette ouverture.
    sans: [bool; 3],
    mesure: Option<Mesure>,
    lu: Option<Rapport>,
    /// Un nettoyage travaille à part, depuis cette heure.
    debut: Option<i64>,
}
impl Ici {
    fn etapes(&self) -> Vec<&'static str> {
        ETAPES.into_iter().zip(self.sans).filter(|x| !x.1).map(|x| x.0).collect()
    }
    /// Dit d'avance ce que ça donnerait : juste après une grosse installation, presque tout est trop récent. Windows\Temp et Prefetch ne se lisent qu'avec les droits : pas comptés.
    fn mesurer(&self, c: &mut Ctx) {
        if self.debut.is_none() {
            c.faire("mesure", || {
                let temp = nettoyer::temp_ici();
                nettoyer::permis(&temp).then(|| nettoyer::mesurer(&temp, Duration::from_secs(10)))
            });
        }
    }
    fn dire_mesure(&self) -> String {
        let Some(m) = &self.mesure else { return String::new() };
        let combien = if m.complet && m.libere < 1 << 20 { crate::langue::tp("$UI.TailleTemp.Text =", "rien") } else { format!("{} {}", crate::langue::tp("$UI.TailleTemp.Text =", if m.complet { "environ" } else { "au moins" }), pc::taille(m.libere)) };
        let garde = if m.garde >= 1 << 20 { tf(", %1 de moins de %2 heures à garder", &[&pc::taille(m.garde), &HEURES]) } else { String::new() };
        tf("Ton dossier temporaire : %1 à libérer%2.", &[&combien, &garde])
    }
    fn dire_suivi(&self) -> String {
        let Some(debut) = self.debut else {
            return self.lu.as_ref().map_or(String::new(), |r| tf("Dernier nettoyage le %1. %2", &[&dates::dans("{0:dd/MM/yyyy à HH:mm}", r.date), &r.bilan()]));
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
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.mesurer(c);
        c.agir(Action::faire(Page::Maj, "voir-ouvrir", Value::Null));
    }
    fn page(&self, e: &Etat) -> Contenu {
        let ligne = |n: usize, nom: &str, detail: &str| Ligne::nouvelle(t(nom), t(detail)).bascule(!self.sans[n], Action::faire(ICI, "voir etape", json!([n, self.sans[n]])));
        let lignes = vec![
            ligne(0, "Fichiers temporaires", "Vide Windows\\Temp, Prefetch et ton dossier temporaire. Les fichiers temporaires de moins de 12 heures sont gardés : un programme ouvert peut encore s'en servir.").note(self.dire_mesure(), Ton::Texte),
            ligne(1, "Périphériques débranchés", "Retire les traces des appareils qui ne sont plus branchés. Le Bluetooth est laissé, pour garder tes appairages."),
            ligne(2, "Nettoyage de disque Windows", "Lance l'outil de Windows avec les cases que tu as choisies (il les demande la première fois). Les rapports d'écran bleu sont gardés, pour l'onglet Événements. Peut prendre plusieurs minutes."),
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
            "nettoyer" => {
                let etapes = self.etapes();
                if etapes.is_empty() || self.debut.is_some() {
                    return;
                }
                if installation(c.e) {
                    return c.dire(t("Une installation est en cours : attends sa fin, elle se sert du dossier temporaire."));
                }
                c.admin("lance", &t("Nettoyage en cours..."), "nettoyer", json!({ "etapes": etapes, "temp": nettoyer::temp_ici().to_string_lossy() }));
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
                    (self.debut, self.lu, self.mesure) = (Some(dates::ici()), None, None);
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
    fn textes(c: &Contenu) -> String {
        format!("{c:?}")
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
