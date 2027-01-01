//! Un onglet sans le dossier d'Opti Monor : il n'a rien à montrer, il dit quoi faire.
use super::*;
use crate::etat::Page;
use crate::langue::t;
use smooth_shapes::rect;

pub fn dessiner(p: &mut Toile, large: f32, page: Page) {
    let (gauche, l) = colonne(large);
    let c = *p.t;
    let haut = grand_titre(p, &page.nom(), gauche, l) + 22.0;
    let n = p.d.panneaux.len();
    let rond = rect(gauche + 28.0, haut + 28.0, 56.0, 56.0);
    p.boite(rond, 17.0, c.creux);
    p.icone(page.fiche().0, rond, 26.0, c.accent);
    let (x, lt) = (gauche + 108.0, l - 136.0);
    let mut y = haut + 28.0;
    y += p.para(&t("Dossier introuvable"), x, y, lt, 18.0, TITRE, c.texte, Align::Left) + 6.0;
    let dit = format!("{} {}", t("Je ne trouve pas le dossier d'Opti Monor à côté de cette version."), t("Extrais tout le ZIP, puis ouvre OptiMonorRust.exe dans le dossier extrait : il a besoin du dossier « Application » à côté de lui."));
    y += p.para(&dit, x, y, lt.min(640.0), 14.0, NORMAL, c.discret, Align::Left) + 28.0;
    p.d.panneaux.insert(n, Panneau { r: rect(gauche, haut, l, y - haut), rayon: ARRONDI, genre: Genre::Carte });
    p.d.taille = (large, y + 30.0);
}
