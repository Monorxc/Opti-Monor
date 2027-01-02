//! Onglet Réglages : les interrupteurs de Windows, ce qui touche à la sécurité, et le point de restauration. Même contenu qu'Application.ps1, Securite.ps1 et Restauration.ps1.
use super::*;
use crate::adaptation::{conseil, ryzen, Materiel};
use crate::choix::{valeur_profil, Partie as Quoi, Valeur};
use crate::donnees::{mot, secondes};
use crate::energie::Alimentation;
use crate::langue::td;
use crate::conseilles::{self, Propose};
use crate::moteur::{Lu, Reglage, Reglages, Voulu};
use crate::pc;
use serde_json::json;
use std::time::Instant;

pub const TEXTES: &[(&str, &str)] = &[
    ("Remettre l'état d'origine ?", "Restore the original state?"),
    ("Allumer la protection du système ?", "Turn on system protection?"),
    ("Allumer et créer le point", "Turn on and create the point"),
    ("Les réglages n'ont pas encore été lus.", "The settings have not been read yet."),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("point", |v, _, _| creer_point(v["Allumer"] == true).map(|_| Value::Null))];

/// Ce qu'on sait des protections du PC, partagé par `e.poser`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Securite {
    /// Les antivirus inscrits dans Windows, et s'ils sont actifs.
    pub antivirus: Vec<(String, bool)>,
    /// La protection contre les falsifications : Windows garde Defender allumé.
    pub protege: bool,
    pub iommu: Option<bool>,
}
impl Securite {
    fn defender(&self) -> Option<bool> {
        self.antivirus.iter().find(|a| de_microsoft(&a.0)).map(|a| a.1)
    }
    /// Un autre antivirus, qui met Defender en retrait.
    fn autre(&self) -> Option<&str> {
        self.antivirus.iter().find(|a| a.1 && !de_microsoft(&a.0)).map(|a| a.0.as_str())
    }
}
/// Bitdefender contient aussi « Defender ».
fn de_microsoft(nom: &str) -> bool {
    nom.starts_with("Windows Defender") || nom.starts_with("Microsoft Defender")
}
fn lire_securite() -> Securite {
    let antivirus: Vec<(String, bool)> = pc::wmi("root\\SecurityCenter2", "SELECT displayName, productState FROM AntiVirusProduct").unwrap_or_default().iter()
        // État : 0 coupé, 1 actif, 2 en pause, 3 expiré.
        .map(|a| (a.get("displayName").map(mot).unwrap_or_default(), a.get("productState").and_then(|v| mot(v).parse::<i64>().ok()).unwrap_or(0) & 0xF000 == 0x1000))
        .collect();
    let mut s = Securite { antivirus, protege: true, iommu: None };
    if s.defender() == Some(true) {
        let d = crate::moteur::defender();
        s.protege = !d.present || d.protege;
    }
    // 3 : la protection de la mémoire contre les appareils est disponible, donc l'IOMMU est allumé dans le BIOS.
    s.iommu = pc::wmi("root\\Microsoft\\Windows\\DeviceGuard", "SELECT AvailableSecurityProperties FROM Win32_DeviceGuard").ok().and_then(|v| v.first()?.get("AvailableSecurityProperties").map(|x| crate::donnees::liste(x).into_iter().any(|n| mot(n) == "3")));
    s
}

