//! Onglet Alimentation : quand l'écran s'éteint, quand le PC se met en veille, et la puissance que Windows autorise. Même contenu qu'Alimentation.ps1.
use super::*;
use crate::choix::{Partie as Quoi, Valeur};
use crate::energie::{self, couper, dire, dire_duree, Alimentation, DUREES, MODES};
use serde_json::json;

pub const TEXTES: &[(&str, &str)] = &[];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

#[derive(Default)]
pub struct Ici;

/// Le menu d'une durée. `cote` : ce que devient la valeur entière quand cette durée change (un portable en a deux).
fn durees(nom: &str, debut: &str, ici: &str, rien: bool, cle: &str, actif: bool, cote: impl Fn(&str) -> String) -> Droite {
    let choisir = |v: Option<String>| Action::Choisir(Quoi::Alimentation, cle.into(), v.map(Valeur::Texte));
    let mut v = vec![];
    if rien {
        v.push(Choix::nouveau(t("Pas dans ce profil"), ici.is_empty(), choisir(None)));
    }
    // Une durée qui n'est pas dans la liste est montrée quand même : rien n'est caché.
    let autre = Some(ici.to_string()).filter(|x| !x.is_empty() && !DUREES.iter().any(|d| d.to_string() == *x));
    for d in autre.into_iter().chain(DUREES.iter().map(|d| d.to_string())) {
        v.push(Choix::nouveau(format!("{debut}{}", dire_duree(&d)), d == ici, choisir(Some(cote(&d)))));
    }
    Droite::Menu(nom.into(), v, 210.0, actif)
}

