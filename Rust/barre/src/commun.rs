//! Ce que les barres de tous les écrans partagent : chaque chose est lue et gardée une seule fois.
use crate::aide::{Aide, Demande, Reponse};
use crate::avis::{self, Avis};
use crate::donnees::dossier_opti;
use crate::fenetres::{self, Epingle, Programme};
use crate::index::{lire_usages, Index};
use crate::musique::Musique;
use crate::systeme::{self, Rythme};
use crate::{etats, interface, lieux, noter, remplacer, M_AIDE, M_AVIS, M_ETATS, M_MESURES, M_MUSIQUE, T_HEURE};
use smooth_compose::{Bitmap, Gfx};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, SetTimer, ASFW_ANY};

/// Ce qu'une barre montre en ce moment : de quoi ne rien mesurer pour rien.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vue {
    pub cachee: bool,
    /// Un jeu la couvre.
    pub jeu: bool,
    /// L'îlot des mesures est à l'écran.
    pub systeme: bool,
    /// Ses courbes sont ouvertes.
    pub detail: bool,
    /// Une température est à l'écran.
    pub chaleur: bool,
}
/// Ce que l'aide vient d'apporter.
#[derive(Default)]
pub struct Arrive {
    pub icones: Vec<String>,
    pub epingles: bool,
    pub applications: bool,
    /// La personne a choisi un fichier de disposition.
    pub fichier: Option<(bool, String, PathBuf)>,
    pub images: bool,
}

pub type Icones = HashMap<String, Option<Rc<Bitmap>>>;
pub struct Commun {
    /// La fenêtre de la première barre : elle reçoit les nouvelles pour toutes.
    pub chef: HWND,
    pub gfx: Rc<Gfx>,
    pub aide: Aide,
    pub suivi: Arc<systeme::Suivi>,
    pub musique: Rc<Musique>,
    pub suivi_avis: Rc<avis::Suivi>,
    pub etats: etats::Suivi,
    pub opti: Option<PathBuf>,
    pub index: RefCell<Index>,
    pub icones: RefCell<Icones>,
    noms: RefCell<HashMap<String, String>>,
    demandees: RefCell<HashSet<String>>,
    /// Images des résultats de la recherche.
    pub images: RefCell<Icones>,
    pub usages: RefCell<HashMap<String, u32>>,
    pub fichier_usages: PathBuf,
    /// Celles de la barre de Windows, une fois lues.
    pub epingles: RefCell<Option<Vec<Epingle>>>,
    /// Ceux du menu Démarrer de Windows, dans son ordre. Vide : pas encore lus, ou Windows ne les donne pas.
    pub epingles_menu: RefCell<Vec<Epingle>>,
    lues: RefCell<(fenetres::Connues, Vec<String>)>,
    vues: RefCell<HashMap<usize, Vue>>,
    /// Les écrans sont éteints : personne ne regarde.
    pub eteint: Cell<bool>,
    /// La personne a demandé que l'écran reste allumé.
    pub eveil: RefCell<Option<crate::pilule::Eveil>>,
    /// « Modifier la barre » est ouvert.
    pub edition: Cell<bool>,
    /// Les fenêtres passées devant, la dernière d'abord.
    pub recentes: RefCell<Vec<isize>>,
    /// L'élément que la souris tient, les réglages gardés en dernier, et ceux d'avant, pour annuler.
    pub tire: RefCell<Option<crate::modifier::Tire>>,
    pub garde: RefCell<Option<crate::reglages::Reglages>>,
    pub histoire: RefCell<Vec<crate::reglages::Reglages>>,
    /// Ce qui a été annulé, et peut être refait.
    pub avenir: RefCell<Vec<crate::reglages::Reglages>>,
}

