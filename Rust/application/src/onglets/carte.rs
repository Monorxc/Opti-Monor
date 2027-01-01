//! Onglet Carte graphique : les réglages du pilote AMD ou NVIDIA, lus et changés dans le pilote lui-même. Même contenu que Materiel.ps1 et CarteGraphique.ps1.
//! Il garde aussi la petite fenêtre « Sur mesure… » des écrans (`sur_mesure`), qui parle au même pilote.
use super::*;
use crate::gpu::{self, Materiel, Reglage};
use crate::sur_mesure::SurMesure;
use serde_json::json;

pub const TEXTES: &[(&str, &str)] = &[
    // Les noms que le pilote AMD leur donne dans toutes les langues.
    ("Radeon Anti-Lag", "Radeon Anti-Lag"),
    ("AMD Fluid Motion Frames", "AMD Fluid Motion Frames"),
    ("Radeon Super Resolution", "Radeon Super Resolution"),
    ("Radeon Boost", "Radeon Boost"),
    ("Radeon Chill", "Radeon Chill"),
    ("%1 FPS", "%1 FPS"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

enum Sorte {
    Interrupteur,
    Fps,
    Choix(&'static [(&'static str, i64)]),
}
/// Ce que chaque réglage montre : sa clé dans `gpu`, son nom, son explication.
struct Fiche3d(&'static str, &'static str, &'static str, Sorte);
const AMD: [Fiche3d; 9] = [
    Fiche3d("AntiLag", "Radeon Anti-Lag", "Réduit le délai entre ton clic et l'image. Utile dans les jeux rapides.", Sorte::Interrupteur),
    Fiche3d("FluidMotion", "AMD Fluid Motion Frames", "Ajoute des images calculées : plus fluide, mais un peu plus de délai. À éviter en compétitif.", Sorte::Interrupteur),
    Fiche3d("SuperResolution", "Radeon Super Resolution", "Calcule le jeu dans une résolution plus basse puis l'agrandit, pour gagner des FPS.", Sorte::Interrupteur),
    Fiche3d("Nettete", "Netteté de l'image", "Rend l'image plus nette (Radeon Image Sharpening), presque sans perte de FPS.", Sorte::Interrupteur),
    Fiche3d("Boost", "Radeon Boost", "Baisse la résolution pendant les mouvements rapides, pour gagner des FPS.", Sorte::Interrupteur),
    Fiche3d("Chill", "Radeon Chill", "Baisse les FPS quand tu ne bouges pas : moins de chaleur et de bruit.", Sorte::Interrupteur),
    Fiche3d("SynchroAmelioree", "Synchronisation améliorée", "Réduit les déchirures d'image sans bloquer les FPS.", Sorte::Interrupteur),
    Fiche3d("Verticale", "Synchronisation verticale", "Supprime les déchirures d'image, mais ajoute du délai.", Sorte::Choix(&[("Toujours désactivée", 0), ("Désactivée, sauf demande du jeu", 1), ("Activée, sauf refus du jeu", 2), ("Toujours activée", 3)])),
    Fiche3d("LimiteFps", "Limite de FPS", "Plafonne les images par seconde dans tous les jeux.", Sorte::Fps),
];
const NVIDIA: [Fiche3d; 5] = [
    Fiche3d("Latence", "Mode faible latence", "Réduit le délai entre ton clic et l'image. Utile dans les jeux rapides.", Sorte::Interrupteur),
    Fiche3d("Alimentation", "Gestion de l'alimentation", "En performances maximales, la carte reste à fond : plus stable, mais plus de chaleur.", Sorte::Choix(&[("Normale", 5), ("Adaptative", 0), ("Performances maximales", 1)])),
    Fiche3d("Verticale", "Synchronisation verticale", "Supprime les déchirures d'image, mais ajoute du délai.", Sorte::Choix(&[("Selon le jeu", 0x6092_5292), ("Désactivée", 0x0841_6747), ("Activée", 0x4781_4940), ("Rapide", 0x1888_8888)])),
    Fiche3d("LimiteFps", "Limite de FPS", "Plafonne les images par seconde dans tous les jeux.", Sorte::Fps),
    Fiche3d("Textures", "Qualité des textures", "Vers les performances : un peu plus de FPS, textures un peu moins fines.", Sorte::Choix(&[("Haute qualité", -10), ("Qualité", 0), ("Performances", 10), ("Hautes performances", 20)])),
];
const PALIERS_FPS: [i64; 22] = [30, 60, 75, 90, 117, 120, 141, 144, 162, 165, 177, 180, 200, 237, 240, 300, 357, 360, 477, 480, 497, 500];

fn fiche(marque: &str, cle: &str) -> Option<&'static Fiche3d> {
    let toutes: &'static [Fiche3d] = if marque == "AMD" { &AMD } else { &NVIDIA };
    toutes.iter().find(|f| f.0 == cle)
}
/// Les choix d'un menu : le texte, et la valeur du pilote. Vide : un interrupteur.
fn choix(f: &Fiche3d, r: &Reglage) -> Vec<(String, i64)> {
    match f.3 {
        Sorte::Interrupteur => vec![],
        Sorte::Choix(v) => v.iter().map(|(texte, n)| (t(texte), *n)).collect(),
        Sorte::Fps => {
            let fps = |n: i64| (tf("%1 FPS", &[&n]), n);
            let mut v = vec![(t("Aucune limite"), 0)];
            v.extend(PALIERS_FPS.into_iter().filter(|n| *n >= r.mini && (r.maxi == 0 || *n <= r.maxi)).map(fps));
            // Une limite choisie dans le logiciel de la carte est montrée quand même.
            if r.valeur != 0 && !PALIERS_FPS.contains(&r.valeur) {
                v.push(fps(r.valeur));
            }
            v
        }
    }
}
fn dire(f: &Fiche3d, r: &Reglage) -> String {
    if matches!(f.3, Sorte::Interrupteur) {
        return t(if r.valeur != 0 { "activé" } else { "désactivé" });
    }
    choix(f, r).into_iter().find(|c| c.1 == r.valeur).map_or_else(|| r.valeur.to_string(), |c| c.0)
}
/// Le pilote sait faire cette marque.
fn connue(marque: &str) -> bool {
    matches!(marque, "AMD" | "NVIDIA")
}
/// Tous les réglages lus, en texte, pour une mesure de FPS : « Synchronisation verticale », « Toujours désactivée ».
pub fn noms_et_etats(marque: &str, v: &[Reglage]) -> Vec<(String, String)> {
    v.iter().filter(|r| r.possible).filter_map(|r| fiche(marque, &r.cle).map(|f| (t(f.1), dire(f, r)))).collect()
}

