//! Le menu de gauche, et les boutons du haut de la fenêtre.
use super::*;
use crate::app::Action;
use crate::dessins::MANETTE_PLEINE;
use crate::donnees::Mode;
use crate::etat::{Champ, MENU};
use crate::langue::{t, tf};
use smooth_shapes::rect;

pub const LARGE: f32 = 244.0;
pub const ETROIT: f32 = 76.0;

/// Un verre attaché au bord gauche de la fenêtre, sur toute sa hauteur : seul son côté droit se voit.
pub fn dessiner(e: &Etat, p: &mut Toile, haut: f32) {
    let fenetre = haut;
    let c = *p.t;
    let large = if e.etroit { ETROIT } else { LARGE };
    p.plaque(rect(-40.0, -40.0, large + 40.0, haut + 80.0), 0.0, Genre::Menu);
    p.d.taille = (large, haut);
    let (x, l) = (14.0, large - 28.0);
    let mut y = 12.0;
    // Fenêtre basse : l'enseigne puis le bas du menu laissent la place aux onglets.
    if fenetre >= 540.0 {
        let h = if fenetre < 660.0 { 46.0 } else { 56.0 };
        if e.etroit {
            let hs = 34.0;
            let ls = p.large_signature(hs);
            p.signature(rect((large - ls) / 2.0, y + (h - hs) / 2.0, ls, hs));
        } else {
            let k = h / 56.0;
            let (g, hs) = (43.0 * k, 53.0 * k);
            let (a, b, ls) = (p.large("Opti", g, PLUME), p.large("onor", g, PLUME), p.large_signature(hs));
            let tout = a + 10.0 * k + ls - 10.0 * k + b;
            let mut ix = (large - tout) / 2.0;
            p.texte("Opti", rect(ix, y - 23.0 * k, a + 4.0, h + 16.0), style(g, PLUME, c.texte));
            ix += a + 10.0 * k;
            p.signature(rect(ix, y + 2.0, ls, hs));
            ix += ls - 10.0 * k;
            p.texte("onor", rect(ix, y - 23.0 * k, b + 4.0, h + 16.0), style(g, PLUME, c.texte));
        }
        y += h + 10.0;
    }
    // Le profil affiché : celui du PC, ou un autre qu'on regarde.
    let m = e.mode();
    let (vu, autre, attend) = (e.mode_vu(), !e.vue_active(), !e.attente.is_empty());
    let nom = e.nom_vu();
    p.force = if e.libre() { 1.0 } else { 0.45 };
    let boite = rect(x, y, l, 38.0);
    let g = p.groupe(boite, |p| {
        p.touche(boite);
        if autre {
            p.cadre(boite, COIN, 1.5, c.accent);
        }
        let icone = if e.etroit { rect(x, y, l, 38.0) } else { rect(x + 12.0, y, 20.0, 38.0) };
        if vu == Mode::Jeu {
            p.chemin(MANETTE_PLEINE, 20.0 / 24.0, (icone.cx() - 10.0, icone.cy() - 10.2), c.jeu, 0.0);
        } else {
            p.icone('\u{E821}', icone, 16.0, c.bureau);
        }
        if !e.etroit {
            let mode = tf("%1 : %2", &[&t(if vu == Mode::Jeu { "Jeu" } else { "Bureau" }), &""]);
            let lm = p.large(&mode, 14.0, NORMAL);
            p.texte(&mode, rect(x + 42.0, y, lm + 1.0, 38.0), style(14.0, NORMAL, c.discret));
            p.texte(&nom, rect(x + 42.0 + lm, y, l - 42.0 - lm - if attend { 42.0 } else { 28.0 }, 38.0), style(14.0, GRAS, c.texte));
            if attend {
                p.boite(rect(x + l - 37.0, boite.cy() - 3.5, 7.0, 7.0), 3.5, c.accent);
            }
            p.chemin(FLECHE, 1.0, (x + l - 22.0, boite.cy() - 2.0), c.texte, 1.6);
        }
    });
    let z = p.zone(boite, COIN, Role::Choix, &tf("Profil affiché : %1, mode %2%3", &[&nom, &vu.nom(), &if autre { tf(" (ton PC utilise « %1 »)", &[&e.nom_actif()]) } else { t(" (actif)") }]), Action::ListeProfils(None));
    z.groupe = Some(g);
    z.aide = z.nom.clone();
    p.force = 1.0;
    y += 46.0;
    if !e.etroit {
        p.champ(rect(x, y, l, 36.0), &e.recherche, &t("Rechercher"), e.curseur_de(Champ::Recherche), Action::Saisir(Champ::Recherche));
        if let Some(z) = p.d.zones.last_mut() {
            z.nom = t("Rechercher partout dans Opti Monor");
            z.aide = t("Rechercher un réglage partout (Ctrl + F)");
        }
        y += 44.0;
    }
    // Le bas : changer de mode d'un clic, et la version.
    let mut bas = haut - 14.0;
    if fenetre >= 660.0 {
        // Tout en bas, visible depuis tous les onglets : une nouvelle version attend.
        let m_opti = crate::onglets::optimonor::etat_maj(e);
        if m_opti.nouveau {
            bas -= 26.0;
            let r = rect(x, bas - 4.0, l, 32.0);
            let g = p.groupe(r, |p| {
                p.icone('\u{E896}', if e.etroit { r } else { rect(r.x, r.y, 28.0, r.h) }, 14.0, c.accent);
                if !e.etroit {
                    p.texte(&t("Nouvelle mise à jour disponible"), rect(r.x + 28.0, r.y, r.w - 28.0, r.h), style(12.5, GRAS, c.accent));
                }
            });
            let z = p.zone(r, COIN, Role::Bouton, &t("Nouvelle mise à jour d'Opti Monor disponible"), Action::faire(crate::etat::Page::OptiMonor, "voir nouveautes", serde_json::Value::Null));
            z.groupe = Some(g);
            z.aide = tf("Opti Monor %1 : voir les nouveautés et mettre à jour", &[&m_opti.derniere]);
            bas -= 8.0;
        }
        // La version, et sa petite flèche pour chercher : comme dans la version normale.
        if !e.etroit {
            let commun = e.lu::<crate::onglets::maj::Commun>();
            let cherche = commun.is_some_and(|x| x.cherche(crate::maj::OPTI, true));
            let suite = if cherche { t(", recherche...") } else if !m_opti.derniere.is_empty() && !m_opti.nouveau { t(", à jour") } else { String::new() };
            let lv = tf("Rust %1", &[&m_opti.ici]) + &suite;
            bas -= 22.0;
            let place = p.large(&lv, 12.0, NORMAL);
            p.texte(&lv, rect(x + 4.0, bas, l - 34.0, 22.0), style(12.0, NORMAL, c.discret));
            if let Some(b) = commun.map(|x| x.fleche(crate::maj::OPTI, "Opti Monor", crate::maj::OPTI)) {
                let r = rect(x + 10.0 + place, bas - 1.0, 24.0, 24.0);
                p.force = if b.actif { 1.0 } else { 0.45 };
                let g = p.groupe(r, |p| p.icone(crate::onglets::maj::RAFRAICHIR, r, 12.0, c.discret));
                p.force = 1.0;
                let z = p.zone(r, 8.0, Role::Bouton, &b.nom, b.action);
                (z.groupe, z.actif, z.aide) = (Some(g), b.actif, b.aide);
            }
            bas -= 4.0;
        }
        let n = if e.etroit { 1.0 } else { 2.0 };
        let hb = if e.etroit { 74.0 } else { 40.0 };
        bas -= hb;
        p.boite(rect(x, bas, l, hb), COIN + 2.0, c.creux);
        for (i, mode) in [Mode::Bureau, Mode::Jeu].into_iter().enumerate() {
            let lb = (l - 6.0) / n;
            let r = if e.etroit { rect(x + 3.0, bas + 3.0 + i as f32 * 34.0, lb, 34.0) } else { rect(x + 3.0 + i as f32 * lb, bas + 3.0, lb, 34.0) };
            let actif = mode == m;
            let fort = if mode == Mode::Jeu { c.vif_jeu } else { c.vif_bureau };
            let encre = if actif { c.sur_accent } else { c.texte };
            p.force = if e.libre() || actif { 1.0 } else { 0.45 };
            let g = p.groupe(r, |p| {
                if actif {
                    p.boite(r, COIN - 1.0, fort);
                    p.brillant(r, COIN - 1.0);
                }
                let ic = if e.etroit { r } else { rect(r.x, r.y, 36.0, r.h) };
                if mode == Mode::Jeu {
                    p.chemin(MANETTE_PLEINE, 18.0 / 24.0, (ic.cx() - 9.0, ic.cy() - 9.2), encre, 0.0);
                } else {
                    p.icone('\u{E821}', ic, 15.0, encre);
                }
                if !e.etroit {
                    p.texte(&t(if mode == Mode::Jeu { "Jeu" } else { "Bureau" }), rect(r.x + 38.0, r.y, r.w - 40.0, r.h), style(14.0, if actif { GRAS } else { NORMAL }, encre));
                }
            });
            let z = p.zone(r, COIN - 1.0, Role::Bouton, &t(if mode == Mode::Jeu { "Mode Jeu" } else { "Mode Bureautique" }), Action::Passer(mode));
            z.groupe = Some(g);
            z.etat = actif;
            z.actif = e.libre();
            z.aide = z.nom.clone();
            p.force = 1.0;
        }
        bas -= 12.0;
    }
    // Les onglets prennent la place qui reste.
    let place = bas - y;
    let traits = MENU.iter().filter(|m| m.is_none()).count() as f32;
    let nombre = MENU.iter().flatten().count() as f32 + if e.etroit { 1.0 } else { 0.0 };
    let marge = if place < 370.0 { 0.0 } else if place < 560.0 { 2.0 } else { 8.0 };
    let h = (((place - traits * (2.0 * marge + 1.0)) / nombre).floor() - 2.0).clamp(15.0, 38.0);
    let taille = if h < 20.0 { 12.0 } else { 14.0 };
    let rech = Some((crate::etat::Page::Recherche, '\u{E721}', "Recherche", ""));
    for m in e.etroit.then_some(rech).into_iter().chain(MENU) {
        let Some((page, icone, ..)) = m else {
            y += marge;
            p.boite(rect(x + 12.0, y, l - 24.0, 1.0), 0.0, c.trait_);
            y += 1.0 + marge;
            continue;
        };
        y += 1.0;
        let r = rect(x, y, l, h);
        let choisi = page == e.page;
        let encre = if choisi { c.sur_pastille } else { c.texte };
        if choisi {
            p.d.pastille = Some((r, (h / 2.0).min(COIN)));
        }
        p.icone(icone, if e.etroit { r } else { rect(x, y, 42.0, h) }, 17.0_f32.min(h), encre);
        let nom = e.nom_onglet(page);
        if !e.etroit {
            p.texte(&nom, rect(x + 46.0, y, l - 50.0, h), style(taille, if choisi { GRAS } else { NORMAL }, encre));
        }
        let z = p.zone(r, (h / 2.0).min(COIN), Role::Onglet, &nom, Action::Aller(page));
        z.etat = choisi;
        z.survol = !choisi;
        if e.etroit {
            z.aide = nom;
        }
        y += h + 1.0;
    }
}