/// Le dernier point de restauration.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub quand: Option<i64>,
    /// La protection du système est allumée.
    pub protege: bool,
}
const RESTAURATION: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\SystemRestore";
/// Le journal de Windows garde la date des points créés, même par Windows ou un installeur. Pas besoin d'être administrateur.
fn lire_point() -> Point {
    let q = "/q:*[System[Provider[@Name='System Restore'] and (EventID=8194)]]";
    let texte = pc::commande(&pc::systeme32("wevtutil.exe"), &["qe", "Application", q, "/c:1", "/rd:true", "/f:xml"], 15).map(|s| s.texte).unwrap_or_default();
    let quand = texte.split("SystemTime=").nth(1).and_then(|s| s.get(1..)?.split(['\'', '"']).next()).and_then(secondes);
    Point { quand, protege: pc::lire_nombre(RESTAURATION, "RPSessionInterval").unwrap_or(0) != 0 }
}
/// Demande les droits administrateur.
fn creer_point(allumer: bool) -> Rendu<()> {
    const ESPACE: &str = "root\\default";
    let accepte = |r: serde_json::Map<String, Value>| match r.get("ReturnValue").and_then(|v| v.as_i64()) {
        None | Some(0) => Ok(()),
        Some(n) => Err(n.to_string()),
    };
    if allumer {
        let disque = format!("{}\\", std::env::var("SystemDrive").unwrap_or("C:".into()));
        accepte(pc::wmi_appeler(ESPACE, "SystemRestore", "Enable", &[("Drive", json!(disque))])?)?;
    }
    // Windows refuse deux points en 24 heures : la limite est levée le temps de créer celui-ci, puis remise comme avant.
    let nom = "SystemRestorePointCreationFrequency";
    let avant = pc::lire(RESTAURATION, nom);
    pc::ecrire(RESTAURATION, nom, &pc::Reg::Mot(0))?;
    // 12 : « des réglages changent » ; 100 : le début d'un changement.
    let fait = pc::quoi_qu_il_arrive(|| pc::wmi_appeler(ESPACE, "SystemRestore", "CreateRestorePoint", &[("Description", json!("Opti Monor")), ("RestorePointType", json!(12)), ("EventType", json!(100))]).and_then(accepte));
    match avant {
        Some(v) => pc::ecrire(RESTAURATION, nom, &v)?,
        None => pc::enlever(RESTAURATION, nom)?,
    }
    fait
}

#[derive(Default)]
pub struct Ici {
    lue: Option<Instant>,
    /// Ce que montre la fenêtre « Réglages conseillés pour ton PC ».
    proposees: Vec<Propose>,
}

/// La ligne d'un réglage de Windows, avec son interrupteur. Sert aussi à Confidentialité.
pub fn ligne(e: &Etat, r: &Reglage) -> Ligne {
    let vide = Reglages::default();
    let regs = e.lu::<Reglages>().unwrap_or(&vide);
    let (lu, actif) = (regs.lu(&r.id), e.vue_active());
    // Un réglage qui ne suit pas les profils vaut pour tout le PC : il ne se change qu'avec le profil actif.
    let du_pc = actif || !r.profil();
    let depart = if du_pc { Some(lu.cle().to_string()) } else { valeur_profil(e.profil_vu(), Quoi::Reglage, &r.id).map(|v| v.texte().to_string()) };
    let bouge = !matches!(lu, Lu::Absent | Lu::Verrouille) && (actif || r.profil());
    // `Some(None)` : à retirer du profil.
    let voulu = e.attente.iter().find(|c| c.partie == Quoi::Reglage && c.id == r.id).map(|c| c.valeur.as_ref().map(|v| v.texte().to_string()));
    let affiche = match &voulu {
        Some(v) => v.clone(),
        None => depart.clone(),
    };
    let oui = match affiche.as_deref() {
        Some("Active") => Some(true),
        Some("Desactive" | "Absent") => Some(false),
        _ => None,
    };
    // En partie, inconnu, ou pas dans le profil affiché : le premier clic propose d'activer. Dans Confidentialité, de couper.
    let suivant = match oui {
        None if r.page == Page::Confidentialite => "Desactive",
        Some(true) => "Desactive",
        _ => "Active",
    };
    let attend = regs.redemarrer.contains(&r.id);
    let mut texte = t(match depart.as_deref() {
        None => "Pas dans ce profil",
        Some("Active") => "Activé",
        Some("Desactive") => "Désactivé",
        Some("Partiel") => "Activé en partie",
        Some("Absent") => "Absent de ce PC",
        Some("Verrouille") => if r.defender() { "Protégé par Windows" } else { "Géré par ton organisation" },
        _ => "État inconnu",
    });
    let mut ton = if matches!(lu, Lu::Partiel | Lu::Inconnu) { Ton::Alerte } else { Ton::Texte };
    if attend {
        (texte, ton) = (t("Redémarre le PC pour finir"), Ton::Alerte);
    }
    if !actif {
        ton = if depart.is_some() { Ton::Texte } else { Ton::Discret };
        if !r.profil() {
            (texte, ton) = (tf("%1, pour tout le PC", &[&texte]), Ton::Discret);
        }
    }
    if let Some(v) = &voulu {
        texte = t(match v.as_deref() {
            Some("Active") => "Sera activé",
            None => "Sera retiré du profil",
            _ => "Sera désactivé",
        });
        ton = Ton::Accent;
    }
    let c = conseil(r, e.lu::<Materiel>());
    let detail = format!("{} {}", r.texte("Description"), c.raison);
    let nom = r.nom_affiche();
    let mut l = Ligne::nouvelle(&nom, detail.trim()).marque(voulu.is_some()).droite(Droite::Etat(texte, ton));
    if actif {
        l = l.note(c.dire(), Ton::Discret);
    }
    if !actif && depart.is_some() && voulu != Some(None) && r.profil() {
        l = l.lien(t("Retirer de ce profil"), Action::Choisir(Quoi::Reglage, r.id.clone(), None));
    }
    l.droite.push(Droite::Bascule(oui, nom, Action::Choisir(Quoi::Reglage, r.id.clone(), Some(Valeur::Texte(suivant.into())))));
    l.si(bouge && e.libre())
}

