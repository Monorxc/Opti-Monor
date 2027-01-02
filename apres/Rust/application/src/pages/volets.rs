//! Les petits panneaux : l'apparence, le choix d'un profil, l'aide sous la souris et le message du bas.
use super::*;
use crate::app::Action;
use crate::onglets::Bloc;
use crate::fond::vignette;
use crate::themes::FICHES;
use crate::donnees::{mot, Mode};
use crate::etat::{Champ, ChoixTheme};
use crate::langue::{lire, t, tp};
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};

/// Une barre à faire glisser. `part` : de 0 à 1.
pub fn curseur(p: &mut Toile, r: Rect, part: f32, nom: &str, action: Action) {
    let c = *p.t;
    let y = r.cy();
    let part = part.clamp(0.0, 1.0);
    let (x, l) = (r.x + 9.0, r.w - 18.0);
    p.boite(rect(x, y - 3.0, l, 6.0), 3.0, c.survol_fort);
    p.boite(rect(x, y - 3.0, l * part, 6.0), 3.0, c.vif);
    let b = rect(x + l * part - 10.0, y - 10.0, 20.0, 20.0);
    p.boite(b.inset(-1.5, -1.0).offset(0.0, 1.0), 11.5, Color::BLACK.alpha(0.20));
    p.boite(b, 10.0, Color::WHITE);
    p.zone(r, 9.0, Role::Curseur, nom, action).survol = false;
}

