//! Une page par onglet. Chacune dit seulement ce qu'elle contient ; la fenêtre s'occupe du reste.
pub mod accueil;
pub mod sans_dossier;
pub mod batteries;
pub mod ecrans;
pub mod menu;
pub mod recherche;
pub mod souris;
pub mod volets;

use crate::elements::*;
use crate::etat::Etat;
use smooth_compose::painter::Align;

/// De chaque côté de la page ; à droite, la barre de défilement y tient.
pub const MARGE: f32 = 36.0;
/// Entre deux parties de page.
pub const ENTRE: f32 = 32.0;
/// Entre deux cartes.
pub const PAS: f32 = 16.0;
/// Dans une carte.
pub const DEDANS: f32 = 24.0;
pub use crate::glace::ARRONDI;

/// La gauche et la largeur du contenu : au milieu quand la fenêtre est très large.
pub fn colonne(large: f32) -> (f32, f32) {
    let place = large - 2.0 * MARGE;
    let l = place.min(1120.0);
    (MARGE + ((place - l) / 2.0).round(), l)
}
/// Le titre d'une partie de page ; rend le bas.
pub fn titre(p: &mut Toile, s: &str, x: f32, y: f32) -> f32 {
    let c = p.t.texte;
    let h = p.note(s, x + 2.0, y, 700.0, 18.0, TITRE, c);
    y + h
}
/// En haut de la page : son titre, à la hauteur des boutons de droite.
pub const TETE: f32 = 12.0;
pub fn grand_titre(p: &mut Toile, s: &str, x: f32, l: f32) -> f32 {
    let c = p.t.texte;
    p.texte(s, smooth_shapes::rect(x, TETE - 3.0, l, 42.0), style(30.0, TITRE, c));
    TETE + 40.0
}
pub fn explication(p: &mut Toile, s: &str, x: f32, y: f32, l: f32) -> f32 {
    let c = p.t.sur_fond();
    y + 6.0 + p.note(s, x + 1.0, y + 6.0, l.min(780.0), 14.0, NORMAL, c)
}
pub fn dessiner(e: &Etat, p: &mut Toile, large: f32) {
    use crate::etat::Page;
    match e.page {
        Page::Accueil => accueil::dessiner(e, p, large),
        Page::Souris => souris::dessiner(e, p, large),
        Page::Ecrans => ecrans::dessiner(e, p, large),
        Page::Batteries => batteries::dessiner(e, p, large),
        Page::Recherche => recherche::dessiner(e, p, large),
        page => match e.onglet(page).filter(|_| e.dossier.is_some()) {
            Some(o) => crate::onglets::dessiner(e, p, large, page, &o.page(e)),
            None => sans_dossier::dessiner(p, large, page),
        },
    }
}
