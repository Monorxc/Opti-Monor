//! Les batteries des appareils sans fil, et leurs logos dans la barre des tâches.
use super::*;
use crate::app::Action;
use crate::batteries::{pourcent, Batterie, Choix, Place, TAILLE};
use crate::etat::{Champ, Page};
use crate::langue::{lire, t, tf};
use crate::onglets::Glissiere;
use crate::recherche::{garde, mots_cherches};
use smooth_shapes::color::rgb;
use smooth_shapes::{rect, Rect};

/// Les lignes de cette page, pour la recherche.
pub const LIGNES: [(&str, &str); 8] = [
    ("Afficher les logos", "Un petit logo par appareil dans la barre des tâches, avec son pourcentage. Ils restent même quand Opti Monor est fermé."),
    ("Les afficher au démarrage de Windows", "Ils apparaissent dès l'ouverture de session, avec les derniers niveaux connus, puis se mettent à jour."),
    ("Les mettre à gauche", "Au début de la barre, dans la place vide. Pratique si tu as souvent beaucoup de fenêtres ouvertes : près de l'horloge, ils cachent alors un bout du dernier bouton."),
    ("Même taille que les icônes de la barre", "Les logos suivent la taille des icônes à côté de l'horloge. Coupe cette ligne pour choisir toi-même."),
    ("Taille des logos", "De 14 à 32 pixels, sans jamais dépasser de la barre des tâches."),
    ("Prévenir quand une batterie est faible", "Une notification Windows sous 15 %, une seule fois par décharge."),
    ("Place des logos", "Sur chaque écran : au début de la barre des tâches, à côté du logo Windows, ou à côté de l'horloge."),
    ("Déplacer les logos", "Un curseur par écran pour les écarter du bord, du logo Windows ou de l'horloge."),
];
/// Comme `LIGNES`, pour les manettes : le nom de la partie, puis son interrupteur.
pub const MANETTES: [(&str, &str); 2] = [
    ("Déconnecter une manette", "Un interrupteur par manette, branchée ou sans fil. Pareil avec un clic droit sur son logo, dans la barre des tâches."),
    ("Revient toute seule", "Sans fil : dès que tu appuies sur son bouton. Avec un câble : dès que tu le rebranches. Coupe cette ligne pour qu'elle reste déconnectée jusqu'à ce que tu la remettes ici, sauf avec l'adaptateur sans fil Xbox."),
];
/// Celles que cette version des logos ne montre pas.
pub fn cachees(par_ecran: bool) -> &'static [usize] {
    if par_ecran { &[2] } else { &[6, 7] }
}

/// Ce qu'il y a à droite d'une ligne.
pub(super) enum Droite {
    Bascule(bool, String, Action),
    Boutons(Vec<(String, Bouton, Action, bool)>),
    Taille(i64),
    Places(Vec<Segment>),
    /// Son nom, et ce qu'il règle en pixels.
    Curseur(String, Glissiere),
}
pub(super) struct Ligne {
    pub titre: String,
    pub detail: String,
    pub droite: Droite,
    pub actif: bool,
}