/// Les fonds, rangés par couleur : tant par rang.
pub const PAR_RANG: usize = 7;
pub fn apparence(e: &Etat, p: &mut Toile) {
    let c = *p.t;
    let (large, x) = (436.0, 22.0);
    let l = large - 2.0 * x;
    let gras = |p: &mut Toile, s: &str, y: f32| p.texte(&t(s), rect(x, y, l, 20.0), style(14.0, GRAS, c.texte));
    p.texte(&t("Apparence"), rect(x, 18.0, l, 26.0), style(20.0, TITRE, c.texte));
    gras(p, "Thème", 58.0);
    let avant = t("Thème");
    let themes = [("Sombre", ChoixTheme::Sombre), ("Clair", ChoixTheme::Clair), ("Windows", ChoixTheme::Windows)].map(|(n, v)| {
        let n = tp(&format!("{n}="), n);
        Segment::nouveau(n.clone(), format!("{avant} {n}"), e.prefs.theme == v, Action::Theme(v))
    });
    p.segments(x, 84.0, l, 0.0, themes.into());
    // Le fond, chacun en petit, avec le nom de celui qui est choisi et les deux couleurs qu'il donne aux modes.
    gras(p, "Fond", 142.0);
    let nom = t(e.prefs.ambiance.fiche().nom);
    let ln = p.large(&t("Fond"), 14.0, GRAS).ceil() + 9.0;
    p.texte(&nom, rect(x + ln, 142.0, l - ln, 20.0), style(14.0, NORMAL, c.discret));
    let mut droite = x + l;
    for (m, k) in [(Mode::Jeu, c.vif_jeu), (Mode::Bureau, c.vif_bureau)] {
        let s = m.nom();
        let ls = p.large(&s, 12.5, NORMAL).ceil() + 1.0;
        p.texte(&s, rect(droite - ls, 142.0, ls, 20.0), style(12.5, NORMAL, c.discret));
        p.boite(rect(droite - ls - 15.0, 147.0, 10.0, 10.0), 5.0, k);
        droite -= ls + 29.0;
    }
    let pas = (l + 8.0) / PAR_RANG as f32;
    for (i, f) in FICHES.iter().enumerate() {
        let r = rect(x + (i % PAR_RANG) as f32 * pas, 170.0 + (i / PAR_RANG) as f32 * 47.0, pas - 8.0, 39.0);
        let choisi = e.prefs.ambiance == f.ambiance;
        let g = p.groupe(r.inset(-5.0, -5.0), |p| {
            p.image(vignette(f.ambiance, c.sombre, e.situation.en_jeu, (r.w * 2.0) as u32, (r.h * 2.0) as u32), r, 10.0);
            p.cadre(r, 10.0, 1.0, if c.sombre { Color::WHITE.alpha(0.14) } else { Color::BLACK.alpha(0.12) });
            if choisi {
                p.cadre(r.inset(-3.0, -3.0), 13.0, 2.0, c.vif);
            }
        });
        let nom = t(f.nom);
        let z = p.zone(r, 10.0, Role::Bouton, &format!("{} : {nom}", t("Fond")), Action::Fond(f.ambiance));
        (z.groupe, z.etat, z.aide) = (Some(g), choisi, nom);
    }
    // Le verre, de clair à teinté.
    gras(p, "Verre", 366.0);
    let (clair, teinte) = (tp("Verre", "Clair "), t("Teinté"));
    let clair = clair.trim().to_string();
    let (a, b) = (p.large(&clair, 13.0, NORMAL).ceil() + 1.0, p.large(&teinte, 13.0, NORMAL).ceil() + 1.0);
    p.texte(&clair, rect(x, 390.0, a, 26.0), style(13.0, NORMAL, c.discret));
    p.texte(&teinte, rect(x + l - b, 390.0, b, 26.0), style(13.0, NORMAL, c.discret));
    curseur(p, rect(x + a + 6.0, 390.0, l - a - b - 12.0, 26.0), e.prefs.verre as f32 / 100.0, &t("Verre"), Action::Verre);
    let mut y = 422.0;
    y += p.para(&t("Le verre fonce tout seul quand il le faut pour rester lisible."), x, y, l, 12.5, NORMAL, c.discret, Align::Left) + 10.0;
    let nom = t("Animation d'ouverture");
    let h = p.ligne(x, y, l, &nom, "", 62.0, false);
    p.bascule(rect(x + l - 46.0, y + (h - 26.0) / 2.0, 46.0, 26.0), e.prefs.ouverture, &nom, c.vif, Action::Ouverture(!e.prefs.ouverture));
    y += h;
    let nom = t("Remettre l'apparence de départ");
    let ln = p.large(&nom, 13.0, NORMAL).ceil() + 1.0;
    p.texte(&nom, rect(x, y + 2.0, ln, 24.0), style(13.0, NORMAL, c.accent));
    p.zone(rect(x - 6.0, y + 2.0, ln + 12.0, 24.0), 7.0, Role::Lien, &nom, Action::ApparenceDepart);
    p.d.taille = (large, y + 42.0);
    p.plaque(rect(0.0, 0.0, large, y + 42.0), ARRONDI, Genre::Volet);
}

