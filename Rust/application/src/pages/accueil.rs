//! L'accueil : le mode, ce qui se passe en ce moment, et quelques raccourcis.
use super::*;
use crate::app::Action;
use crate::batteries::pourcent;
use crate::donnees::{resume, Mode, Value};
use crate::etat::Page;
use crate::langue::{lire, t, tf};
use crate::souris::Souris;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};

pub fn dessiner(e: &Etat, p: &mut Toile, large: f32) {
    let (x, l) = colonne(large);
    let mut y = grand_titre(p, &e.titre_accueil(), x, l);
    y = explication(p, &t("Un clic change de mode. Le profil choisi règle alors la souris, les écrans et Windows d'un coup."), x, y, l) + 22.0;

    // Les deux modes, à la même hauteur.
    let lc = (l - PAS) / 2.0;
    let haut = [Mode::Bureau, Mode::Jeu].map(|m| mesurer_carte(e, p, m, lc)).into_iter().fold(0.0, f32::max);
    carte(e, p, Mode::Bureau, rect(x, y, lc, haut), large < 650.0);
    carte(e, p, Mode::Jeu, rect(x + lc + PAS, y, lc, haut), large < 650.0);
    y += haut;

    // Ce qui se passe : un seul verre, une colonne par sujet.
    y = titre(p, &t("En ce moment"), x, y + ENTRE) + 12.0;
    let colonnes = if large < 780.0 { 2 } else { 4 };
    let lt = l / colonnes as f32;
    let tuiles = tuiles(e);
    let haut = y;
    let place = p.d.panneaux.len();
    let trait_ = p.t.trait_;
    for (n, rang) in tuiles.chunks(colonnes).enumerate() {
        let h = rang.iter().map(|t| t.haut(p, e, lt)).fold(0.0, f32::max);
        if n > 0 {
            p.boite(rect(x + DEDANS, y, l - 2.0 * DEDANS, 1.0), 0.0, trait_);
        }
        for (i, t) in rang.iter().enumerate() {
            if i > 0 {
                p.boite(rect((x + i as f32 * lt).round(), y + 22.0, 1.0, h - 44.0), 0.0, trait_);
            }
            t.dessiner(p, e, rect(x + i as f32 * lt, y, lt, h));
        }
        y += h;
    }
    p.d.panneaux.insert(place, Panneau { r: rect(x, haut, l, y - haut), rayon: ARRONDI, genre: Genre::Carte });

    y = titre(p, &t("Ton PC"), x, y + ENTRE) + 12.0;
    y = bloc(p, x, y, l, &[(t("Réglages conseillés pour ton PC"), crate::conseilles::lien(e), Action::faire(Page::Reglages, "voir conseils", Value::Null), true)]);
    y = titre(p, &t("Applis et Mode Jeu"), x, y + ENTRE) + 12.0;
    y = bloc(
        p,
        x,
        y,
        l,
        &[
            (t("Fermer les lanceurs de jeux"), t("Steam, Epic, Riot, Battle.net... tous d'un coup, sans changer de mode."), Action::Mode("lanceurs", Value::Null), true),
            (t("Modifier la liste"), t("Les applis proposées à la fermeture et les services à mettre en pause ou à garder, dans le Bloc-notes."), Action::ModifierListe, true),
            (t("Dernier changement de mode"), t("Ce qui a été réglé, fermé, rouvert et mis en pause la dernière fois."), Action::Mode("dernier", Value::Null), e.dernier),
        ],
    );
    p.d.taille = (large, y + MARGE);
}

