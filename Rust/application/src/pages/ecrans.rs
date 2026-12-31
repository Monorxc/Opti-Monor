//! Les écrans, rangés comme sur le bureau : fréquence, résolution et HDR de chacun.
use super::*;
use crate::affichage::{format_mode, format_taille, Ecran};
use crate::app::Action;
use crate::choix::{Partie, Valeur};
use crate::eteints::Eteint;
use crate::fond::vignette;
use crate::langue::{t, tf};
use smooth_shapes::color::{rgb, Color};
use smooth_shapes::{rect, Rect};

/// Les écrans de gauche à droite, comme sur le bureau.
pub fn placement(v: &[Ecran]) -> Vec<usize> {
    let mut n: Vec<usize> = (0..v.len()).collect();
    n.sort_by_key(|i| (v[*i].x * 2 + v[*i].largeur, v[*i].y));
    n
}

/// Une carte de la page.
enum Carte<'a> {
    Allume(&'a Ecran),
    Eteint(&'a Eteint),
}
/// Les écrans, et les éteints à la place qu'ils avaient. Sans place connue, à la fin.
fn cartes<'a>(e: &'a Etat, ordre: &[usize]) -> Vec<Carte<'a>> {
    let mut v: Vec<(i32, Carte)> = ordre.iter().map(|n| &e.ecrans[*n]).map(|s| (s.x * 2 + s.largeur, Carte::Allume(s))).collect();
    // Dans un profil, il n'y a rien à en dire : il retient des réglages, pas ce qui est allumé.
    if e.vue_active() {
        v.extend(e.eteints.iter().map(|s| (s.place.unwrap_or(i32::MAX), Carte::Eteint(s))));
    }
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

pub fn dessiner(e: &Etat, p: &mut Toile, large: f32) {
    let (x, l) = colonne(large);
    let c = *p.t;
    let ordre = placement(&e.ecrans);
    let mut reste = l;
    if e.vue_active() {
        let hz: Vec<String> = ordre.iter().map(|n| e.habituelle(&e.ecrans[*n].id).unwrap_or(0).to_string()).collect();
        let nom = if hz.is_empty() { t("Remettre l'habituel") } else { tf("Remettre l'habituel (%1 Hz)", &[&hz.join(" / ")]) };
        let lb = p.large(&nom, 14.0, NORMAL).ceil() + 32.0;
        p.force = if e.libre() && !e.a_remettre().is_empty() { 1.0 } else { 0.45 };
        p.bouton(rect(x + l - lb, TETE, lb, 36.0), &nom, None, Bouton::Simple, 14.0, Action::RemettreHabituelles);
        p.force = 1.0;
        reste -= lb + 16.0;
    }
    let mut y = grand_titre(p, &t("Écrans"), x, reste.max(80.0));
    y = explication(p, &t("Tes écrans sont rangés comme sur ton bureau. Une nouvelle fréquence ou résolution s'essaie 15 secondes : si l'écran devient noir, ne touche à rien, l'ancienne revient toute seule. Changer de résolution peut déplacer les icônes du bureau."), x, y, l) + 22.0;
    if ordre.is_empty() {
        y += p.para(&t("Aucun écran réglable détecté."), x, y, l, 14.0, NORMAL, c.discret, Align::Left);
        p.d.taille = (large, y + MARGE);
        return;
    }
    // Une carte par écran, côte à côte tant qu'il y a la place.
    let cartes = cartes(e, &ordre);
    let colonnes = cartes.len().min(((l + PAS) / (300.0 + PAS)) as usize).max(1);
    let case = (l + PAS) / colonnes as f32 - PAS;
    let dedans = (case - 2.0 * DEDANS).min(440.0);
    for (n, rang) in cartes.chunks(colonnes).enumerate() {
        if n > 0 {
            y += PAS;
        }
        let place = p.d.panneaux.len();
        // Les boutons d'une même rangée ont la même hauteur, et les écrans le même pied : tout reste aligné.
        let lignes = rang.iter().filter_map(|k| if let Carte::Allume(s) = k { Some(*s) } else { None }).map(|s| p.rangs(dedans, MINI, &textes_hz(proposees(e, s)).iter().map(|s| &**s).collect::<Vec<_>>(), false).1).max().unwrap_or(1);
        let bas = rang.iter().enumerate().map(|(i, k)| {
            let (x, y) = (x + i as f32 * (case + PAS) + (case - dedans) / 2.0, y + DEDANS + 4.0);
            match k {
                Carte::Allume(s) => ecran(e, p, s, x, y, dedans, lignes),
                Carte::Eteint(s) => eteint(e, p, s, x, y, dedans),
            }
        }).fold(0.0, f32::max) + DEDANS;
        for i in 0..rang.len() {
            p.d.panneaux.insert(place + i, Panneau { r: rect(x + i as f32 * (case + PAS), y, case, bas - y), rayon: ARRONDI, genre: Genre::Carte });
        }
        y = bas;
    }
    p.d.taille = (large, y + MARGE);
}