/// Les profils d'un mode, ou des deux.
/// `place` : la hauteur de la fenêtre. Beaucoup de profils : les lignes se serrent.
pub fn profils(e: &Etat, p: &mut Toile, quel: Option<Mode>, large: f32, place: f32) {
    let c = *p.t;
    let nombre: usize = [Mode::Bureau, Mode::Jeu].into_iter().filter(|m| quel.is_none_or(|q| q == *m)).map(|m| e.profils.du_mode(m).len()).sum();
    let h = ((place - 90.0) / nombre.max(1) as f32).floor().clamp(18.0, 34.0);
    let mut y = 6.0;
    for m in [Mode::Bureau, Mode::Jeu].into_iter().filter(|m| quel.is_none_or(|q| q == *m)) {
        if quel.is_none() {
            p.texte(&crate::langue::tf("Mode %1", &[&m.nom()]), rect(18.0, y + 4.0, large - 32.0, 20.0), style(12.5, GRAS, c.discret));
            y += 28.0;
        }
        let choisi = mot(&e.profils.choisi(m)["Id"]);
        let vu = mot(&e.profil_vu()["Id"]);
        for (id, nom) in e.profils.du_mode(m) {
            let r = rect(6.0, y, large - 12.0, h);
            let nom = lire(&nom);
            // Le menu du haut montre un profil, sans rien changer au PC ; les listes de l'accueil choisissent celui d'un mode.
            let voir = quel.is_none();
            let coche = id == if voir { &*vu } else { &*choisi };
            let note = if voir && id == choisi { t(if m == e.mode() { "actif" } else { "choisi" }) } else { String::new() };
            let ln = if note.is_empty() { 0.0 } else { p.large(&note, 12.0, NORMAL).ceil() + 13.0 };
            p.texte(&nom, rect(r.x + 12.0, y, r.w - 44.0 - ln, h), style(14.0, NORMAL, c.texte));
            p.texte(&note, rect(r.right() - 32.0 - ln, y, ln, h), style(12.0, NORMAL, c.discret));
            if coche {
                p.icone('\u{E73E}', rect(r.right() - 30.0, y, 18.0, h), 14.0, if m == Mode::Jeu { c.jeu } else { c.bureau });
            }
            let dit = if voir { format!("{nom}, {}{}{note}", m.nom(), if note.is_empty() { "" } else { ", " }) } else { nom };
            p.zone(r, 10.0, Role::Choix, &dit, if voir { Action::VoirProfil(id.clone()) } else { Action::ChoisirProfil(m, id.clone()) }).etat = coche;
            y += h;
        }
        y += 4.0;
    }
    p.d.taille = (large, y + 2.0);
    p.plaque(rect(0.0, 0.0, large, y + 2.0), 16.0, Genre::Volet);
}

/// Un texte court dans une bulle.
pub fn bulle(p: &mut Toile, s: &str, taille: f32, maxi: f32) {
    let c = *p.t;
    let l = s.lines().map(|x| p.large(x, taille, NORMAL)).fold(0.0, f32::max).ceil().min(maxi) + 1.0;
    let h = p.haut(s, taille, NORMAL, l).ceil();
    let (mx, my) = if taille > 13.0 { (18.0, 11.0) } else { (11.0, 7.0) };
    p.para(s, mx, my, l, taille, NORMAL, c.texte, Align::Left);
    p.d.taille = (l + 2.0 * mx, h + 2.0 * my);
    p.plaque(rect(0.0, 0.0, l + 2.0 * mx, h + 2.0 * my), if taille > 13.0 { 20.0 } else { 9.0 }, Genre::Volet);
}

/// Des boutons rangés à droite, le dernier au bord ; rend leur gauche.
fn a_droite(p: &mut Toile, v: &[(String, bool, Action)], droite: f32, y: f32, h: f32, attend: bool) -> f32 {
    let mut x = droite;
    let a = p.t.vif;
    let tailles: Vec<f32> = v.iter().map(|(s, plein, _)| p.large(s, 14.0, if *plein { GRAS } else { NORMAL }).ceil() + if *plein { 36.0 } else { 30.0 }).collect();
    let mut places = vec![];
    for l in tailles.iter().rev() {
        x -= l;
        places.push(x);
        x -= 8.0;
    }
    for (((s, plein, action), l), x) in v.iter().zip(&tailles).zip(places.into_iter().rev()) {
        let force = p.force;
        if *plein && attend {
            p.force = 0.45;
        }
        p.bouton(rect(x, y, *l, h), s, None, if *plein { Bouton::Plein(a) } else { Bouton::Simple }, 14.0, action.clone());
        p.force = force;
    }
    x + 8.0
}

