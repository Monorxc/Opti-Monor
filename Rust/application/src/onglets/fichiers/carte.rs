//! Le dessin de la carte : un rectangle par dossier ou par fichier, sa surface dit la place prise. Sa forme vient de `espace::carte` ; ici, les couleurs, les noms et ce que chaque rectangle répond.
use super::{nombre, quoi, ICI};
use crate::app::Action;
use crate::elements::*;
use crate::fichiers::carte::{Autour, Cadre, Carte, Case, Sorte};
use crate::fichiers::{ecart_normal, Arbre};
use crate::langue::{t, tf};
use crate::pc::taille;
use serde_json::json;
use smooth_shapes::{rect, Rect};

/// Ce que la carte montre, préparé par l'onglet.
#[derive(Clone, Copy)]
pub struct Vue {
    /// Le dossier regardé.
    pub dossier: u32,
    pub hauteur: f32,
    /// Le disque entier, quand c'est lui qui est regardé.
    pub autour: Option<Autour>,
    /// Ce que le disque peut contenir : la part de chacun s'y compare.
    pub total: u64,
}
/// L'espace entre deux rectangles, partagé entre eux.
const JOUR: f32 = 1.0;

/// Une part en pour cent, sans jamais écrire « 0 % » pour ce qui existe.
fn part(n: u64, total: u64) -> String {
    let p = n as f64 * 100.0 / total.max(1) as f64;
    let s = if p >= 10.0 { format!("{p:.0}") } else if p >= 0.1 { format!("{p:.1}") } else { "< 0.1".into() };
    if crate::langue::anglais() { format!("{s}%") } else { format!("{} %", s.replace('.', ",")) }
}
/// La phrase de la bulle, pour un fichier ou un dossier.
fn bulle(a: &Arbre, c: &Case, v: &Vue) -> String {
    let o = a.objet(c.entree);
    let mut s = format!("{}\n{}\n{}", o.nom, o.chemin, tf("%1, %2 du disque", &[&taille(o.taille), &part(o.taille, v.total)]));
    if let Some((_, n)) = o.dossier {
        s += "\n";
        s += &if n == 1 { t("1 fichier") } else { tf("%1 fichiers", &[&nombre(n as u64)]) };
    }
    if !quoi(&o.chemin).is_empty() {
        s += "\n";
        s += &t(quoi(&o.chemin));
    }
    s
}
/// Dessine la carte ; rend son bas. L'arbre peut être encore en train de se remplir.
pub fn dessiner(p: &mut Toile, a: &Arbre, v: &Vue, x: f32, y: f32, l: f32) -> f32 {
    const BORD: f32 = 8.0;
    let r = rect(x, y, l, v.hauteur);
    p.plaque(r, crate::pages::ARRONDI, Genre::Carte);
    // Des nombres ronds : un bord posé entre deux pixels bave.
    let (ox, oy) = ((x + BORD).round(), (y + BORD).round());
    let c = Carte::new(a, v.dossier, Cadre::de((l - 2.0 * BORD).floor() as f64, (v.hauteur - 2.0 * BORD).floor() as f64), v.autour);
    let place = |q: &Cadre| {
        let (x0, y0, x1, y1) = (q.x.round() as f32, q.y.round() as f32, (q.x + q.l).round() as f32, (q.y + q.h).round() as f32);
        rect(ox + x0 + JOUR, oy + y0 + JOUR, x1 - x0 - 2.0 * JOUR, y1 - y0 - 2.0 * JOUR)
    };
    let niveaux = p.t.niveaux();
    // Un calque à elle : la page autour n'est pas repeinte quand la carte change, ni l'inverse.
    p.groupe(r, |p| {
        for c in &c.cases {
            let q = place(&c.cadre);
            if q.w >= 1.0 && q.h >= 1.0 {
                une_case(p, a, v, c, q, &niveaux);
            }
        }
    });
    if c.cases.is_empty() {
        let k = p.t.discret;
        p.centre(&if a.nombre() == 0 { t("Lecture en cours...") } else { t("Ce dossier est vide.") }, r, 14.0, NORMAL, k);
    }
    // Les vrais dossiers d'abord : c'est là que le clavier arrive. La place libre vient après eux.
    let autour = |c: &&Case| matches!(c.sorte, Sorte::Libre | Sorte::Inconnu);
    for c in c.cases.iter().filter(|c| !autour(c)).chain(c.cases.iter().filter(autour)) {
        let q = place(&c.cadre);
        if q.w >= 3.0 && q.h >= 3.0 {
            zone(p, a, v, c, q);
        }
    }
    y + v.hauteur
}
fn en_cours(v: &Vue) -> bool {
    v.autour.is_some_and(|x| x.en_cours)
}
/// Pourquoi Windows compte plus que ce qui a été lu : le nom de cette place, et ce qui est vrai d'elle. Rien n'est expliqué sans preuve.
fn inconnu(a: &Arbre, v: &Vue, ecart: u64) -> (String, String) {
    if en_cours(v) {
        (t("Pas encore lu"), t("La carte se remplit pendant la lecture."))
    } else if a.abimes > 0 {
        (t("Pas trouvé"), t("Une partie de la table de ce disque ne se lit pas : ce qu'elle décrit manque à la carte."))
    } else if a.fermes() > 0 {
        (t("Gardé fermé"), t("Windows compte cette place, mais ne laisse pas voir ce qui la prend : points de restauration, dossiers protégés, et la table du disque elle-même."))
    } else if ecart_normal(ecart, v.autour.map_or(0, |x| x.utilise)) {
        (t("Hors des fichiers"), t("Windows compte cette place, mais aucun fichier ne la prend : c'est ce qui sert à ranger le disque lui-même."))
    } else {
        (t("Pas trouvé"), t("Windows compte cette place, mais rien de ce qui a été lu ne la prend."))
    }
}
fn rayon(q: Rect) -> f32 {
    (q.w.min(q.h) / 4.0).min(6.0)
}
fn une_case(p: &mut Toile, a: &Arbre, v: &Vue, c: &Case, q: Rect, niveaux: &[smooth_shapes::color::Color; 6]) {
    let k = *p.t;
    let rond = rayon(q);
    let (nom, gras) = match c.sorte {
        Sorte::Dossier(_) => (a.nom_de(c.entree).to_string(), GRAS),
        Sorte::Fichier => (a.nom_de(c.entree).to_string(), NORMAL),
        Sorte::Reste(n) => (tf("%1 plus petits", &[&nombre(n as u64)]), NORMAL),
        Sorte::Libre => (t("Libre"), NORMAL),
        Sorte::Inconnu => (inconnu(a, v, c.taille).0, NORMAL),
    };
    match c.sorte {
        // Rien n'y est posé : un simple contour, et le verre se voit au travers.
        Sorte::Libre => p.cadre(q.inset(0.75, 0.75), rond, 1.5, k.survol_fort),
        Sorte::Reste(_) | Sorte::Inconnu => p.boite(q, rond, k.creux),
        // Une couleur unie : le texte s'y lit partout pareil, et une lumière sur chacun coûtait dix millisecondes par dessin.
        _ => p.boite(q, rond, niveaux[(c.profondeur as usize).min(niveaux.len() - 1)]),
    }
    let combien = || taille(c.taille);
    if c.ouvert {
        if c.titre {
            let (gauche, haut) = (rect(q.x + 6.0, q.y, q.w - 12.0, crate::fichiers::carte::TITRE as f32 - JOUR), 12.0);
            let s = combien();
            let ls = p.large(&s, haut, NORMAL).ceil();
            let ln = p.large(&nom, haut, gras).ceil();
            // Le nom passe avant : la taille ne s'écrit que si les deux tiennent.
            let deux = ln + ls + 14.0 <= gauche.w;
            p.texte(&nom, gauche, style(haut, gras, k.texte));
            if deux {
                p.droite(&s, gauche, haut, NORMAL, k.texte);
            }
        }
        return;
    }
    let grand = q.w >= 170.0 && q.h >= 90.0;
    let (tn, ligne) = if grand { (14.0, 20.0) } else { (12.0, 16.0) };
    if q.w < 34.0 || q.h < ligne {
        return;
    }
    let marge = if grand { 10.0 } else { 5.0 };
    // « mo... » n'apprend rien : la bulle dira tout.
    if q.w < 62.0 && p.large(&nom, tn, gras) > q.w - 2.0 * marge {
        return;
    }
    let haut = if grand { 8.0 } else { ((q.h - ligne) / 2.0).min(3.0) };
    p.texte(&nom, rect(q.x + marge, q.y + haut, q.w - 2.0 * marge, ligne), style(tn, gras, k.texte));
    if q.h >= haut + 2.0 * ligne {
        let s = combien();
        if p.large(&s, 12.0, NORMAL) <= q.w - 2.0 * marge {
            p.texte(&s, rect(q.x + marge, q.y + haut + ligne, q.w - 2.0 * marge, 16.0), style(12.0, NORMAL, k.texte));
        }
    }
}
fn zone(p: &mut Toile, a: &Arbre, v: &Vue, c: &Case, q: Rect) {
    let rond = rayon(q);
    let rien = Action::faire(ICI, "voir rien", crate::donnees::Value::Null);
    let (nom, aide, action, droit) = match c.sorte {
        Sorte::Dossier(_) | Sorte::Fichier => {
            let o = a.objet(c.entree);
            // Le chemin, jamais un numéro : entre ce menu et la réponse, la liste a pu changer.
            let menu = Action::faire(ICI, "voir menu", json!({ "chemin": o.chemin, "nom": o.nom, "taille": o.taille, "dossier": o.dossier.is_some(), "fichiers": o.dossier.map_or(1, |d| d.1) }));
            let action = if o.dossier.is_some() { Action::faire(ICI, "voir aller", o.chemin.as_str()) } else { menu.clone() };
            (format!("{}, {}", o.nom, taille(c.taille)), bulle(a, c, v), action, Some(menu))
        }
        Sorte::Reste(n) => {
            let ou = a.dossier_de(c.entree).unwrap_or(0);
            let s = format!("{}\n{}\n{}", tf("%1 plus petits", &[&nombre(n as u64)]), a.chemin(ou), taille(c.taille));
            (s.replace('\n', ", "), s, if ou == v.dossier { rien } else { Action::faire(ICI, "voir aller", a.chemin(ou)) }, None)
        }
        Sorte::Libre => (format!("{}, {}", t("Libre"), taille(c.taille)), format!("{}\n{}", t("La place libre"), tf("%1, %2 du disque", &[&taille(c.taille), &part(c.taille, v.total)])), rien, None),
        Sorte::Inconnu => {
            let (nom, s) = inconnu(a, v, c.taille);
            (format!("{nom}, {}", taille(c.taille)), format!("{}\n{s}", taille(c.taille)), rien, None)
        }
    };
    let z = p.zone(q, rond, Role::Case, &nom, action);
    (z.aide, z.survol, z.droit) = (aide, false, droit);
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn les_parts() {
        crate::langue::forcer(None);
        let vue = |en_cours| Vue { dossier: 0, hauteur: 100.0, autour: Some(Autour { utilise: 500 << 30, libre: 0, en_cours }), total: 600 << 30 };
        let mut a = Arbre::inventer("C:\\", &[("a", 1)]);
        let nom = |a: &Arbre, en_cours, ecart: u64| inconnu(a, &vue(en_cours), ecart << 30).0;
        // Un gros écart que rien n'explique n'est pas mis sur le compte du rangement du disque.
        assert_eq!([nom(&a, true, 400), nom(&a, false, 2), nom(&a, false, 90)], ["Pas encore lu", "Hors des fichiers", "Pas trouvé"]);
        a.abimes = 3;
        assert!(nom(&a, false, 2) == "Pas trouvé" && inconnu(&a, &vue(false), 2).1.contains("ne se lit pas"));
        assert_eq!([part(1, 1), part(35, 1000), part(1, 1 << 30), part(0, 0)], ["100 %", "3,5 %", "< 0,1 %", "< 0,1 %"]);
    }
}