impl Commun {
    pub fn nouveau(chef: HWND, gfx: &Rc<Gfx>) -> Rc<Commun> {
        let f = chef.0 as isize;
        let fichier_usages = lieux::donnees().join("recherche.tsv");
        Rc::new(Commun {
            chef,
            gfx: gfx.clone(),
            aide: Aide::nouvelle(f, M_AIDE),
            suivi: systeme::suivre(f, M_MESURES),
            musique: Rc::new(Musique::suivre(f, M_MUSIQUE)),
            suivi_avis: Rc::new(avis::Suivi::suivre(f, M_AVIS)),
            etats: etats::Suivi::suivre(f, M_ETATS),
            opti: dossier_opti(&std::env::current_exe().unwrap_or_default()),
            index: Default::default(),
            icones: Default::default(),
            noms: Default::default(),
            demandees: Default::default(),
            images: Default::default(),
            usages: RefCell::new(lire_usages(&fichier_usages)),
            fichier_usages,
            epingles: Default::default(),
            epingles_menu: Default::default(),
            lues: Default::default(),
            vues: Default::default(),
            eteint: Cell::new(false),
            eveil: Default::default(),
            edition: Default::default(),
            recentes: Default::default(),
            tire: Default::default(),
            garde: Default::default(),
            histoire: Default::default(),
            avenir: Default::default(),
        })
    }

    /// Cette fenêtre vient de passer devant.
    pub fn passee_devant(&self, f: isize) {
        let mut r = self.recentes.borrow_mut();
        if r.first() != Some(&f) {
            r.retain(|x| *x != f && fenetres::existe(*x));
            r.insert(0, f);
        }
    }
    /// L'icône d'un programme, ou rien tant qu'elle n'est pas arrivée : elle est alors demandée.
    pub fn icone(&self, cle: &str, chemin: &str) -> Option<Option<Rc<Bitmap>>> {
        let i = self.icones.borrow().get(cle).cloned();
        if i.is_none() && self.demandees.borrow_mut().insert(cle.to_string()) {
            self.aide.demander(Demande::Programme(cle.into(), chemin.into()));
        }
        i
    }
    pub fn nom(&self, cle: &str, chemin: &str) -> String {
        // En attendant le vrai, celui de son fichier.
        self.noms.borrow().get(cle).cloned().unwrap_or_else(|| std::path::Path::new(chemin).file_stem().map_or_else(|| cle.to_string(), |s| s.to_string_lossy().into_owned()))
    }
    pub fn demander_image(&self, quoi: &str) {
        if !self.images.borrow().contains_key(quoi) && self.demandees.borrow_mut().insert(format!("image {quoi}")) {
            self.aide.demander(Demande::Image(quoi.into()));
        }
    }
    /// Les images des recherches passées ne restent pas en mémoire.
    pub fn oublier_images(&self) {
        self.images.borrow_mut().clear();
        self.demandees.borrow_mut().retain(|d| !d.starts_with("image "));
    }
    /// Range ce que l'aide a rapporté.
    pub fn recevoir(&self) -> Arrive {
        let mut a = Arrive::default();
        for r in self.aide.recues() {
            match r {
                Reponse::Programme(cle, d, nom) => {
                    self.icones.borrow_mut().insert(cle.clone(), d.map(|(l, h, px)| Bitmap::new(l, h, px)));
                    if !nom.is_empty() {
                        self.noms.borrow_mut().insert(cle.clone(), nom);
                    }
                    a.icones.push(cle);
                }
                Reponse::Image(q, d) => {
                    self.images.borrow_mut().insert(q, d.map(|(l, h, px)| Bitmap::new(l, h, px)));
                    a.images = true;
                }
                Reponse::Epingles(v) => {
                    let mut la = self.epingles.borrow_mut();
                    a.epingles |= la.as_ref() != Some(&v);
                    *la = Some(v);
                }
                Reponse::EpinglesMenu(v) => {
                    *self.epingles_menu.borrow_mut() = v;
                    a.applications = true;
                }
                Reponse::Applications(v) => {
                    self.index.borrow_mut().applications_lues(v);
                    a.applications = true;
                }
                Reponse::Fichier(e, nom, ou) => a.fichier = Some((e, nom, ou)),
                // Les applications du Store ne s'ouvrent pas sans l'Explorateur : il revient un moment.
                // Un programme sur le disque n'a pas besoin de l'Explorateur : le redemander poserait la question de Windows une deuxième fois.
                Reponse::Ouvert(q, false) if interface::tenue() && !q.to_lowercase().ends_with(".exe") => if crate::magasin::la() { interface::par_l_explorateur(&q) } else { interface::faire_revenir_pour(&q) },
                Reponse::Ouvert(q, false) => noter(&format!("Windows n'a pas pu ouvrir {q}")),
                Reponse::Ouvert(..) | Reponse::Rien => {}
            }
        }
        a
    }
    /// Une icône dont plus aucun programme ne se sert.
    pub fn oublier_icones(&self, garder: impl Fn(&str) -> bool) {
        let mut i = self.icones.borrow_mut();
        if i.len() > 80 {
            i.retain(|c, _| garder(c));
            self.demandees.borrow_mut().retain(|c| garder(c) || c.starts_with("image "));
        }
    }
    /// Ouvre un programme, un dossier, une page de réglages.
    #[cfg_attr(feature = "scenario", allow(dead_code))]
    pub fn ouvrir(&self, quoi: &str) {
        let Some(quoi) = crate::raccourcis::detourner(quoi) else { return };
        if interface::tenue() && quoi.starts_with("ms-settings:") {
            return interface::faire_revenir_pour(quoi);
        }
        self.lancer(quoi);
    }
    /// La même chose, sans se demander si l'Explorateur est là.
    #[cfg_attr(feature = "scenario", allow(dead_code))]
    pub fn lancer(&self, quoi: &str) {
        // L'aide ouvre à notre place : elle doit pouvoir laisser le programme passer devant.
        let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
        self.aide.demander(Demande::Ouvrir(quoi.into()));
    }