/// Les fréquences acceptées dans la résolution choisie.
fn proposees<'a>(e: &'a Etat, s: &'a Ecran) -> &'a [u32] {
    let taille = match e.valeur(Partie::Resolution, &s.id) {
        Some(Valeur::Taille(x)) => x,
        _ => return &s.frequences,
    };
    s.frequences_a(&taille).filter(|f| !f.is_empty()).unwrap_or(&s.frequences)
}
const MINI: f32 = 62.0;
fn textes_hz(v: &[u32]) -> Vec<String> {
    v.iter().map(|f| format!("{f} Hz")).collect()
}

/// Rend le bas.
fn ecran(e: &Etat, p: &mut Toile, s: &Ecran, x: f32, y: f32, l: f32, lignes: usize) -> f32 {
    let c = *p.t;
    let actif = e.vue_active();
    let id = &s.id;
    let force = if e.libre() { 1.0 } else { 0.45 };
    let hz = e.valeur(Partie::Frequence, id).map(|v| v.nombre() as u32);
    let ici = s.ici();
    let taille = match e.valeur(Partie::Resolution, id) {
        Some(Valeur::Taille(x)) => x,
        _ => String::new(),
    };
    let hdr = e.valeur(Partie::Hdr, id);
    let choisir = |partie: Partie, v: Valeur| Action::Choisir(partie, id.clone(), Some(v));

    // Le moniteur, à la forme de la dalle : il montre le fond de l'application.
    let maxi = (l - 8.0).min(330.0);
    let (a, b) = s.forme();
    let k = (maxi / a).min(maxi * 9.0 / 16.0 / b);
    let (dl, dh) = ((a * k).round(), (b * k).round());
    let essai = e.essai.as_ref().is_some_and(|x| x.id == *id);
    let cadre = rect((x + (l - dl) / 2.0).round(), (y + maxi * 9.0 / 16.0 - dh).round(), dl, dh);
    let mut y = cadre.bottom();
    if essai {
        for (g, a) in [(9.0, 0.08), (5.0, 0.14)] {
            p.boite(cadre.inset(-g, -g), 13.0 + g, c.vif.alpha(a));
        }
    }
    let pied = if c.sombre { Color::WHITE } else { Color::BLACK };
    p.degrade(rect(cadre.cx() - 20.0, y, 40.0, 16.0), 0.0, pied.alpha(0.10), pied.alpha(0.20), false);
    p.boite(rect(cadre.cx() - 56.0, y + 16.0, 112.0, 4.0), 2.0, pied.alpha(0.24));
    p.boite(cadre, 13.0, if essai { c.vif } else { rgb(0x05060a) });
    let ecran = cadre.inset(4.0, 4.0);
    p.image(vignette(e.prefs.ambiance, true, e.situation.en_jeu, (ecran.w * 2.0) as u32, (ecran.h * 2.0) as u32), ecran, 9.5);
    p.boite(ecran, 9.5, Color::BLACK.alpha(0.20));
    let nombre = hz.map_or("–".into(), |h| h.to_string());
    let gros = (dh * 0.34).clamp(24.0, 56.0);
    let (ln, lh) = (p.large(&nombre, gros, TITRE).ceil(), p.large("Hz", 18.0, NORMAL).ceil());
    let nx = ecran.cx() - (ln + 8.0 + lh) / 2.0;
    p.texte(&nombre, rect(nx, ecran.y, ln + 2.0, ecran.h - 4.0), style(gros, TITRE, Color::WHITE));
    p.texte("Hz", rect(nx + ln + 8.0, ecran.cy() - 14.0 + gros * 0.22, lh + 2.0, 28.0), style(18.0, NORMAL, Color::WHITE));
    y += 40.0;

    p.centre(&s.titre, rect(x, y, l, 26.0), 20.0, TITRE, c.texte);
    y += 27.0;
    let dessous = if s.principal { format!("{} · {}", s.nom, t("Écran principal")) } else { s.nom.clone() };
    p.centre(&dessous, rect(x, y, l, 20.0), 13.0, NORMAL, c.discret);
    y += 38.0;

    p.force = force;
    let v = proposees(e, s);
    p.segments(x, y, l, MINI, textes_hz(v).into_iter().zip(v).map(|(texte, f)| Segment::nouveau(texte, format!("{}, {f} Hz", s.titre), hz == Some(*f), choisir(Partie::Frequence, Valeur::Nombre(*f as i64)))).collect());
    p.force = 1.0;
    y += lignes as f32 * 34.0 + 4.0 + 8.0;

    // La fréquence habituelle, ou ce qui est encore en place.
    let habituelle = e.habituelle(id).unwrap_or(0);
    let change = taille != ici || hz != Some(s.frequence);
    let dit = if !actif {
        if hz.is_some() { String::new() } else { t("Pas dans ce profil") }
    } else if taille != ici {
        tf("Encore en %1 pour l'instant", &[&format_mode(&ici, s.frequence)])
    } else if change {
        tf("Encore à %1 Hz pour l'instant", &[&s.frequence])
    } else if s.frequence == habituelle {
        t("Fréquence habituelle")
    } else {
        tf("Habituelle : %1 Hz", &[&habituelle])
    };
    let lien = if actif { !change && s.frequence != habituelle && e.essai.is_none() } else { hz.is_some() || !taille.is_empty() || hdr.is_some() };
    let ld = p.large(&dit, 13.0, NORMAL).ceil();
    let nom = t(if actif { "En faire l'habituelle" } else { "Retirer de ce profil" });
    let ll = if lien { p.large(&nom, 13.0, NORMAL).ceil() } else { 0.0 };
    let entre = if lien && !dit.is_empty() { 12.0 } else { 0.0 };
    // Trop long pour une ligne : le lien passe dessous.
    let deux = entre > 0.0 && ld + entre + ll > l;
    let dx = x + ((l - if deux { ld } else { ld + entre + ll }) / 2.0).max(0.0);
    p.texte(&dit, rect(dx, y, ld + 1.0, 22.0), style(13.0, NORMAL, c.discret));
    if lien {
        p.force = force;
        if deux {
            y += 22.0;
        }
        let action = if actif { Action::Habituelle(id.clone()) } else { Action::RetirerEcran(id.clone()) };
        p.lien(&nom, if deux { x + (l - ll) / 2.0 } else { dx + ld + entre }, y, 22.0, action);
        p.force = 1.0;
    }
    y += 38.0;

    // La résolution.
    let texte = if taille.is_empty() { t("Résolution : pas réglée") } else { s.options(&taille).into_iter().find(|o| o.0 == taille).map_or_else(|| format_taille(&taille), |o| o.1) };
    let rang = e.ecrans.iter().position(|x| x.id == *id).unwrap_or(0);
    p.force = force;
    p.combo(rect(x, y, l, 38.0), &texte, &tf("Résolution, %1, %2", &[&s.titre, &texte]), Action::ListeResolutions(rang));
    p.force = 1.0;
    y += 52.0;

    // Le HDR.
    let texte = t(if !s.hdr_possible { "Pas de HDR sur cet écran" } else if hdr.is_none() { "HDR : pas dans ce profil" } else { "HDR" });
    p.texte(&texte, rect(x + 2.0, y, l - 60.0, 26.0), style(14.0, NORMAL, if s.hdr_possible { c.texte } else { c.discret }));
    if s.hdr_possible {
        let oui = hdr == Some(Valeur::Oui(true));
        p.force = force;
        p.bascule(rect(x + l - 46.0, y, 46.0, 26.0), oui, &format!("HDR, {}", s.titre), c.vif, choisir(Partie::Hdr, Valeur::Oui(!oui)));
        p.force = 1.0;
    }
    y += 26.0;

    // L'éteindre, lui seul. Le principal reste : c'est de là qu'on rallume les autres.
    if actif && !s.principal {
        y += 18.0;
        p.force = force;
        bouton(p, rect(x, y, l, 38.0), "Éteindre cet écran", tf("Éteindre %1", &[&s.titre]), Bouton::Simple, Action::Allumer(id.clone(), false));
        if let Some(z) = p.d.zones.last_mut() {
            z.aide = t("Il se met en veille et sort du bureau : la souris et les fenêtres n'y vont plus. Tu le rallumes ici.");
        }
        p.force = 1.0;
        y += 38.0;
    }
    y
}
/// Un bouton allumé ou éteint, qui dit de quel écran il s'agit à un lecteur d'écran.
fn bouton(p: &mut Toile, r: Rect, texte: &str, nom: String, genre: Bouton, action: Action) {
    p.bouton(r, &t(texte), Some('\u{E7E8}'), genre, 14.0, action);
    if let Some(z) = p.d.zones.last_mut() {
        z.nom = nom;
    }
}