pub fn dessiner(e: &Etat, p: &mut Toile, large: f32) {
    let (x, l) = colonne(large);
    // À droite du titre : le champ, les deux vues et le bouton.
    let relire = t("Actualiser");
    let lb = p.large(&relire, 14.0, NORMAL).ceil() + 32.0;
    let mut droite = x + l - lb;
    p.bouton(rect(droite, TETE, lb, 38.0), &relire, None, Bouton::Simple, 14.0, Action::Actualiser);
    let vues = [(true, '\u{F0E2}', t("Cartes"), t("Afficher en cartes")), (false, '\u{EA37}', t("Liste"), t("Afficher en liste"))];
    let lv = vues.iter().map(|v| p.large(&v.2, 14.0, GRAS).ceil()).fold(0.0, f32::max) * 2.0 + 108.0;
    droite -= lv + 10.0;
    p.segments(droite, TETE, lv, 0.0, vues.into_iter().map(|(cartes, icone, nom, dit)| Segment { icone: Some(icone), ..Segment::nouveau(nom, dit, cartes != e.en_liste, Action::VueBatteries(!cartes)) }).collect());
    let titre_page = t("Batteries");
    let reste = droite - 10.0 - x - p.large(&titre_page, 30.0, TITRE) - 24.0;
    if reste >= 130.0 {
        let lc = reste.min(220.0);
        p.champ(rect(droite - 10.0 - lc, TETE, lc, 38.0), &e.filtre, &t("Rechercher ici"), e.curseur_de(Champ::Filtre), Action::Saisir(Champ::Filtre));
    }
    let mut y = grand_titre(p, &titre_page, x, (droite - x).max(80.0));

    let c = *p.t;
    let texte = |s: &str| (t(s), c.discret);
    let point = |k| (" ●".to_string(), k);
    y += 6.0;
    y += p.riche(
        vec![texte("En bleu"), point(c.haute), texte(" au-dessus de 50 %, en jaune"), point(c.moyenne), texte(" de 30 à 50 %, en orange"), point(c.basse), texte(" sous 30 %, en rouge"), point(c.critique), texte(" sous 15 %, en vert"), point(c.charge), texte(" pendant la charge. En pâle : l'appareil est éteint ou en veille, c'est sa dernière mesure.")],
        x + 1.0,
        y,
        l.min(780.0),
        14.0,
    ) + 22.0;

    let mots = mots_cherches(&e.filtre);
    let vues: Vec<&Batterie> = e.batteries.iter().flatten().filter(|b| garde(&[&lire(&b.nom), &b.detail()], &mots)).collect();
    let mut rien = vues.is_empty();
    if !vues.is_empty() {
        y = if e.en_liste { lister(p, &vues, x, y, l) } else { cartes(p, &vues, x, y, l) };
    }
    let message = match &e.batteries {
        None => t("Lecture en cours..."),
        Some(b) if !e.erreur_batteries.is_empty() => format!("{}{}", e.erreur_batteries, if b.is_empty() { String::new() } else { t(" Voici les derniers niveaux connus.") }),
        Some(b) if b.is_empty() => t("Aucune batterie trouvée. Allume tes appareils sans fil, puis clique sur « Actualiser ». Quelques marques ne sont pas encore lues."),
        _ => String::new(),
    };
    if !message.is_empty() && mots.is_empty() {
        y += 4.0;
        y += p.para(&message, x + 2.0, y, l, 14.0, NORMAL, c.discret, Align::Left) + 8.0;
    }

    let mut parties: Vec<(String, Vec<Ligne>)> = vec![];
    if e.rig_connu {
        parties.push((t("Ton casque RIG"), vec![rig(e)]));
    }
    if let Some(m) = e.manettes.as_ref().filter(|_| e.sait_couper) {
        parties.push((t(MANETTES[0].0), les_manettes(m)));
    }
    parties.push((t("Logos dans la barre des tâches"), logos(e)));
    parties.push((t("Tes autres logiciels de batterie"), autres(e)));
    for (nom, lignes) in parties {
        let gardees: Vec<Ligne> = lignes.into_iter().filter(|x| garde(&[&x.titre, &x.detail, &nom], &mots)).collect();
        if gardees.is_empty() {
            continue;
        }
        rien = false;
        y = titre(p, &nom, x, y + ENTRE) + 12.0;
        y = bloc(e, p, x, y, l, &gardees);
    }
    if rien && !mots.is_empty() {
        let s = tf("Rien ici pour « %1 ».", &[&e.filtre.trim()]);
        p.texte(&s, rect(x + 2.0, y, l, 24.0), style(14.0, NORMAL, c.discret));
        let nom = t("Chercher partout");
        let lb = p.large(&nom, 14.0, NORMAL).ceil() + 30.0;
        p.bouton(rect(x, y + 34.0, lb, 34.0), &nom, None, Bouton::Simple, 14.0, Action::ChercherPartout);
        y += 72.0;
    }
    p.d.taille = (large, y + MARGE);
}