fn textes(e: &Etat, m: Mode) -> (String, String) {
    (e.texte_mode(m), resume(e.profils.choisi(m), &e.ecrans, &e.config))
}
fn mesurer_carte(e: &Etat, p: &Toile, m: Mode, l: f32) -> f32 {
    let (a, b) = textes(e, m);
    let l = l - 2.0 * DEDANS;
    DEDANS + 48.0 + 18.0 + p.haut(&a, 14.0, NORMAL, l).ceil() + 8.0 + p.haut(&b, 13.0, NORMAL, l).ceil() + 24.0 + 36.0 + 12.0 + 44.0 + DEDANS
}
fn carte(e: &Etat, p: &mut Toile, m: Mode, r: Rect, petit: bool) {
    let t_ = *p.t;
    let vif = if m == Mode::Jeu { t_.vif_jeu } else { t_.vif_bureau };
    let actif = m == e.mode();
    p.plaque(r, ARRONDI, Genre::Carte);
    if actif {
        // Le mode en cours est éclairé de l'intérieur.
        p.degrade(r, ARRONDI, vif.alpha(if t_.sombre { 0.30 * t_.dose(vif) } else { 0.20 }), vif.alpha(if t_.sombre { 0.03 } else { 0.0 }), false);
        p.cadre(r, ARRONDI, 1.0, vif.alpha(0.55));
    }
    let (x, l) = (r.x + DEDANS, r.w - 2.0 * DEDANS);
    let mut y = r.y + DEDANS;
    let carre = rect(x, y, 48.0, 48.0);
    if actif {
        p.boite(carre, 14.0, vif);
        p.degrade(carre, 14.0, Color::WHITE.alpha(0.24), Color::WHITE.alpha(0.0), false);
    } else {
        p.boite(carre, 14.0, vif.alpha(0.20));
    }
    let encre = if actif { t_.sur_accent } else if m == Mode::Jeu { t_.jeu } else { t_.bureau };
    if m == Mode::Jeu {
        p.chemin(crate::dessins::MANETTE_PLEINE, 28.0 / 24.0, (carre.cx() - 14.0, carre.cy() - 14.2), encre, 0.0);
    } else {
        p.icone('\u{E821}', carre, 22.0, encre);
    }
    let nom = m.nom();
    let taille = if petit { 20.0 } else { 25.0 };
    let mut place = l - 64.0;
    if actif {
        let mot = t("Actif");
        let b = p.large(&mot, 12.5, GRAS) + 20.0;
        let badge = rect(x + l - b, carre.cy() - 11.0, b, 22.0);
        p.boite(badge, 11.0, vif);
        p.centre(&mot, badge, 12.5, GRAS, t_.sur_accent);
        place -= b + 8.0;
    }
    // Le nom d'un profil se lit en entier tant que c'est possible.
    let taille = (taille * place / p.large(&nom, taille, TITRE).max(1.0)).clamp(16.0, taille);
    p.texte(&nom, rect(x + 64.0, y, place + 1.0, 47.0), style(taille, TITRE, t_.texte));
    y += 48.0 + 18.0;
    let (a, b) = textes(e, m);
    y += p.para(&a, x, y, l, 14.0, NORMAL, t_.texte, Align::Left) + 8.0;
    p.para(&b, x, y, l, 13.0, NORMAL, t_.discret, Align::Left);
    // Le bas des deux cartes est au même endroit, quelle que soit la longueur des textes.
    let bas = r.bottom() - DEDANS;
    let combo = rect(x, bas - 44.0 - 12.0 - 36.0, l, 36.0);
    let mot = t("Profil");
    let lm = p.large(&mot, 14.0, NORMAL).ceil();
    p.texte(&mot, rect(x, combo.y, lm + 1.0, 36.0), style(14.0, NORMAL, t_.discret));
    let choisi = crate::donnees::mot(&e.profils.choisi(m)["Nom"]);
    p.combo(rect(x + lm + 14.0, combo.y, l - lm - 14.0, 36.0), &lire(&choisi), &format!("{mot} : {nom}"), Action::ListeProfils(Some(m)));
    let genre = if e.bouton_plein(m) { Bouton::Plein(vif) } else { Bouton::Simple };
    p.bouton(rect(x, bas - 44.0, l, 44.0), &e.texte_bouton(m), None, genre, 15.0, Action::Passer(m));
}