/// Les boutons du haut. `l` : de la droite du menu au bord de la fenêtre.
pub fn bandeau(e: &Etat, p: &mut Toile, l: f32, grande: bool) {
    let c = *p.t;
    p.d.taille = (l, 34.0);
    for (i, (g, nom, action, vers)) in [('\u{E72B}', "Retour", Action::Retour, e.visite.checked_sub(1)), ('\u{E72A}', "Avancer", Action::Avancer, (e.visite + 1 < e.visites.len()).then_some(e.visite + 1))].into_iter().enumerate() {
        let r = rect(MARGE - 9.0 + i as f32 * 32.0, 3.0, 30.0, 30.0);
        p.force = if vers.is_some() { 1.0 } else { 0.35 };
        p.icone(g, r, 14.0, c.texte);
        let touche = if i == 0 { "←" } else { "→" };
        let z = p.zone(r, 9.0, Role::Bouton, &t(nom), action);
        if let Some(v) = vers {
            z.aide = format!("{} : {} (Alt + {touche})", t(nom), e.visites[v].nom());
        }
    }
    p.force = 1.0;
    let boutons = [('\u{E790}', "Apparence", Action::Apparence), ('\u{E921}', "Réduire", Action::Reduire), (if grande { '\u{E923}' } else { '\u{E922}' }, if grande { "Restaurer" } else { "Agrandir" }, Action::Agrandir), ('\u{E8BB}', "Fermer", Action::Fermer)];
    for (i, (g, nom, action)) in boutons.into_iter().enumerate() {
        let r = rect(l - 46.0 * (4 - i) as f32, 0.0, 46.0, 32.0);
        p.icone(g, r, if i == 0 { 16.0 } else { 10.0 }, c.texte);
        let z = p.zone(r, 0.0, Role::Bouton, &t(nom), action);
        if i == 0 {
            z.aide = t("Apparence : thème, fond, verre");
        }
    }
}