impl Onglet for Ici {
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("Quand Windows éteint l'écran et met le PC en veille. Chaque profil peut avoir ses durées : par exemple « jamais » en jeu, pour que l'écran ne s'éteigne pas quand tu joues à la manette.");
        let Some(a) = e.lu::<Alimentation>() else { return Contenu { intro, ..Default::default() } };
        let (actif, libre) = (e.vue_active(), e.libre());
        // Ce que montre la page : le choix en attente, sinon l'état du PC, ou ce que retient le profil regardé.
        let vaut = |cle: &str| e.valeur(Quoi::Alimentation, cle).map(|v| v.texte().to_string()).unwrap_or_default();
        let attend = |cle: &str| actif && !a.valeur(cle).is_empty() && vaut(cle) != a.valeur(cle);
        let encore = |cle: &str| if attend(cle) { tf("Encore : %1. ", &[&dire(cle, a.valeur(cle))]) } else { String::new() };
        let duree = |cle: &str, titre: &str, detail: String| {
            let v = vaut(cle);
            let (s, b) = if v.is_empty() { Default::default() } else { couper(&v) };
            let titre = t(titre);
            let mut l = Ligne::nouvelle(&titre, encore(cle) + &detail).marque(attend(cle)).si(libre);
            if a.portable {
                // L'autre durée ne bouge pas ; celle d'un profil qui n'en a pas est celle du PC.
                let (s0, b0) = couper(if v.is_empty() { a.valeur(cle) } else { &v });
                l = l.droite(durees(&format!("{titre} {}", t("sur secteur")), &t("Secteur : "), &s, !actif, cle, libre, |x| format!("{x},{b0}")));
                l.droite(durees(&format!("{titre} {}", t("sur batterie")), &t("Batterie : "), &b, !actif, cle, libre, |x| format!("{s0},{x}")))
            } else {
                l = l.droite(durees(&titre, "", &s, !actif, cle, libre, |x| x.to_string()));
                l
            }
        };
        // L'écran doit s'éteindre avant la mise en veille, sinon son réglage ne sert à rien.
        let secondes = |cle: &str| couper(&vaut(cle)).0.parse::<u64>().unwrap_or(0);
        let (ecran, veille) = (secondes("Ecran"), secondes("Veille"));
        let trop_tard = veille > 0 && a.veille_possible && (ecran == 0 || ecran > veille);
        let mut repos = vec![duree("Ecran", "Éteindre l'écran après", if trop_tard { tf("Le PC se met en veille avant, au bout de %1.", &[&dire_duree(&veille.to_string())]) } else { t("Les programmes continuent. Un mouvement de souris le rallume.") })];
        let mut maintenant = vec![Ligne::nouvelle(t("Éteindre l'écran"), t(if a.veille_moderne { "Sur ce PC, Windows peut aussi se mettre en veille. Bouge la souris ou appuie sur une touche pour revenir." } else if e.ecrans.len() > 1 { "Tous les écrans s'éteignent. Bouge la souris pour les rallumer." } else { "Bouge la souris pour le rallumer." }))
            .bouton(B::simple(t("Éteindre"), Action::faire(Page::Alimentation, "eteindre", Value::Null)))
            .si(libre)];
        let ouvrir = |titre: String, detail: String| Ligne::nouvelle(titre, detail).bouton(B::simple(t("Ouvrir Écrans"), Action::Aller(Page::Ecrans)));
        maintenant.extend(e.eteints.iter().map(|x| ouvrir(t("Écran éteint"), tf("« %1 » : tu le rallumes dans l'onglet Écrans.", &[&x.nom]))));
        if e.ecrans.len() > 1 {
            maintenant.push(ouvrir(t("Éteindre un seul écran"), t("Il reste éteint jusqu'à ce que tu le rallumes, dans l'onglet Écrans.")));
        }
        if a.veille_possible {
            repos.push(duree("Veille", "Mettre le PC en veille après", t("Tout se met en pause, tes applis restent ouvertes.")));
            maintenant.push(Ligne::nouvelle(t("Mettre le PC en veille"), t("Tes applis restent ouvertes. Un clic ou une touche le réveille.")).bouton(B::simple(t("Mettre en veille"), Action::faire(Page::Alimentation, "dormir", Value::Null))).si(libre));
        }
        let mode = if a.mode.is_empty() {
            let v = vec![Choix::nouveau(t("Selon le plan"), true, Action::faire(Page::Alimentation, "voir", Value::Null))];
            Ligne::nouvelle(t("Mode d'alimentation"), t("Se choisit avec le plan « Utilisation normale ».")).droite(Droite::Menu(t("Mode d'alimentation"), v, 290.0, false))
        } else {
            let ici = vaut("Mode");
            let choisir = |v: Option<&str>| Action::Choisir(Quoi::Alimentation, "Mode".into(), v.map(|v| Valeur::Texte(v.into())));
            let mut v = vec![];
            if !actif {
                v.push(Choix::nouveau(t("Pas dans ce profil"), ici.is_empty(), choisir(None)));
            }
            // Le dernier n'existe que sur certains PC : montré s'il est choisi, jamais proposé.
            v.extend(MODES.iter().enumerate().filter(|(n, m)| *n < 3 || m.0 == ici).map(|(_, m)| Choix::nouveau(t(m.1), m.0 == ici, choisir(Some(m.0)))));
            Ligne::nouvelle(t("Mode d'alimentation"), tf("%1« Équilibré » suffit sur un PC fixe : en jeu, le processeur monte déjà au maximum.", &[&encore("Mode")])).marque(attend("Mode")).droite(Droite::Menu(t("Mode d'alimentation"), v, 290.0, libre))
        };
        let plans = a.plans.iter().map(|p| Choix::nouveau(p.nom.clone(), p.actif, Action::faire(Page::Alimentation, "plan", json!([p.id, p.nom])))).collect();
        let tout_le_pc = if actif { String::new() } else { t("Vaut pour tout le PC : ne se change qu'avec le profil actif. ") };
        let plan = Ligne::nouvelle(t("Plan d'alimentation"), tf("%1« Utilisation normale » est conseillé, même pour jouer. « Haute performance » et « Ultimate » chauffent plus, sans gain visible en FPS.", &[&tout_le_pc])).droite(Droite::Menu(t("Plan d'alimentation"), plans, 290.0, actif && libre));
        Contenu {
            intro,
            parties: vec![Partie::lignes(t("Quand tu ne touches plus au PC"), repos), Partie::lignes(t("Puissance"), vec![mode, plan]), Partie::lignes(t("Tout de suite"), maintenant)],
            ..Default::default()
        }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            // Le plan vaut pour tout le PC, tout de suite : il n'attend pas « Appliquer ».
            "plan" => {
                let id = v[0].as_str().unwrap_or("").to_string();
                if c.e.lu::<Alimentation>().is_some_and(|a| a.plans.iter().any(|p| p.actif && p.id == id)) {
                    return;
                }
                c.occuper("");
                c.faire("plan", move || (energie::regler(&[("Plan".to_string(), id)]), energie::lire().ok()));
            }
            "eteindre" => c.faire("eteindre", energie::eteindre),
            "dormir" => c.faire("dormir", energie::dormir),
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "plan" => {
                c.liberer();
                let Some((fait, lu)) = prendre::<(Rendu<()>, Option<Alimentation>)>(r) else { return };
                let nom = lu.as_ref().and_then(|a| a.plans.iter().find(|p| p.actif)).map(|p| p.nom.clone()).unwrap_or_default();
                if let Some(a) = lu {
                    c.e.poser(a);
                }
                c.dire(match fait {
                    Ok(()) => tf("Plan « %1 » actif. Chaque plan a ses propres durées.", &[&nom]),
                    Err(x) => tf("Windows n'a pas gardé ce changement : %1", &[&x]),
                });
            }
            "dormir" => {
                if let Some(Err(_)) = prendre::<Rendu<()>>(r) {
                    c.dire(t("Windows a refusé la mise en veille. Essaie depuis le menu Démarrer : s'il refuse aussi, un pilote l'empêche."));
                }
            }
            _ => {}
        }
    }
}
