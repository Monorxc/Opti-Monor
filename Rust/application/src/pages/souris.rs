//! La souris Logitech : sa fréquence et ses DPI. Un choix attend « Appliquer les paramètres ».
use super::*;
use crate::app::Action;
use crate::choix::{texte_sans_souris, valeur_profil, Partie, Valeur};
use crate::etat::Champ;
use crate::langue::{t, tf};
use crate::souris::{Modele, Souris};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};

const EXPLICATION: &str = "Plus la fréquence (Hz) est haute, plus la souris réagit vite, mais plus elle consomme de batterie et de processeur. 1000 Hz suffisent en bureautique. Si un jeu perd des FPS quand tu bouges la souris, descends à 4000 ou 2000 Hz. Les DPI règlent la distance : plus ils sont hauts, plus le curseur va loin pour le même geste.";
/// La souris dessinée.
const LARGE: f32 = 190.0;
const HAUT: f32 = 304.0;

pub fn dessiner(e: &Etat, p: &mut Toile, large: f32) {
    let (x, l) = colonne(large);
    let mut y = grand_titre(p, &t("Souris"), x, l);
    y = explication(p, &t(EXPLICATION), x, y, l) + 22.0;
    let c = *p.t;
    let Souris::Prete(s) = &e.souris else {
        // Pas de souris à régler : dire pourquoi, et ce que le profil regardé lui demandera.
        let mut texte = texte_sans_souris(&e.souris);
        if !e.vue_active() {
            let lu = |partie| valeur_profil(e.profil_vu(), partie, "").map(|v| v.dire(partie, ""));
            let retient: Vec<String> = [lu(Partie::Souris), lu(Partie::Dpi)].into_iter().flatten().collect();
            if !retient.is_empty() {
                texte += &tf(" Le profil « %1 » la règle à %2.", &[&e.nom_vu(), &retient.join(&t(" et "))]);
            }
        }
        y += p.para(&texte, x, y, l.min(820.0), 14.0, NORMAL, c.texte, Align::Left) + 14.0;
        if e.souris == Souris::Ferme {
            let nom = t("Démarrer G HUB");
            p.force = if e.attente_ghub > 0 { 0.45 } else { 1.0 };
            let lb = p.large(&nom, 14.0, GRAS).ceil() + 36.0;
            p.bouton(rect(x, y, lb, 36.0), &nom, None, Bouton::Plein(c.vif), 14.0, Action::DemarrerGHub);
            p.force = 1.0;
            y += 36.0;
        }
        y = sans_ghub(e, p, x, y, l);
        p.d.taille = (large, y + MARGE);
        return;
    };
    // Le dessin à gauche, les choix à droite ; en dessous si la fenêtre est étroite.
    let cote = l >= 560.0;
    let (gauche, dedans) = (LARGE + 2.0 * 48.0, 32.0);
    let (dx, dy, dl) = if cote { (x + gauche, y + dedans, l - gauche - dedans) } else { (x + DEDANS, y + dedans + HAUT + 28.0, l - 2.0 * DEDANS) };
    let place = p.d.panneaux.len();
    let bas = choix(e, p, s, dx, dy, dl.min(560.0));
    let h = (bas - y).max(dedans + HAUT) + dedans;
    p.d.panneaux.insert(place, Panneau { r: rect(x, y, l, h), rayon: ARRONDI, genre: Genre::Carte });
    let mx = if cote { x + 48.0 } else { x + (l - LARGE) / 2.0 };
    dessin(e, p, s, rect(mx, if cote { y + (h - HAUT) / 2.0 } else { y + dedans }, LARGE, HAUT));
    y = sans_ghub(e, p, x, y + h, l);
    p.d.taille = (large, y + MARGE);
}
/// La ligne « Se passer de G HUB », sous la souris. Sans lui, la même ligne redonne seulement ses réglages à la souris.
fn sans_ghub(e: &Etat, p: &mut Toile, x: f32, y: f32, l: f32) -> f32 {
    use super::batteries::{bloc, Droite, Ligne};
    use crate::sans_ghub::Geste;
    let oui = e.logos.oui("Souris");
    if !e.sait_souris || !oui && matches!(e.souris, Souris::Inconnue | Souris::Aucune | Souris::SansGHub) {
        return y;
    }
    let (titre, detail) = match (e.ghub, oui) {
        (true, false) => ("Se passer de G HUB", "Opti Monor règle la souris lui-même. G HUB se ferme, ne part plus avec Windows et libère sa mémoire, environ 250 Mo."),
        (true, true) => ("Se passer de G HUB", "G HUB reste fermé. Ta souris retrouve ses réglages chaque fois qu'elle se rallume. Coupe cette ligne pour retrouver G HUB comme avant."),
        _ => ("Redonner ses réglages à la souris", "Elle oublie sa fréquence et ses DPI en s'éteignant. Opti Monor les lui redonne quand elle se rallume."),
    };
    let geste = if oui { Geste::Reprendre } else if e.ghub { Geste::Demander } else { Geste::Quitter };
    let ligne = Ligne { titre: t(titre), detail: t(detail), droite: Droite::Bascule(oui, t(titre), Action::GHub(geste)), actif: true };
    bloc(e, p, x, y + 18.0, l, &[ligne])
}