const CARTE: f32 = 210.0;
fn cartes(p: &mut Toile, v: &[&Batterie], x: f32, y: f32, l: f32) -> f32 {
    // Les cartes remplissent la ligne, sans s'étaler quand elles sont peu nombreuses.
    let colonnes = (((l + PAS) / (CARTE + PAS)) as usize).max(1);
    let lc = ((l + PAS) / colonnes.min(v.len().max(3)) as f32 - PAS).min(280.0);
    let mut y = y;
    for (n, rang) in v.chunks(colonnes).enumerate() {
        if n > 0 {
            y += PAS;
        }
        let haut = |b: &Batterie| {
            let ch = b.en_charge();
            let reste = b.reste();
            let reste = if reste.is_empty() { 0.0 } else { 3.0 + p.haut(&reste, 13.5, NORMAL, lc - 32.0).ceil() };
            DEDANS + 124.0 + 10.0 + 38.0 + 4.0 + p.haut(&lire(&b.nom), 14.0, GRAS, lc - 32.0).ceil() + reste + if ch { 30.0 } else { 0.0 } + 4.0 + p.haut(&if ch { b.source() } else { b.mesure() }, 13.0, NORMAL, lc - 32.0).ceil() + 22.0
        };
        let h = rang.iter().map(|b| haut(b)).fold(0.0, f32::max);
        for (i, b) in rang.iter().enumerate() {
            carte(p, b, rect(x + i as f32 * (lc + PAS), y, lc, h));
        }
        y += h;
    }
    y
}
fn carte(p: &mut Toile, b: &Batterie, r: Rect) {
    let c = *p.t;
    let ch = b.en_charge();
    p.plaque(r, ARRONDI, Genre::Carte);
    if ch {
        p.degrade(r, ARRONDI, c.charge.alpha(0.20), c.charge.alpha(0.0), false);
        p.cadre(r, ARRONDI, 1.0, c.charge.alpha(0.45));
    }
    p.force = if b.veille { 0.55 } else { 1.0 };
    let (cx, cy) = (r.cx(), r.y + DEDANS + 62.0);
    let jauge = c.teinte(b.jauge());
    p.arc(cx, cy, 57.0, 9.0, 1.0, c.creux);
    let part = (b.pourcent.max(1) as f32 / 100.0).min(1.0);
    // Une lueur sous l'arc, comme une lumière dans le verre.
    p.arc(cx, cy, 57.0, 17.0, part, jauge.alpha(0.12));
    p.arc(cx, cy, 57.0, 9.0, part, jauge);
    p.appareil(&b.genre, (cx - 23.0, cy - 23.0), 46.0, c.teinte(b.dessin()), true);
    let (x, l) = (r.x + 16.0, r.w - 32.0);
    let mut y = r.y + DEDANS + 134.0;
    p.centre(&pourcent(b.pourcent), rect(x, y, l, 38.0), 30.0, TITRE, c.teinte(b.teinte()));
    y += 42.0;
    y += p.para(&lire(&b.nom), x, y, l, 14.0, GRAS, c.texte, Align::Center);
    let reste = b.reste();
    if !reste.is_empty() {
        y += 3.0 + p.para(&reste, x, y + 3.0, l, 13.5, NORMAL, if b.reste > 0 { c.texte } else { c.discret }, Align::Center);
    }
    let detail = if ch {
        let mot = t(if b.pourcent >= 100 { "Chargé" } else { "En charge" });
        let lb = p.large(&mot, 12.5, NORMAL).ceil() + 20.0;
        let badge = rect(cx - lb / 2.0, y + 7.0, lb, 21.0);
        p.boite(badge, 10.5, rgb(0x6ccb5f).alpha(if c.sombre { 0.08 } else { 0.20 }));
        p.centre(&mot, badge, 12.5, NORMAL, c.charge);
        y += 30.0;
        b.source()
    } else {
        b.mesure()
    };
    p.para(&detail, x, y + 4.0, l, 13.0, NORMAL, c.discret, Align::Center);
    p.force = 1.0;
}
fn lister(p: &mut Toile, v: &[&Batterie], x: f32, y: f32, l: f32) -> f32 {
    let c = *p.t;
    let mut ici = y;
    let n = p.d.panneaux.len();
    for (i, b) in v.iter().enumerate() {
        p.force = if b.veille { 0.55 } else { 1.0 };
        let (x, l) = (x + DEDANS, l - 2.0 * DEDANS);
        let h = p.ligne(x + 58.0, ici, l - 58.0, &lire(&b.nom), &b.detail(), 196.0, true);
        if i > 0 {
            p.boite(rect(x, ici, l, 1.0), 0.0, c.trait_);
        }
        let rond = rect(x, ici + (h - 42.0) / 2.0, 42.0, 42.0);
        p.boite(rond, 13.0, c.creux);
        p.appareil(&b.genre, (rond.cx() - 12.0, rond.cy() - 12.0), 24.0, c.teinte(b.dessin()), false);
        let (jx, jy) = (x + l - 180.0, ici + (h - 38.0) / 2.0);
        p.droite(&pourcent(b.pourcent), rect(jx, jy, 180.0, 27.0), 22.0, TITRE, c.teinte(b.teinte()));
        p.boite(rect(jx, jy + 32.0, 180.0, 6.0), 3.0, c.creux);
        p.boite(rect(jx, jy + 32.0, 1.8 * b.pourcent.clamp(0, 100) as f32, 6.0), 3.0, c.teinte(b.jauge()));
        ici += h;
    }
    p.force = 1.0;
    p.d.panneaux.insert(n, Panneau { r: rect(x, y, l, ici - y), rayon: ARRONDI, genre: Genre::Carte });
    ici
}