    /// Demande où enregistrer cette disposition, ou laquelle ouvrir.
    pub fn choisir_disposition(&self, enregistrer: bool, nom: &str) {
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(&format!("choisir {enregistrer} {nom}"));
        #[cfg(not(feature = "scenario"))]
        {
            let _ = unsafe { AllowSetForegroundWindow(ASFW_ANY) };
            self.aide.demander(Demande::Choisir(enregistrer, nom.into(), crate::langue::t("Disposition de la barre").into()));
        }
    }

    /// Les programmes ouverts, lus une fois pour toutes les barres.
    pub fn programmes(&self) -> Vec<Programme> {
        let mut l = self.lues.borrow_mut();
        let (connues, ordre) = &mut *l;
        fenetres::ouverts(connues, ordre)
    }
    pub fn avis(&self) -> Vec<Avis> {
        if remplacer::actif() {
            return crate::plateau::liste();
        }
        self.suivi_avis.liste.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// L'heure est relue tout de suite, et la suivante comptée : les secondes ne l'étaient plus.
    pub fn reveiller_l_heure(&self) {
        unsafe { SetTimer(Some(self.chef), T_HEURE, 15, None) };
    }
    /// Une barre dit ce qu'elle montre ; les lectures suivent.
    pub fn voir(&self, numero: usize, v: Option<Vue>) {
        match v {
            Some(v) => self.vues.borrow_mut().insert(numero, v),
            None => self.vues.borrow_mut().remove(&numero),
        };
        self.accorder_les_lectures();
    }
    pub fn eteindre(&self, oui: bool) {
        if self.eteint.replace(oui) != oui {
            self.accorder_les_lectures();
        }
    }
    fn accorder_les_lectures(&self) {
        let vues = self.vues.borrow();
        let aucune = self.eteint.get() || vues.values().all(|v| v.cachee);
        let utile = !self.eteint.get() && vues.values().any(|v| !v.cachee && (v.systeme || v.detail || v.chaleur));
        self.suivi.chaud.store(vues.values().any(|v| !v.cachee && v.chaleur), Ordering::Relaxed);
        self.suivi.detail.store(vues.values().any(|v| !v.cachee && v.detail), Ordering::Relaxed);
        self.suivi.regler(if !utile {
            Rythme::Rien
        } else if vues.values().any(|v| v.jeu) {
            // Un jeu tourne sur un autre écran.
            Rythme::Lent
        } else {
            Rythme::Normal
        });
        self.musique.pauser(aucune);
        self.suivi_avis.pauser(aucune || remplacer::actif());
    }
}