type Lus = Rendu<Vec<Reglage>>;
fn lire_tout() -> (Materiel, Lus) {
    let m = gpu::lire();
    let r = if connue(m.marque()) { gpu::reglages(m.marque()) } else { Ok(vec![]) };
    (m, r)
}

#[derive(Default)]
pub struct Ici {
    /// `None` : pas encore lus.
    lus: Option<Lus>,
    /// Un changement est en route : une lecture partie avant lui ne compte plus.
    change: bool,
    sur_mesure: SurMesure,
}
impl Ici {
    /// Certains réglages en coupent d'autres (Chill coupe Anti-Lag, par exemple) : tout est relu, et c'est dit.
    fn bilan(&self, marque: &str, cle: &str, avant: &[Reglage]) -> String {
        let Some(Ok(apres)) = &self.lus else { return String::new() };
        let changes: Vec<(bool, String)> = apres
            .iter()
            .filter_map(|r| {
                let a = avant.iter().find(|a| a.cle == r.cle && a.valeur != r.valeur)?;
                let f = fiche(marque, &r.cle)?;
                Some((r.cle == cle, tf("%1 : %2 → %3", &[&t(f.1), &dire(f, a), &dire(f, r)])))
            })
            .collect();
        let Some(principal) = changes.iter().find(|c| c.0) else {
            let nom = fiche(marque, cle).map(|f| t(f.1)).unwrap_or_default();
            return tf("Le pilote n'a pas gardé ce changement (%1).", &[&nom]);
        };
        let autres: Vec<&str> = changes.iter().filter(|c| !c.0).map(|c| c.1.as_str()).collect();
        let suite = if autres.is_empty() { String::new() } else { tf(" Le pilote a aussi changé : %1.", &[&autres.join(", ")]) };
        format!("{}.{suite}", principal.1)
    }
}

