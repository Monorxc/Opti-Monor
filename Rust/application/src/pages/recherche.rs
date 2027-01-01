//! Les résultats de la recherche.
use super::*;
use crate::app::Action;
use crate::etat::{Champ, Page};
use crate::langue::{t, tf};
use smooth_shapes::rect;

pub fn dessiner(e: &Etat, p: &mut Toile, large: f32) {
    let (x, l) = colonne(large);
    let c = *p.t;
    let mut y = grand_titre(p, &t("Recherche"), x, l);
    if e.etroit {
        p.champ(rect(x, y + 10.0, l.min(420.0), 38.0), &e.recherche, &t("Rechercher"), e.curseur_de(Champ::Recherche), Action::Saisir(Champ::Recherche));
        y += 52.0;
    }
    y = explication(p, &e.trouves.phrase, x, y, l) + 22.0;
    let haut = y;
    let n = p.d.panneaux.len();
    let aller = t("Aller");
    let lb = p.large(&aller, 14.0, NORMAL).ceil() + 30.0;
    for (i, k) in e.trouves.liste.iter().enumerate() {
        let Some(r) = e.index.get(*k) else { continue };
        let (x0, l0) = (x + DEDANS, l - 2.0 * DEDANS);
        let detail = if r.detail.is_empty() { r.lieu.clone() } else { format!("{}\n{}", r.lieu, r.detail) };
        let h = p.ligne(x0 + 38.0, y, l0 - 38.0, &r.titre, &detail, lb + 16.0, true);
        if i > 0 {
            p.boite(rect(x0, y, l0, 1.0), 0.0, c.trait_);
        }
        p.icone(r.page.fiche().0, rect(x0, y, 20.0, h), 18.0, c.accent);
        p.bouton(rect(x0 + l0 - lb, y + (h - 34.0) / 2.0, lb, 34.0), &aller, None, Bouton::Simple, 14.0, Action::AllerA(*k));
        if let Some(z) = p.d.zones.last_mut() {
            z.nom = tf("Aller à %1", &[&r.titre]);
        }
        y += h;
    }
    // Le même mot, cette fois dans les fichiers du PC.
    let ecrit = e.recherche.trim();
    if !ecrit.is_empty() {
        let (x0, l0) = (x + DEDANS, l - 2.0 * DEDANS);
        let chercher = t("Chercher");
        let lb = p.large(&chercher, 14.0, NORMAL).ceil() + 30.0;
        let titre = tf("Chercher « %1 » dans tes fichiers", &[&ecrit]);
        let h = p.ligne(x0 + 38.0, y, l0 - 38.0, &titre, &t("Sur tous tes disques, par son nom."), lb + 16.0, true);
        if y > haut {
            p.boite(rect(x0, y, l0, 1.0), 0.0, c.trait_);
        }
        p.icone(Page::Fichiers.fiche().0, rect(x0, y, 20.0, h), 18.0, c.accent);
        p.bouton(rect(x0 + l0 - lb, y + (h - 34.0) / 2.0, lb, 34.0), &chercher, None, Bouton::Simple, 14.0, Action::faire(Page::Fichiers, "voir chercher", ecrit));
        if let Some(z) = p.d.zones.last_mut() {
            z.nom = titre;
        }
        y += h;
    }
    if y > haut {
        p.d.panneaux.insert(n, Panneau { r: rect(x, haut, l, y - haut), rayon: ARRONDI, genre: Genre::Carte });
    }
    p.d.taille = (large, y + 30.0);
}