fn dessin(e: &Etat, p: &mut Toile, s: &Modele, r: Rect) {
    use crate::dessins::{BOUTONS, COQUE, FLANC};
    let c = *p.t;
    let b = Color::WHITE;
    let k = r.w / 100.0;
    let o = (r.x, r.y);
    let (haut, bas) = if c.sombre { (b.alpha(0.24), b.alpha(0.06)) } else { (b.alpha(0.98), b.alpha(0.62)) };
    p.chemin_degrade(COQUE, k, o, haut, bas, 160.0);
    // La couleur du mode monte du bas de la coque, comme une lumière posée dessous.
    p.chemin_degrade(COQUE, k, o, c.vif.alpha(0.0), c.vif.alpha(if c.sombre { 0.26 } else { 0.16 }), 160.0);
    let trait_ = if c.sombre { b.alpha(0.20) } else { Color::BLACK.alpha(0.14) };
    p.chemin(COQUE, k, o, trait_, 1.25);
    p.chemin(BOUTONS, k, o, trait_, 1.25);
    p.chemin(FLANC, k, o, b.alpha(if c.sombre { 0.28 } else { 0.0 }), 1.5);
    let molette = rect(r.cx() - 7.0, r.y + 19.0 * k, 14.0, 26.0 * k);
    for (g, a) in [(7.0, 0.07), (4.0, 0.12)] {
        p.boite(molette.inset(-g, -g), 7.0 + g, c.vif.alpha(a));
    }
    p.boite(molette, 7.0, c.vif);
    let y = r.y + 74.0 * k;
    let hz = e.valeur(Partie::Souris, "").map_or("–".into(), |v| v.nombre().to_string());
    p.centre(&hz, rect(r.x + 12.0, y, r.w - 24.0, 60.0), 46.0, TITRE, c.texte);
    p.centre("Hz", rect(r.x, y + 54.0, r.w, 24.0), 16.0, NORMAL, c.discret);
    if s.dpi > 0 {
        let dpi = e.valeur(Partie::Dpi, "").map_or("– DPI".into(), |v| v.dire(Partie::Dpi, ""));
        p.centre(&dpi, rect(r.x + 12.0, y + 92.0, r.w - 24.0, 26.0), 17.0, GRAS, c.accent);
    }
}