/// Le bandeau du bas. Rend sa hauteur.
pub fn pied(p: &mut Toile, d: &crate::choix::Pied, large: f32) -> f32 {
    let c = *p.t;
    let force = if d.libre { 1.0 } else { 0.45 };
    let lb: f32 = d.boutons.iter().map(|(s, plein, _)| p.large(s, 14.0, if *plein { GRAS } else { NORMAL }).ceil() + if *plein { 44.0 } else { 38.0 }).sum();
    // Fenêtre étroite : le texte au-dessus, les boutons dessous.
    let deux = large - 44.0 - lb < 170.0 && lb > 0.0;
    let lt = if deux { large - 44.0 } else { large - 44.0 - lb };
    let ht = p.haut(&d.texte, 14.0, NORMAL, lt).ceil();
    let hd = if d.detail.is_empty() { 0.0 } else { 3.0 + p.haut(&d.detail, 13.0, NORMAL, lt).ceil() };
    let bloc = ht + hd;
    let hb = if d.detail.is_empty() { 36.0 } else { 42.0 };
    let h = if deux { bloc + hb + 32.0 } else { (bloc + 24.0).max(hb + 18.0) };
    let ty = if deux { 12.0 } else { (h - bloc) / 2.0 };
    p.para(&d.texte, 22.0, ty, lt, 14.0, NORMAL, c.texte, Align::Left);
    p.para(&d.detail, 22.0, ty + ht + 3.0, lt, 13.0, NORMAL, c.discret, Align::Left);
    p.force = force;
    a_droite(p, &d.boutons, large - 12.0, if deux { h - hb - 10.0 } else { (h - hb) / 2.0 }, hb, false);
    p.force = 1.0;
    p.d.taille = (large, h);
    p.plaque(rect(0.0, 0.0, large, h), ARRONDI, Genre::Carte);
    h
}

/// Les résolutions d'un écran.
pub fn resolutions(e: &Etat, p: &mut Toile, n: usize, place: f32) {
    use crate::choix::{Partie, Valeur};
    let c = *p.t;
    let large = 236.0;
    let Some(s) = e.ecrans.get(n) else {
        p.d.taille = (large, 1.0);
        return;
    };
    let actif = e.vue_active();
    let choisie = match e.valeur(Partie::Resolution, &s.id) {
        Some(Valeur::Taille(x)) => x,
        _ => String::new(),
    };
    let choisir = |v: Option<Valeur>| Action::Choisir(Partie::Resolution, s.id.clone(), v);
    let mut v: Vec<(String, bool, Action)> = s.options(&choisie).into_iter().map(|(cle, texte)| (texte, cle == choisie, choisir(Some(Valeur::Taille(cle))))).collect();
    if actif {
        v.push((t("Sur mesure…"), false, Action::SurMesure));
    } else {
        v.insert(0, (t("Résolution : pas réglée"), choisie.is_empty(), choisir(None)));
    }
    let h = ((place - 40.0) / v.len() as f32).floor().clamp(15.0, 32.0);
    let taille = if h < 20.0 { 12.0 } else { 14.0 };
    let mut y = 6.0;
    for (texte, oui, action) in v {
        let r = rect(6.0, y, large - 12.0, h);
        p.texte(&texte, rect(r.x + 12.0, y, r.w - 44.0, h), style(taille, NORMAL, c.texte));
        if oui {
            p.icone('\u{E73E}', rect(r.right() - 30.0, y, 18.0, h), 14.0_f32.min(h), c.accent);
        }
        p.zone(r, 9.0_f32.min(h / 2.0), Role::Choix, &texte, action).etat = oui;
        y += h;
    }
    p.d.taille = (large, y + 6.0);
    p.plaque(rect(0.0, 0.0, large, y + 6.0), 16.0, Genre::Volet);
}