impl Onglet for Ici {
    /// L'accueil, les conseils, les écrans et les mesures de FPS se servent aussi de ce que Windows dit de la carte.
    fn demarrer(&mut self, c: &mut Ctx) {
        c.faire("materiel", gpu::lire);
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        if !self.change {
            c.faire("lu", lire_tout);
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let m = e.lu::<Materiel>();
        let marque = m.map_or("", |m| m.marque());
        let titre = if connue(marque) { tf("Réglages %1", &[&marque]) } else { t("Réglages de la carte graphique") };
        let mut lignes = vec![];
        let texte = match (m, &self.lus) {
            (Some(_), Some(_)) if !connue(marque) => t("Disponible seulement avec une carte AMD ou NVIDIA."),
            (Some(_), Some(Err(x))) => x.clone(),
            (Some(m), Some(Ok(v))) => {
                for r in v {
                    let Some(f) = fiche(marque, &r.cle) else { continue };
                    let nom = t(f.1);
                    let regler = |n: i64| Action::faire(Page::CarteGraphique, "regler", json!([r.cle, n]));
                    let detail = if r.possible { t(f.2) } else { tf("%1 Pas disponible sur cette carte.", &[&t(f.2)]) };
                    let actif = r.possible && e.libre();
                    let l = Ligne::nouvelle(&nom, detail).si(actif);
                    lignes.push(if matches!(f.3, Sorte::Interrupteur) {
                        l.bascule(r.valeur != 0, regler((r.valeur == 0) as i64))
                    } else {
                        let v = choix(f, r).into_iter().map(|(texte, n)| Choix::nouveau(texte, n == r.valeur, regler(n))).collect();
                        l.droite(Droite::Menu(nom, v, 262.0, actif))
                    });
                }
                let nom = m.carte.as_ref().map(|c| c.nom.clone()).unwrap_or_default();
                tf("%1. Ce sont les réglages du pilote lui-même : ce que tu changes ici change aussi dans son logiciel, et inversement. C'est appliqué tout de suite. Si un jeu a son propre profil dans le logiciel, ce profil garde la priorité.", &[&nom])
            }
            _ => t("Lecture des réglages de ta carte graphique..."),
        };
        let logiciel = m.and_then(|m| m.logiciel.as_ref()).map(|l| B::simple(tf("Ouvrir %1", &[&t(l.0)]), Action::faire(Page::CarteGraphique, "logiciel", Value::Null)));
        Contenu { filtre: true, parties: vec![Partie::lignes(titre, lignes).texte(texte).tete(logiciel.into_iter().collect())], ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        if self.sur_mesure.agir(quoi, v, c) {
            return;
        }
        match quoi {
            // Dans le pilote, tout de suite : rien n'attend « Appliquer ».
            "regler" => {
                let marque = c.e.lu::<Materiel>().map_or("", |m| m.marque());
                let (cle, n) = (crate::donnees::mot(&v[0]), v[1].as_i64().unwrap_or(0));
                let Some(Ok(avant)) = self.lus.clone() else { return };
                if avant.iter().any(|r| r.cle == cle && r.valeur == n) {
                    return;
                }
                self.change = true;
                c.occuper("");
                c.faire("regle", move || {
                    let r = gpu::regler(marque, &cle, n);
                    (cle, avant, r, lire_tout())
                });
            }
            "logiciel" => {
                if let Some((nom, f)) = c.e.lu::<Materiel>().and_then(|m| m.logiciel.clone()) {
                    c.fermer_fiche();
                    c.ouvrir(&t(nom), &f, "", "");
                }
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        let Some(r) = self.sur_mesure.recevoir(quoi, r, c) else { return };
        match quoi {
            "materiel" => {
                if let Some(m) = prendre::<Materiel>(r) {
                    c.e.poser(m);
                }
            }
            "lu" => {
                if let Some((m, v)) = prendre::<(Materiel, Lus)>(r).filter(|_| !self.change) {
                    c.e.poser(m);
                    self.lus = Some(v);
                }
            }
            "regle" => {
                self.change = false;
                c.liberer();
                let Some((cle, avant, fait, (m, v))) = prendre::<(String, Vec<Reglage>, Rendu<()>, (Materiel, Lus))>(r) else { return };
                let marque = m.marque();
                c.e.poser(m);
                self.lus = Some(v);
                c.dire(match fait {
                    Ok(()) => self.bilan(marque, &cle, &avant),
                    Err(x) => x,
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn r(cle: &str, valeur: i64) -> Reglage {
        Reglage { cle: cle.into(), possible: true, valeur, mini: 30, maxi: 300 }
    }
    #[test]
    fn les_choix() {
        crate::langue::forcer(None);
        let limite = fiche("AMD", "LimiteFps").unwrap();
        let v = choix(limite, &r("LimiteFps", 170));
        assert_eq!((v[0].clone(), v.last().unwrap().clone(), v.len()), (("Aucune limite".to_string(), 0), ("170 FPS".to_string(), 170), 18), "de 30 à 300, et celle du logiciel");
        assert_eq!((dire(limite, &r("", 0)), dire(limite, &r("", 170)), dire(limite, &r("", 144))), ("Aucune limite".into(), "170 FPS".into(), "144 FPS".into()));
        assert_eq!(dire(fiche("AMD", "Chill").unwrap(), &r("Chill", 1)), "activé");
        let v = fiche("NVIDIA", "Verticale").unwrap();
        assert_eq!((dire(v, &r("", 0x6092_5292)), dire(v, &r("", 7))), ("Selon le jeu".into(), "7".into()));
        assert!(fiche("NVIDIA", "Chill").is_none());
        assert_eq!(noms_et_etats("AMD", &[r("Boost", 0), Reglage { possible: false, ..r("Chill", 0) }]), [("Radeon Boost".to_string(), "désactivé".to_string())]);
    }
    #[test]
    fn ce_qui_est_dit() {
        crate::langue::forcer(None);
        let avant = [r("AntiLag", 1), r("Chill", 0), r("Verticale", 1)];
        let bilan = |apres: Vec<Reglage>, cle: &str| Ici { lus: Some(Ok(apres)), ..Default::default() }.bilan("AMD", cle, &avant);
        assert_eq!(bilan(vec![r("AntiLag", 1), r("Chill", 0), r("Verticale", 3)], "Verticale"), "Synchronisation verticale : Désactivée, sauf demande du jeu → Toujours activée.");
        assert_eq!(bilan(vec![r("AntiLag", 0), r("Chill", 1), r("Verticale", 1)], "Chill"), "Radeon Chill : désactivé → activé. Le pilote a aussi changé : Radeon Anti-Lag : activé → désactivé.");
        assert_eq!(bilan(avant.to_vec(), "Chill"), "Le pilote n'a pas gardé ce changement (Radeon Chill).");
    }
}