fn choix(e: &Etat, p: &mut Toile, s: &Modele, x: f32, mut y: f32, l: f32) -> f32 {
    let c = *p.t;
    let actif = e.vue_active();
    let nom = e.nom_vu();
    let (hz, dpi) = (e.valeur(Partie::Souris, ""), e.valeur(Partie::Dpi, ""));
    let touche_pas = || tf("Le profil « %1 » n'y touche pas.", &[&nom]);
    y += p.para(&s.nom, x, y, l, 24.0, TITRE, c.texte, Align::Left) + 2.0;
    let detail = match &hz {
        _ if !actif => if hz.is_some() { tf("Dans le profil « %1 »", &[&nom]) } else { touche_pas() },
        Some(v) if v.nombre() != s.frequence => tf("Encore à %1 Hz pour l'instant.", &[&s.frequence]),
        _ if s.directe => t("Réglée directement par Opti Monor, sans G HUB."),
        _ if s.integree => t("Mode mémoire intégrée : désactive-le dans G HUB pour changer la fréquence."),
        _ if s.branchee => t("Câble branché : la fréquence s'appliquera une fois la souris débranchée."),
        _ => t(if s.sans_fil { "Sans fil" } else { "Filaire" }),
    };
    y += p.para(&detail, x, y, l, 13.0, NORMAL, c.discret, Align::Left) + 22.0;
    let force = if e.libre() { 1.0 } else { 0.45 };
    let titre = |p: &mut Toile, s: &str, y: f32| p.texte(&t(s), rect(x, y, l, 20.0), style(14.0, GRAS, c.texte));

    titre(p, "Fréquence (Hz)", y);
    p.force = force;
    let puce = |partie: Partie, n: i64, texte: String, nom: String, choisi: &Option<Valeur>| {
        let v = Valeur::Nombre(n);
        let oui = choisi.as_ref() == Some(&v);
        Segment::nouveau(texte, nom, oui, Action::Choisir(partie, String::new(), Some(v)))
    };
    y = p.segments(x, y + 28.0, l, 78.0, s.frequences.iter().map(|f| puce(Partie::Souris, *f, format!("{f} Hz"), format!("{f} Hz"), &hz)).collect());
    if !actif && hz.is_some() {
        p.lien(&t("Retirer de ce profil"), x, y + 6.0, 24.0, Action::Choisir(Partie::Souris, String::new(), None));
        y += 30.0;
    }
    p.force = 1.0;
    if s.dpi == 0 {
        return y;
    }
    y += 28.0;
    titre(p, "Sensibilité (DPI)", y);
    p.force = force;
    let autres = [dpi.as_ref().map_or(0, Valeur::nombre), if actif { s.dpi } else { 0 }];
    y = p.segments(x, y + 28.0, l, 78.0, s.choix_dpi(&autres).into_iter().map(|d| puce(Partie::Dpi, d, d.to_string(), format!("{d} DPI"), &dpi)).collect()) + 12.0;
    let autre = t("Autre valeur");
    p.champ(rect(x, y, 112.0, 36.0), &e.dpi, &dpi.as_ref().map(Valeur::nombre).filter(|n| *n > 0).map_or(String::new(), |n| n.to_string()), e.curseur_de(Champ::Dpi), Action::Saisir(Champ::Dpi));
    if let Some(z) = p.d.zones.last_mut() {
        z.nom = t("Une autre valeur de DPI");
    }
    let lb = p.large(&autre, 14.0, NORMAL).ceil() + 30.0;
    p.bouton(rect(x + 120.0, y, lb, 36.0), &autre, None, Bouton::Simple, 14.0, Action::AutreDpi);
    y += 36.0;
    if !actif && dpi.is_some() {
        p.lien(&t("Retirer de ce profil"), x, y + 6.0, 24.0, Action::Choisir(Partie::Dpi, String::new(), None));
        y += 30.0;
    }
    p.force = 1.0;
    let detail = match &dpi {
        None if !actif => touche_pas(),
        Some(v) if actif && v.nombre() != s.dpi => tf("Encore à %1 DPI pour l'instant.", &[&s.dpi]),
        _ => String::new(),
    };
    if !detail.is_empty() {
        y += 8.0 + p.para(&detail, x, y + 8.0, l, 13.0, NORMAL, c.discret, Align::Left);
    }
    y
}