/// La petite fenêtre du milieu : une question, ce qui vient de changer, ou n'importe quel choix. Le milieu défile si elle ne tient pas en hauteur.
pub fn fiche(e: &Etat, p: &mut Toile, large: f32, haut: f32) {
    let c = *p.t;
    let f = &e.fiche;
    let large = 660.0_f32.min(large - 32.0);
    let (x, l) = (28.0, large - 56.0);
    let mut y = 24.0;
    y += p.para(&f.titre, x, y, l, 22.0, TITRE, c.texte, Align::Left);
    if !f.texte.is_empty() {
        y += 6.0 + p.para(&f.texte, x, y + 6.0, l, 14.0, NORMAL, c.discret, Align::Left);
    }
    y += 14.0;
    if f.feuilles.len() > 1 {
        let v = f.feuilles.iter().enumerate().map(|(n, x)| {
            let (nombre, _) = x.compte();
            let nom = if nombre > 0 { format!("{} {nombre}", x.nom) } else { x.nom.clone() };
            Segment { icone: x.icone, ..Segment::nouveau(nom.clone(), nom, n == f.ouverte, Action::Feuille(n)) }
        });
        y = p.segments(x, y, l, 0.0, v.collect()) + 10.0;
    }
    // Le milieu, dans sa propre toile.
    let mut q = p.autre();
    let mut b = 0.0;
    if !f.lignes.is_empty() {
        let v: Vec<crate::onglets::Ligne> = f.lignes.iter().map(|l| l.into()).collect();
        b = crate::onglets::poser(e, &mut q, &[Bloc::Lignes(v)], x, b, l, false);
    }
    if !f.blocs.is_empty() {
        b = crate::onglets::poser(e, &mut q, &f.blocs, x, b + if b > 0.0 { 10.0 } else { 0.0 }, l, false);
    }
    if let Some(u) = f.feuilles.get(f.ouverte) {
        if u.blocs.is_empty() {
            b += 10.0 + q.para(&u.vide, x, b + 10.0, l, 14.0, NORMAL, c.discret, Align::Left);
        } else {
            b = crate::onglets::poser(e, &mut q, &u.blocs, x, b, l, false);
        }
    }
    if f.sauver {
        b = sauver(e, &mut q, x, b + 8.0, l);
    }
    let fin = if f.boutons.is_empty() { 24.0 } else { 16.0 + 36.0 + 24.0 };
    if b > 0.0 {
        b += 2.0;
        let place = b.min((haut - 24.0 - y - fin).max(90.0));
        q.d.taille = (large, b);
        p.d.dedans = Some(Box::new((rect(0.0, y, large, place), q.d)));
        y += place;
    }
    if !f.boutons.is_empty() {
        a_droite(p, &f.boutons, large - x, y + 16.0, 36.0, f.attend);
    }
    y += fin;
    p.d.taille = (large, y);
    p.plaque(rect(0.0, 0.0, large, y), 24.0, Genre::Volet);
}
/// Où garder ce qui vient de changer.
fn sauver(e: &Etat, p: &mut Toile, x: f32, y: f32, l: f32) -> f32 {
    let c = *p.t;
    let mut y = y;
    p.texte(&t("Sauvegarder dans un profil"), rect(x, y, l, 24.0), style(14.0, GRAS, c.texte));
    y += 28.0;
    let actif = mot(&e.profil_actif()["Id"]);
    // Celui du PC d'abord, puis ceux de son mode, puis les autres.
    let autre = if e.mode() == Mode::Jeu { Mode::Bureau } else { Mode::Jeu };
    let mut tous: Vec<(Mode, String, String)> = [e.mode(), autre].into_iter().flat_map(|m| e.profils.du_mode(m).into_iter().map(move |(id, nom)| (m, id, nom))).collect();
    tous.sort_by_key(|x| x.1 != actif);
    for (m, id, nom) in tous {
        let r = rect(x - 10.0, y, l + 20.0, 34.0);
        let deja = e.deja.contains(&id);
        let nom = lire(&nom);
        let texte = if id == actif {
            crate::langue::tf("%1 (actuel)", &[&nom])
        } else if nom == m.nom() {
            nom
        } else {
            format!("{nom} ({})", m.nom())
        };
        p.texte(&texte, rect(x, y, l - 130.0, r.h), style(14.0, NORMAL, c.texte));
        if deja {
            let dit = t("Gardé");
            let ld = p.large(&dit, 13.0, NORMAL).ceil() + 1.0;
            p.texte(&dit, rect(x + l - ld, y, ld, r.h), style(13.0, NORMAL, c.discret));
            p.icone('\u{E73E}', rect(x + l - ld - 24.0, y, 18.0, r.h), 14.0, if m == Mode::Jeu { c.jeu } else { c.bureau });
        }
        p.zone(r, 9.0, Role::Choix, &texte, Action::SauverDans(id)).etat = deja;
        y += r.h;
    }
    let Some(m) = e.nouveau else {
        let s = t("+ Nouveau profil");
        p.texte(&s, rect(x, y, l, 34.0), style(14.0, NORMAL, c.accent));
        p.zone(rect(x - 10.0, y, l + 20.0, 34.0), 9.0, Role::Choix, &s, Action::Mode("nouveau", serde_json::Value::Null));
        return y + 34.0;
    };
    // Un nom, son mode, et c'est tout : il part de l'état du PC.
    let dit = t("Donne-lui un nom, par exemple celui du jeu. Il partira de tes réglages actuels.");
    y += 8.0 + p.para(&dit, x, y + 8.0, l, 13.0, NORMAL, c.discret, Align::Left) + 10.0;
    let mode = crate::langue::tf("Mode %1", &[&m.nom()]);
    let lm = p.large(&mode, 14.0, NORMAL).ceil() + 30.0;
    let champ = Champ::Libre(PROFIL_NEUF);
    p.champ(rect(x, y, l - lm - 8.0, 36.0), e.champ(PROFIL_NEUF), &t("Nom du profil"), e.curseur_de(champ), Action::Saisir(champ));
    let autre = if m == Mode::Jeu { Mode::Bureau } else { Mode::Jeu };
    p.bouton(rect(x + l - lm, y, lm, 36.0), &mode, None, Bouton::Simple, 14.0, Action::Mode("nouveau", serde_json::json!(autre.cle())));
    y += 46.0;
    let boutons = [(t("Annuler"), false, Action::Mode("nouveau-annuler", serde_json::Value::Null)), (t("Créer"), true, Action::Mode("nouveau-creer", serde_json::Value::Null))];
    a_droite(p, &boutons, x + l, y, 34.0, e.champ(PROFIL_NEUF).trim().is_empty());
    y + 34.0
}
/// Le champ du profil créé depuis cette fenêtre.
pub const PROFIL_NEUF: &str = "profil-neuf";