/// Les lignes sans interrupteur d'un groupe : ce qui se règle dans le BIOS.
fn ligne_bios(e: &Etat, id: &str) -> Option<Ligne> {
    let (nom, texte, conseil) = match id {
        "Iommu" => ("IOMMU", "Empêche un appareil branché de lire toute la mémoire du PC. Aucun gain visible en jeu à le couper, et VALORANT peut l'exiger.", "Conseillé : activé"),
        "Boost" => {
            // Le Boost n'existe que sur les Ryzen de bureau.
            let puce = ryzen(&crate::adaptation::processeur());
            if puce.serie == 0 || e.lu::<Alimentation>().is_none_or(|a| a.portable) {
                return None;
            }
            ("Boost +200 MHz du processeur", if puce.bride { "Ton processeur est bridé d'usine à sa fréquence maximale : tu n'y gagnes rien, à part de la chaleur et de l'usure." } else { "Quelques % au mieux, contre plus de chaleur et un risque de plantages." }, "Déconseillé")
        }
        _ => return None,
    };
    let mut l = Ligne::nouvelle(t(nom), t(texte)).note(t(conseil), Ton::Discret);
    if id == "Iommu" {
        l = l.droite(match e.lu::<Securite>().and_then(|s| s.iommu) {
            None => Droite::Etat(t("État inconnu"), Ton::Alerte),
            Some(true) => Droite::Etat(t("Activé"), Ton::Texte),
            Some(false) => Droite::Etat(t("Désactivé"), Ton::Alerte),
        });
    }
    Some(l.bouton(B::simple(t("Guide"), Action::faire(Page::Conseils, "voir guide", json!(id))).nom(tf("Guide : %1", &[&t(nom)]))))
}
/// La ligne de Defender dit aussi quel antivirus protège vraiment le PC, et pourquoi l'interrupteur est gris.
fn ligne_defender(e: &Etat, r: &Reglage) -> (Ligne, Option<Bloc>) {
    let mut l = ligne(e, r);
    let mut boutons = true;
    if let Some(s) = e.lu::<Securite>() {
        let actif = s.defender();
        let mut etat = actif;
        if let Some(autre) = s.autre() {
            l.titre = tf("Antivirus %1", &[&autre]);
            l.detail = t("Il remplace Microsoft Defender, qui s'est mis en retrait. Il se coupe dans son propre menu, pas ici.");
            (etat, boutons) = (Some(true), false);
        } else if let (Some(x), true) = (s.antivirus.iter().find(|a| !de_microsoft(&a.0)), actif != Some(true)) {
            l.detail = tf("%1 est installé mais ne te protège pas en ce moment : il est coupé, ou son abonnement est fini. Relance-le, ou désinstalle-le pour que Defender reprenne sa place.", &[&x.0]);
        } else if actif == Some(true) {
            l.detail += &t(if s.protege { " La « protection contre les falsifications » est active : Windows le garde allumé. Pour pouvoir le couper ici, coupe-la d'abord dans Sécurité Windows." } else { " La « protection contre les falsifications » est coupée : l'interrupteur à droite peut donc le couper." });
        }
        // Sur la vue du PC, l'état vient de l'antivirus lu ici.
        if e.vue_active() && !l.marque {
            let (texte, ton) = match etat {
                None => ("État inconnu", Ton::Alerte),
                Some(true) => ("Activé", Ton::Texte),
                Some(false) => ("Désactivé", Ton::Alerte),
            };
            if let Some(x) = l.droite.first_mut() {
                *x = Droite::Etat(t(texte), ton);
            }
        }
    }
    let ouvrir = |nom: &str, a: &str| B::simple(t(nom), Action::faire(Page::Reglages, "voir page", json!([nom, a])));
    let v = vec![ouvrir("Sécurité Windows", "windowsdefender://threatsettings"), ouvrir("Exclure un dossier", "windowsdefender://exclusions"), B::simple(t("Le guide complet"), Action::faire(Page::Conseils, "voir guide", json!("Defender")))];
    (l, boutons.then_some(Bloc::Boutons(v)))
}
/// Les groupes de réglages d'une page.
pub fn groupes(e: &Etat, page: Page) -> Vec<Partie> {
    let Some(regs) = e.lu::<Reglages>() else { return vec![] };
    regs.catalogue.0.iter().filter(|g| g.page == page).filter_map(|g| {
        let mut lignes: Vec<Ligne> = g.lignes.iter().filter_map(|id| ligne_bios(e, id)).collect();
        let mut dessous = None;
        for r in &g.reglages {
            if r.defender() {
                let (l, b) = ligne_defender(e, r);
                lignes.push(l);
                dessous = b;
            } else if page != Page::Confidentialite || !crate::donnees::vrai(&r.v["Presence"]) || regs.lu(&r.id) != Lu::Absent {
                // Un programme qui n'est pas sur ce PC n'a pas de ligne.
                lignes.push(ligne(e, r));
            }
        }
        if lignes.is_empty() {
            return None;
        }
        let mut blocs = vec![Bloc::Lignes(lignes)];
        blocs.extend(dessous);
        Some(Partie::nouvelle(t(&g.nom), blocs))
    }).collect()
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        // Ces lectures prennent un quart de seconde.
        if self.lue.is_some_and(|q| q.elapsed().as_secs() < 10) {
            return;
        }
        self.lue = Some(Instant::now());
        c.faire("securite", lire_securite);
        c.faire("point", lire_point);
    }
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("Un interrupteur prépare le changement, « Appliquer les paramètres » en bas le fait pour de vrai et le garde dans ton profil. Tu peux ainsi en changer plusieurs avec une seule autorisation Windows. Ton état d'origine est sauvegardé avant le premier changement.");
        let Some(regs) = e.lu::<Reglages>() else { return Contenu { intro, ..Default::default() } };
        let (actif, libre) = (e.vue_active(), e.libre());
        let faire = |nom: &str, quoi: &str| B::simple(t(nom), Action::faire(Page::Reglages, quoi, Value::Null)).si(libre);
        let mut tete = vec![faire("Conseillé pour jouer", "conseil")];
        // Ces deux-là valent pour le PC, pas pour un profil.
        if actif {
            tete.push(faire("Tout réactiver", "tout"));
            tete.push(faire("Revenir à mon état d'origine", "origine").si(libre && !regs.origine.is_empty()));
        }
        let mut parties = groupes(e, Page::Reglages);
        let p = e.lu::<Point>().copied().unwrap_or_default();
        let quand = if !p.protege { t("La protection de Windows est coupée sur ce PC.") } else { p.quand.map_or_else(|| t("Pas de point récent."), |q| td("Dernier point : le {0:dd/MM/yyyy à HH:mm}.", q)) };
        let detail = tf("Une photo des réglages et des pilotes de Windows, pour revenir en arrière si le PC ne va plus. Tes fichiers ne sont pas concernés. %1", &[&if e.lu::<Point>().is_some() { quand } else { String::new() }]);
        parties.push(Partie::lignes(t("Revenir en arrière"), vec![Ligne::nouvelle(t("Point de restauration"), detail.trim()).bouton(faire("Revenir en arrière...", "voir retour")).bouton(faire("Créer un point", "creer")).si(e.lu::<Point>().is_some())]));
        Contenu { intro, tete, filtre: true, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let regs = c.e.lu::<Reglages>().cloned();
        match quoi {
            "conseil" | "tout" => {
                let Some(regs) = regs else { return c.dire(t("Les réglages n'ont pas encore été lus.")) };
                let (m, actif) = (c.e.lu::<Materiel>().cloned(), c.e.vue_active());
                for r in regs.catalogue.tous().filter(|r| r.page == Page::Reglages) {
                    let lu = regs.lu(&r.id);
                    let voulu = match quoi {
                        "tout" => (!crate::donnees::vrai(&r.v["SurDemande"]) && lu != Lu::Inconnu).then_some(Voulu::Active),
                        _ => conseil(r, m.as_ref()).etat,
                    };
                    let libre = !matches!(lu, Lu::Absent | Lu::Verrouille) && (actif || r.profil());
                    if let Some(x) = voulu.filter(|_| libre) {
                        c.e.mettre(Quoi::Reglage, &r.id, Some(Valeur::Texte(x.cle().into())));
                    }
                }
                let attend = c.e.attente.iter().any(|x| x.partie == Quoi::Reglage);
                c.dire(t(match (quoi, attend) {
                    ("tout", _) => "Vérifie les lignes marquées, puis applique. La virtualisation s'active à part.",
                    (_, true) => "Vérifie les lignes marquées, puis applique.",
                    _ if actif => "Tes réglages suivent déjà les conseils.",
                    _ => "Ce profil suit déjà les conseils.",
                }));
            }
            "origine" => {
                let Some(regs) = regs.filter(|r| !r.origine.is_empty()) else { return };
                let noms = regs.origine.iter().map(|id| format!("- {}", regs.noms([id.clone()]))).collect::<Vec<_>>().join("\n");
                let texte = tf("Ces réglages vont revenir à l'état d'avant l'application :\n\n%1\n\nContinuer ?", &[&noms]);
                let demandes = regs.origine.iter().map(|id| (id.clone(), Voulu::Origine)).collect();
                c.fiche(Fiche { titre: t("Remettre l'état d'origine ?"), texte, boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Continuer"), true, Action::ReglerWindows(demandes))], ..Default::default() });
            }
            "voir conseils" => {
                self.proposees = conseilles::proposes(c.e);
                match conseilles::fenetre(c.e, &self.proposees) {
                    Some(f) => {
                        conseilles::vue(c.e);
                        c.fiche(f);
                    }
                    None => c.dire(t("Tes composants n'ont pas encore été lus. Réessaie dans quelques secondes.")),
                }
            }
            "voir cocher" => {
                if let Some(p) = self.proposees.iter_mut().find(|p| v == p.id.as_str()) {
                    p.coche = !p.coche;
                }
                if let Some(f) = conseilles::fenetre(c.e, &self.proposees) {
                    c.fiche(f);
                }
            }
            "voir ailleurs" => {
                c.fermer_fiche();
                let cible = v[1].as_str().unwrap_or("");
                let page = match v[0].as_str() {
                    Some("Ecrans") => Page::Ecrans,
                    Some("Applis") => Page::Applis,
                    _ => Page::Conseils,
                };
                let n = c.e.index.iter().position(|x| x.page == page && x.titre == cible);
                c.agir(n.map_or(Action::Aller(page), Action::AllerA));
                if page == Page::Applis {
                    c.agir(Action::faire(page, "voir-vue", json!(3)));
                }
            }
            "voir page" => c.ouvrir(&t(v[0].as_str().unwrap_or("")), v[1].as_str().unwrap_or(""), "", ""),
            "voir retour" => c.ouvrir(&t("la restauration de Windows"), &pc::systeme32("rstrui.exe"), "", ""),
            "creer" if c.e.lu::<Point>().is_some_and(|p| !p.protege) && v.is_null() => c.fiche(Fiche {
                titre: t("Allumer la protection du système ?"),
                texte: t("La protection du système est coupée sur ce PC. Opti Monor va l'allumer sur le disque de Windows, qui y gardera quelques Go pour les points de restauration. Continuer ?"),
                boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Allumer et créer le point"), true, Action::faire(Page::Reglages, "creer", true))],
                ..Default::default()
            }),
            "creer" => {
                c.fermer_fiche();
                c.admin("cree", &t("Création du point de restauration. Ça peut prendre une minute..."), "point", json!({ "Allumer": v == &json!(true) }));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "securite" => {
                if let Some(s) = prendre::<Securite>(r) {
                    c.e.poser(s);
                }
            }
            "point" => {
                if let Some(p) = prendre::<Point>(r) {
                    c.e.poser(p);
                }
            }
            // Le compte rendu vient de ce que Windows a vraiment noté.
            "cree" => {
                let refus = matches!(prendre::<Rendu<Value>>(r), Some(Err(x)) if crate::admin::refuse(&x));
                c.faire("nouveau", move || (refus, lire_point()));
            }
            "nouveau" => {
                let Some((refus, p)) = prendre::<(bool, Point)>(r) else { return };
                let avant = c.e.lu::<Point>().and_then(|p| p.quand);
                c.e.poser(p);
                c.dire(match p.quand.filter(|q| Some(*q) != avant) {
                    Some(q) => td("Point de restauration créé le {0:dd/MM/yyyy à HH:mm}.", q),
                    None if refus => t("Autorisation administrateur refusée."),
                    None => t("Windows n'a pas créé le point de restauration."),
                });
            }
            _ => {}
        }
    }
}