/// Un écran éteint : sa dalle noire, son nom, et de quoi le rallumer. Rend le bas.
fn eteint(e: &Etat, p: &mut Toile, s: &Eteint, x: f32, y: f32, l: f32) -> f32 {
    let c = *p.t;
    let dl = (l - 8.0).min(330.0);
    let cadre = rect((x + (l - dl) / 2.0).round(), y.round(), dl.round(), (dl * 9.0 / 16.0).round());
    let mut y = cadre.bottom();
    let pied = if c.sombre { Color::WHITE } else { Color::BLACK };
    p.degrade(rect(cadre.cx() - 20.0, y, 40.0, 16.0), 0.0, pied.alpha(0.10), pied.alpha(0.20), false);
    p.boite(rect(cadre.cx() - 56.0, y + 16.0, 112.0, 4.0), 2.0, pied.alpha(0.24));
    p.boite(cadre, 13.0, rgb(0x05060a));
    p.cadre(cadre, 13.0, 1.0, Color::WHITE.alpha(0.14));
    p.centre(&t("Éteint"), cadre, 20.0, NORMAL, Color::WHITE.alpha(0.72));
    y += 40.0;
    p.centre(&s.nom, rect(x, y, l, 26.0), 20.0, TITRE, c.texte);
    y += 31.0;
    y += p.para(&t("La souris et les fenêtres n'y vont pas."), x, y, l, 13.0, NORMAL, c.discret, Align::Center) + 18.0;
    p.force = if e.libre() { 1.0 } else { 0.45 };
    bouton(p, rect(x, y, l, 38.0), "Rallumer", tf("Rallumer %1", &[&s.nom]), Bouton::Plein(c.vif), Action::Allumer(s.id.clone(), true));
    p.force = 1.0;
    y + 38.0
}

#[cfg(test)]
mod tests {
    use super::*;
    fn e(x: i32, principal: bool) -> Ecran {
        Ecran { x, principal, largeur: 1920, hauteur: 1080, ..Default::default() }
    }
    #[test]
    fn de_gauche_a_droite() {
        assert_eq!(placement(&[]), Vec::<usize>::new());
        assert_eq!(placement(&[e(0, true), e(-1920, false)]), vec![1, 0]);
        assert_eq!(placement(&[e(0, true), e(1920, false)]), vec![0, 1]);
        assert_eq!(placement(&[e(0, true), e(-1920, false), e(3840, false), e(1920, false)]), vec![1, 0, 3, 2]);
    }
}