/// Les choix d'un menu. `mini` : la largeur du bouton qui l'ouvre.
pub fn liste(p: &mut Toile, v: &[crate::onglets::Choix], mini: f32, place: f32) {
    let c = *p.t;
    let large = v.iter().map(|x| p.large(&x.texte, 14.0, NORMAL)).fold(0.0, f32::max).ceil().min(460.0) + 58.0;
    let large = large.max(mini);
    let h = ((place - 40.0) / v.len().max(1) as f32).floor().clamp(18.0, 34.0);
    let mut y = 6.0;
    for x in v {
        let r = rect(6.0, y, large - 12.0, h);
        p.texte(&x.texte, rect(r.x + 12.0, y, r.w - 44.0, h), style(if h < 21.0 { 12.5 } else { 14.0 }, NORMAL, c.texte));
        if x.choisi {
            p.icone('\u{E73E}', rect(r.right() - 30.0, y, 18.0, h), 14.0_f32.min(h), c.accent);
        }
        p.zone(r, 9.0_f32.min(h / 2.0), Role::Choix, &x.texte, x.action.clone()).etat = x.choisi;
        y += h;
    }
    p.d.taille = (large, y + 6.0);
    p.plaque(rect(0.0, 0.0, large, y + 6.0), 16.0, Genre::Volet);
}