struct Tuile {
    icone: char,
    nom: String,
    valeur: String,
    detail: String,
    batteries: bool,
    action: Action,
}
fn tuiles(e: &Etat) -> Vec<Tuile> {
    let f = |p: Page, (valeur, detail): (String, String)| Tuile { icone: p.fiche().0, nom: p.nom(), valeur, detail, batteries: false, action: Action::Aller(p) };
    let mut souris = f(Page::Souris, e.tuile_souris());
    if e.souris == Souris::Ferme {
        souris.action = Action::DemarrerGHub;
    }
    let vide = |s: String| (s, String::new());
    let b = match &e.batteries {
        Some(b) if !b.is_empty() => Tuile { batteries: true, ..f(Page::Batteries, vide(String::new())) },
        _ => f(Page::Batteries, (String::new(), if !e.erreur_batteries.is_empty() { e.erreur_batteries.clone() } else if e.batteries.is_none() { t("Lecture en cours...") } else { t("Aucun appareil sans fil trouvé.") })),
    };
    vec![souris, f(Page::Ecrans, e.tuile_ecrans()), b, f(Page::Maj, e.tuile_maj())]
}
const RANGEE: f32 = 24.0;
/// Le temps qui reste, juste sous le nom.
const RESTE: f32 = 17.0;
impl Tuile {
    fn haut(&self, p: &Toile, e: &Etat, l: f32) -> f32 {
        let l = l - 2.0 * DEDANS;
        let corps = if self.batteries {
            let tout = e.batteries.as_deref().unwrap_or_default();
            10.0 + tout.iter().take(4).map(|b| RANGEE + if b.reste > 0 { RESTE } else { 0.0 }).sum::<f32>() + if tout.len() > 4 { 20.0 } else { 0.0 }
        } else if self.valeur.is_empty() {
            14.0 + p.haut(&self.detail, 13.0, NORMAL, l).ceil()
        } else {
            10.0 + 33.0 + 3.0 + p.haut(&self.detail, 13.0, NORMAL, l).ceil()
        };
        (20.0 + 20.0 + corps + 22.0).max(130.0)
    }
    fn dessiner(&self, p: &mut Toile, e: &Etat, r: Rect) {
        let t_ = *p.t;
        let (x, l) = (r.x + DEDANS, r.w - 2.0 * DEDANS);
        p.icone(self.icone, rect(x, r.y + 20.0, 17.0, 20.0), 17.0, t_.accent);
        p.texte(&self.nom, rect(x + 26.0, r.y + 20.0, l - 26.0, 20.0), style(14.0, NORMAL, t_.discret));
        let mut y = r.y + 40.0;
        if self.batteries {
            y += 10.0;
            let tout = e.batteries.as_deref().unwrap_or_default();
            for b in tout.iter().take(4) {
                p.force = if b.veille { 0.55 } else { 1.0 };
                p.appareil(&b.genre, (x, y + 3.0), 17.0, t_.teinte(b.dessin()), false);
                let n = pourcent(b.pourcent);
                let ln = p.large(&n, 14.0, GRAS).ceil() + 1.0;
                p.texte(&lire(&b.nom), rect(x + 25.0, y, l - 25.0 - ln - 6.0, RANGEE), style(13.0, NORMAL, t_.texte));
                p.droite(&n, rect(x + l - ln, y, ln, RANGEE), 14.0, GRAS, t_.teinte(b.teinte()));
                y += RANGEE;
                if b.reste > 0 {
                    p.texte(&b.reste(), rect(x + 25.0, y - 4.0, l - 25.0, RESTE), style(12.0, NORMAL, t_.discret));
                    y += RESTE;
                }
            }
            p.force = 1.0;
            if tout.len() > 4 {
                p.para(&tf("et %1 de plus", &[&(tout.len() - 4)]), x, y + 2.0, l, 13.0, NORMAL, t_.discret, Align::Left);
            }
        } else {
            if !self.valeur.is_empty() {
                // Une fenêtre étroite : un peu plus petit plutôt que coupé.
                let taille = (26.0 * l / p.large(&self.valeur, 26.0, TITRE).max(1.0)).clamp(17.0, 26.0);
                p.texte(&self.valeur, rect(x, y + 10.0, l + 1.0, 33.0), style(taille, TITRE, t_.texte));
                y += 46.0;
            } else {
                y += 14.0;
            }
            p.para(&self.detail, x, y, l, 13.0, NORMAL, t_.discret, Align::Left);
        }
        let aide = if self.batteries { e.batteries.iter().flatten().map(|b| format!("{} : {}", lire(&b.nom), b.detail())).collect::<Vec<_>>().join("\n") } else { String::new() };
        let dit = if self.batteries { aide.replace('\n', " ") } else { format!("{} {}", self.valeur, self.detail) };
        p.zone(r.inset(6.0, 6.0), ARRONDI - 6.0, Role::Bouton, &tf("%1 : %2", &[&self.nom, &dit.trim()]), self.action.clone()).aide = aide;
    }
}

/// Des lignes qui mènent ailleurs, dans un même cadre ; rend le bas.
fn bloc(p: &mut Toile, x: f32, y: f32, l: f32, lignes: &[(String, String, Action, bool)]) -> f32 {
    let mut ici = y;
    let c = p.t.discret;
    let n = p.d.panneaux.len();
    for (i, (titre, detail, action, actif)) in lignes.iter().enumerate() {
        p.force = if *actif { 1.0 } else { 0.45 };
        let h = p.ligne(x + DEDANS, ici, l - 2.0 * DEDANS, titre, detail, 40.0, i == 0);
        p.icone('\u{E76C}', rect(x + l - DEDANS - 12.0, ici, 14.0, h), 12.0, c);
        p.zone(rect(x + 6.0, ici + 6.0, l - 12.0, h - 12.0), ARRONDI - 6.0, Role::Lien, titre, action.clone());
        ici += h;
    }
    p.force = 1.0;
    p.d.panneaux.insert(n, Panneau { r: rect(x, y, l, ici - y), rayon: ARRONDI, genre: Genre::Carte });
    ici
}