/// Jamais la souris ni le clavier : Batteries.exe ne donne que les manettes.
fn les_manettes(m: &crate::manettes::Manettes) -> Vec<Ligne> {
    use crate::manettes::Geste;
    let mut v: Vec<Ligne> = m.liste.iter().map(|x| {
        let nom = lire(&x.nom);
        let geste = if x.la() { Geste::Couper(x.clone()) } else { Geste::Remettre(x.clone()) };
        Ligne { detail: x.detail(), droite: Droite::Bascule(x.la(), tf("%1 connectée", &[&nom]), Action::Manette(geste)), titre: nom, actif: true }
    }).collect();
    if v.is_empty() {
        v.push(Ligne { titre: t("Aucune manette en ce moment"), detail: t("Branche-la ou allume-la : tu pourras la déconnecter d'ici."), droite: Droite::Boutons(vec![]), actif: true });
    }
    let (titre, detail) = (t(MANETTES[1].0), t(MANETTES[1].1));
    v.push(Ligne { detail, droite: Droite::Bascule(m.revient, titre.clone(), Action::Manette(Geste::Revient(!m.revient))), titre, actif: true });
    v
}
fn logos(e: &Etat) -> Vec<Ligne> {
    let actif = e.logos.oui("Actif");
    let ligne = |n: usize, oui: bool, dit: &str, c: Choix, actif: bool| Ligne { titre: t(LIGNES[n].0), detail: t(LIGNES[n].1), droite: Droite::Bascule(oui, t(dit), Action::Logos(c)), actif };
    let mut v = vec![ligne(0, actif, "Afficher les logos dans la barre des tâches", Choix::Afficher(!actif), true)];
    let d = e.logos.oui("Demarrage");
    v.push(ligne(1, d, "Afficher les logos au démarrage de Windows", Choix::Demarrage(!d), actif));
    if e.centree && !e.par_ecran {
        let g = e.logos.oui("Gauche");
        v.push(ligne(2, g, "Mettre les logos à gauche", Choix::Gauche(!g), actif));
    }
    for x in &e.ecrans {
        if !e.partout && !x.principal {
            let b = (t("Ouvrir ce réglage Windows"), Bouton::Simple, Action::ReglageWindows("ms-settings:taskbar"), true);
            v.push(Ligne { titre: x.titre.clone(), detail: t("Windows n'affiche pas la barre des tâches sur cet écran. Coche « Afficher ma barre des tâches sur tous les affichages »."), droite: Droite::Boutons(vec![b]), actif: true });
            continue;
        }
        if e.sait_couper && e.logos.sans_barre(&x.id) {
            let b = (t("Ouvrir Barre des tâches"), Bouton::Simple, Action::Aller(Page::BarreTaches), true);
            v.push(Ligne { titre: x.titre.clone(), detail: t("La barre des tâches est cachée sur cet écran, ses logos aussi. Pour la remettre : onglet Barre des tâches."), droite: Droite::Boutons(vec![b]), actif: true });
            continue;
        }
        let vu = !e.logos.masque(&x.id);
        v.push(Ligne { titre: x.titre.clone(), detail: x.nom.clone(), droite: Droite::Bascule(vu, tf("Logos sur %1", &[&x.titre]), Action::Logos(Choix::Ecran(x.id.clone(), x.titre.clone(), !vu))), actif });
        if vu && actif && e.par_ecran {
            placer(e, x, &mut v);
        }
    }
    let taille = e.taille_logos;
    v.push(ligne(3, taille == 0, "Logos à la même taille que les icônes", Choix::Taille(if taille == 0 { TAILLE.2 } else { 0 }), actif));
    if taille > 0 {
        v.push(Ligne { titre: t(LIGNES[4].0), detail: t(LIGNES[4].1), droite: Droite::Taille(taille), actif });
    }
    let a = e.logos.oui("Prevenir");
    v.push(ligne(5, a, "Prévenir quand une batterie est faible", Choix::Prevenir(!a), actif));
    v
}
/// La place des logos sur un écran, et de combien ils s'en écartent.
fn placer(e: &Etat, x: &crate::affichage::Ecran, v: &mut Vec<Ligne>) {
    let ici = e.logos.place(&x.id);
    let mut choix = vec![];
    if e.centree || ici == Place::Debut {
        choix.push((Place::Debut, "Début de la barre"));
    }
    if crate::systeme::windows_11() || ici == Place::Demarrer {
        choix.push((Place::Demarrer, "Logo Windows"));
    }
    choix.push((Place::Horloge, "Horloge"));
    if choix.len() > 1 {
        let titre = tf("Place sur %1", &[&x.titre]);
        let detail = t(match ici {
            Place::Debut => "Tout au début, dans la place vide.",
            Place::Demarrer if e.centree => "Juste à gauche du logo Windows. Ils le suivent quand il bouge, à chaque application ouverte ou fermée.",
            Place::Demarrer => "Ton logo Windows est au bord de l'écran : ils se mettent juste après ta dernière application, et la suivent.",
            Place::Horloge => "Juste à gauche de l'horloge. Avec beaucoup de fenêtres ouvertes, ils cachent un bout du dernier bouton.",
        });
        let segments = choix.into_iter().map(|(p, nom)| Segment::nouveau(t(nom), format!("{titre} : {}", t(nom)), p == ici, Action::Logos(Choix::Place(x.id.clone(), x.titre.clone(), p)))).collect();
        v.push(Ligne { titre, detail, droite: Droite::Places(segments), actif: true });
    }
    let valeur = e.glisse.as_ref().filter(|g| g.0 == x.id).map_or(e.logos.decalage(&x.id), |g| g.1);
    // Jusqu'à la moitié de l'écran, moins les boutons du milieu. Ils s'arrêtent d'eux-mêmes avant un bouton.
    let maxi = if e.centree { x.largeur / 2 - 400 } else { x.largeur - 800 }.clamp(200, 1200) as i64 / 10 * 10;
    let titre = tf("Déplacer les logos sur %1", &[&x.titre]);
    let detail = t(match ici {
        Place::Debut => "Vers la droite, depuis le début de la barre. Ils s'arrêtent avant les boutons.",
        Place::Demarrer if e.centree => "Vers la gauche, depuis le logo Windows.",
        Place::Demarrer => "Vers la droite, depuis ta dernière application.",
        Place::Horloge => "Vers la gauche, depuis l'horloge. Ils s'arrêtent avant les boutons.",
    });
    v.push(Ligne { detail, droite: Droite::Curseur(titre.clone(), Glissiere { page: Page::Batteries, cle: x.id.clone(), valeur, mini: 0, maxi: maxi.max(valeur), pas: 5 }), titre, actif: true });
}
fn rig(e: &Etat) -> Ligne {
    let titre = t("Lire la batterie du casque RIG");
    if e.logos.oui("Rig") {
        return Ligne { detail: t("Toutes les quatre minutes environ. Coupe cette ligne pour ne plus rien lui demander."), droite: Droite::Bascule(true, titre.clone(), Action::Logos(Choix::Rig(false))), titre, actif: true };
    }
    let r = &e.rig;
    if r.etat == "lu" {
        let niveau = format!("{}{}{}", if r.environ { t("environ ") } else { String::new() }, pourcent(r.pourcent), if r.charge { t(", en charge") } else { String::new() });
        return Ligne {
            titre: tf("Ton casque répond : %1", &[&niveau]),
            detail: t("Appuie sur le bouton du casque et écoute sa voix. Elle dit à peu près la même chose ?"),
            droite: Droite::Boutons(vec![(t("Oui, l'afficher"), Bouton::Plein(e.t.vif), Action::Logos(Choix::Rig(true)), true), (t("Non"), Bouton::Simple, Action::RigFaux, true)]),
            actif: true,
        };
    }
    let mut b = vec![(t(if r.etat.is_empty() || r.etat == "attente" { "Essayer" } else { "Réessayer" }), Bouton::Simple, Action::EssayerRig, r.etat != "attente")];
    if matches!(r.etat.as_str(), "muet" | "sans" | "faux") {
        b.push((t("Voir le détail"), Bouton::Simple, Action::DetailRig, true));
    }
    Ligne { titre, detail: r.phrase(), droite: Droite::Boutons(b), actif: true }
}
fn autres(e: &Etat) -> Vec<Ligne> {
    let mut v = vec![];
    for (i, a) in e.autres.iter().enumerate() {
        v.push(Ligne {
            titre: a.nom.into(),
            detail: t(if a.ouvert { "Ouvert. S'il affiche ses propres logos, tu les vois en double." } else { "Fermé." }),
            droite: Droite::Boutons(vec![(t(if a.ouvert { "Fermer" } else { "Ouvrir" }), Bouton::Simple, Action::Autre(i, true, !a.ouvert), true)]),
            actif: true,
        });
        let titre = tf("Ouvrir %1 au démarrage de Windows", &[&a.nom]);
        v.push(Ligne { detail: String::new(), droite: Droite::Bascule(a.demarre, titre.clone(), Action::Autre(i, false, !a.demarre)), titre, actif: true });
    }
    v
}

pub(super) fn bloc(e: &Etat, p: &mut Toile, x: f32, y: f32, l: f32, lignes: &[Ligne]) -> f32 {
    let mut ici = y;
    let n = p.d.panneaux.len();
    let accent = p.t.vif;
    let (x0, l0) = (x + DEDANS, l - 2.0 * DEDANS);
    for (i, li) in lignes.iter().enumerate() {
        let large = match &li.droite {
            Droite::Bascule(..) => 70.0,
            Droite::Boutons(b) => b.iter().map(|b| p.large(&b.0, 14.0, NORMAL).ceil() + 38.0).sum::<f32>() + 12.0,
            Droite::Taille(_) => 250.0,
            Droite::Places(s) => (s.iter().map(|s| p.large(&s.texte, 14.0, GRAS)).fold(0.0, f32::max).ceil() + 26.0) * s.len() as f32 + 26.0,
            Droite::Curseur(..) => 330.0,
        }.min(l0 * 0.66);
        let mut h = p.ligne(x0, ici, l0, &li.titre, &li.detail, large, i == 0);
        p.force = if li.actif { 1.0 } else { 0.45 };
        match &li.droite {
            Droite::Bascule(oui, dit, a) => p.bascule(rect(x0 + l0 - 46.0, ici + (h - 26.0) / 2.0, 46.0, 26.0), *oui, dit, accent, a.clone()),
            Droite::Boutons(b) => {
                let mut bx = x0 + l0;
                for (nom, genre, a, actif) in b.iter().rev() {
                    let lb = p.large(nom, 14.0, NORMAL).ceil() + 30.0;
                    bx -= lb;
                    p.force = if *actif { 1.0 } else { 0.45 };
                    p.bouton(rect(bx, ici + (h - 34.0) / 2.0, lb, 34.0), nom, None, *genre, 14.0, a.clone());
                    bx -= 8.0;
                }
            }
            Droite::Places(s) => {
                let textes: Vec<&str> = s.iter().map(|s| &*s.texte).collect();
                let haut = p.rangs(large - 20.0, 0.0, &textes, false).1 as f32 * 34.0 + 4.0;
                h = h.max(haut + 20.0);
                p.segments(x0 + l0 - large + 20.0, ici + ((h - haut) / 2.0).round(), large - 20.0, 0.0, s.clone());
            }
            Droite::Curseur(nom, g) => {
                let lv = 56.0;
                let r = rect(x0 + l0 - large + 20.0, ici + (h - 24.0) / 2.0, large - 20.0 - lv, 24.0);
                volets::curseur(p, r, g.part(), nom, Action::Curseur(g.clone()));
                p.droite(&format!("{} px", g.valeur), rect(r.right(), r.y, lv, 24.0), 13.0, NORMAL, e.t.discret);
            }
            Droite::Taille(n) => {
                let r = rect(x0 + l0 - 230.0, ici + (h - 24.0) / 2.0, 180.0, 24.0);
                volets::curseur(p, r, (*n - TAILLE.0) as f32 / (TAILLE.1 - TAILLE.0) as f32, &t("Taille des logos"), Action::TailleLogos);
                p.droite(&format!("{n} px"), rect(r.right(), r.y, 50.0, 24.0), 13.0, NORMAL, e.t.discret);
            }
        }
        p.force = 1.0;
        ici += h;
    }
    p.d.panneaux.insert(n, Panneau { r: rect(x, y, l, ici - y), rayon: ARRONDI, genre: Genre::Carte });
    ici
}
