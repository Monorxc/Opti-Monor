//! Windows + point : les émojis, dessinés avec la police de Windows. Rien n'est ajouté ni téléchargé ; un émoji que cette police ne connaît pas
//! n'est pas montré (les drapeaux de pays, que Windows ne dessine pas, ne sont donc pas dans la liste).
//!
//! `emojis.tsv` : l'émoji, ses marques, le français, l'anglais. Avant la virgule, son nom ; après, d'autres mots pour le trouver. Les marques :
//! `p` prend une teinte de peau, `g` existe aussi en femme et en homme, `m` pareil, pour un métier. La liste n'est lue qu'à l'ouverture.
use crate::index::simplifier;
use crate::langue::{anglais, t};
use crate::panneau::style;
use crate::saisie::{garde, garder, Envoi, Page, Suite};
use smooth_compose::painter::SCRIPT;
use smooth_compose::*;
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use windows::core::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const LISTE: &str = include_str!("emojis.tsv");
const POLICE: &str = "Segoe UI Emoji";
const COLONNES: usize = 8;
const RANGS: usize = 6;
const CASE: f32 = 44.0;
const BORD: f32 = 16.0;
const L: f32 = 2.0 * BORD + COLONNES as f32 * CASE;
const GRILLE: f32 = 98.0;
const H: f32 = GRILLE + RANGS as f32 * CASE + 54.0;
/// Quatre rangs.
const RECENTS: usize = 32;
/// L'onglet des récents, puis un émoji pour chaque catégorie de la liste.
const ONGLETS: [&str; 9] = ["\u{E823}", "😀", "👋", "🐻", "🍔", "✈️", "⚽", "💡", "❤️"];
/// Numéros de ce qui se clique : les cases d'abord.
const ONGLET: u32 = 10_000;
const TEINTE: u32 = 20_000;

#[derive(Clone, Copy, PartialEq)]
enum Genre {
    Tous,
    Femme,
    Homme,
}
struct Un {
    e: String,
    peau: bool,
    genre: Genre,
    onglet: usize,
    fr: &'static str,
    en: &'static str,
}
impl Un {
    fn nom(&self) -> String {
        let n = if anglais() { self.en } else { self.fr };
        let genre = match (self.genre, anglais()) {
            (Genre::Tous, _) => "",
            (Genre::Femme, false) => " (femme)",
            (Genre::Femme, true) => " (woman)",
            (Genre::Homme, false) => " (homme)",
            (Genre::Homme, true) => " (man)",
        };
        format!("{}{genre}", n.split(',').next().unwrap_or(n))
    }
}
/// Toute la liste, chaque métier et chaque geste aussi en femme et en homme.
fn liste() -> Vec<Un> {
    let (mut v, mut onglet) = (Vec::with_capacity(1700), 0);
    for l in LISTE.lines() {
        if l.starts_with("# ") {
            onglet += 1;
            continue;
        }
        let mut c = l.split('\t');
        let (Some(e), Some(marques), Some(fr), Some(en)) = (c.next(), c.next(), c.next(), c.next()) else { continue };
        let mut un = |e: String, genre| v.push(Un { e, peau: marques.contains('p'), genre, onglet, fr, en });
        un(e.into(), Genre::Tous);
        for (genre, signe, adulte) in [(Genre::Femme, "\u{2640}", "👩"), (Genre::Homme, "\u{2642}", "👨")] {
            if marques.contains('g') {
                un(format!("{e}\u{200d}{signe}\u{fe0f}"), genre);
            } else if marques.contains('m') {
                un(e.replacen('🧑', adulte, 1), genre);
            }
        }
    }
    v
}
/// Avec cette teinte de peau, de 1 (claire) à 5 (foncée) : sur le premier signe, et sur chaque autre personne.
fn teindre(e: &str, teinte: u8) -> String {
    let Some(ton) = (1..=5).contains(&teinte).then(|| char::from_u32(0x1f3fa + teinte as u32)).flatten() else { return e.into() };
    let (mut s, mut c, mut premier) = (String::new(), e.chars().peekable(), true);
    while let Some(x) = c.next() {
        s.push(x);
        if std::mem::take(&mut premier) || matches!(x, '🧑' | '👩' | '👨') {
            s.push(ton);
            c.next_if_eq(&'\u{fe0f}');
        }
    }
    s
}
/// Sans teinte de peau.
fn nu(e: &str) -> String {
    e.chars().filter(|c| !('\u{1f3fb}'..='\u{1f3ff}').contains(c) && *c != '\u{fe0f}').collect()
}
/// Ce mot écrit sans accent ni ligature.
fn plat(s: &str) -> String {
    simplifier(s).replace('œ', "oe")
}
/// À quel point cette question lui va. Plus c'est petit, mieux c'est ; rien : pas du tout. Tous les mots doivent y être, dans une langue ou l'autre.
fn note(u: &Un, mots: &[String]) -> Option<u32> {
    let genre = match u.genre {
        Genre::Tous => "",
        Genre::Femme => ",femme,woman",
        Genre::Homme => ",homme,man",
    };
    let tout = plat(&format!("{}\n{}{genre}", u.fr, u.en));
    let mots_de_lui = || tout.lines().flat_map(|l| l.split(',').enumerate()).flat_map(|(n, p)| p.split([' ', '\'', '-', '(', ')']).filter(|m| !m.is_empty()).enumerate().map(move |(i, m)| (n, i, m)));
    let mut total = (u.genre != Genre::Tous) as u32;
    for q in mots {
        // « cœurs » trouve « cœur ».
        let seul = q.strip_suffix('s').filter(|s| s.len() > 2).unwrap_or(q);
        total += mots_de_lui()
            .filter_map(|(partie, rang, m)| {
                let entier = m == q || m == seul;
                (entier || m.starts_with(seul)).then_some(match (partie, rang) {
                    (0, 0) => 0,
                    (0, _) => 4,
                    _ => 6,
                } + if entier { 0 } else { 9 })
            })
            .min()?;
    }
    Some(total)
}
fn chercher(tout: &[Un], q: &str) -> Vec<usize> {
    let mots: Vec<String> = plat(q).split_whitespace().map(str::to_string).collect();
    let mut v: Vec<(u32, usize)> = tout.iter().enumerate().filter_map(|(n, u)| note(u, &mots).map(|x| (x, n))).collect();
    v.sort();
    v.truncate(COLONNES * 25);
    v.into_iter().map(|x| x.1).collect()
}
/// Ce que la police de ce PC sait dessiner.
fn connus() -> Option<IDWriteFont> {
    unsafe {
        let u: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
        let (mut c, mut n, mut la) = (None, 0, BOOL(0));
        u.GetSystemFontCollection(&mut c, false).ok()?;
        let c = c?;
        c.FindFamilyName(&HSTRING::from(POLICE), &mut n, &mut la).ok()?;
        c.GetFontFamily(n).ok()?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL).ok()
    }
}

pub struct Emojis {
    tout: Vec<Un>,
    /// Pas encore vérifié avec la police : il faut de quoi dessiner.
    trier: bool,
    q: String,
    onglet: usize,
    /// Ce qui est montré : l'émoji, et sa place dans la liste.
    vus: Vec<(String, usize)>,
    choisi: usize,
    /// Le premier rang montré.
    haut: usize,
    teinte: u8,
    recents: Vec<String>,
    /// Choisis avec Maj : ils partiront ensemble.
    prets: Vec<String>,
}
impl Emojis {
    pub fn nouveau() -> Emojis {
        let recents: Vec<String> = garde("recents").unwrap_or_default().split(' ').filter(|e| !e.is_empty()).take(RECENTS).map(str::to_string).collect();
        let teinte = garde("teinte").and_then(|t| t.parse().ok()).filter(|t| *t <= 5).unwrap_or(0);
        let mut e = Emojis { tout: liste(), trier: true, q: String::new(), onglet: recents.is_empty() as usize, vus: vec![], choisi: 0, haut: 0, teinte, recents, prets: vec![] };
        e.proposer();
        e
    }
    fn proposer(&mut self) {
        let teinte = |n: usize| {
            let u = &self.tout[n];
            (if u.peau { teindre(&u.e, self.teinte) } else { u.e.clone() }, n)
        };
        self.vus = if !self.q.trim().is_empty() {
            chercher(&self.tout, &self.q).into_iter().map(teinte).collect()
        } else if self.onglet == 0 {
            self.recents.iter().filter_map(|r| self.tout.iter().position(|u| nu(&u.e) == nu(r)).map(|n| (r.clone(), n))).collect()
        } else {
            (0..self.tout.len()).filter(|n| self.tout[*n].onglet == self.onglet).map(teinte).collect()
        };
        (self.choisi, self.haut) = (0, 0);
    }
    fn aller_a(&mut self, onglet: usize) -> Suite {
        self.q.clear();
        self.onglet = onglet;
        self.proposer();
        Suite::Peindre
    }
    fn aller(&mut self, n: usize) -> Suite {
        self.choisi = n.min(self.vus.len().saturating_sub(1));
        self.haut = self.haut.clamp((self.choisi / COLONNES + 1).saturating_sub(RANGS), self.choisi / COLONNES);
        Suite::Peindre
    }
    fn teinter(&mut self) -> Suite {
        self.teinte = (self.teinte + 1) % 6;
        garder("teinte", &self.teinte.to_string());
        let ou = (self.choisi, self.haut);
        self.proposer();
        (self.choisi, self.haut) = ou;
        Suite::Peindre
    }
    fn prendre(&mut self, n: usize, garder_ouvert: bool) -> Suite {
        if let Some((e, _)) = self.vus.get(n).cloned() {
            self.recents.retain(|r| nu(r) != nu(&e));
            self.recents.insert(0, e.clone());
            self.recents.truncate(RECENTS);
            garder("recents", &self.recents.join(" "));
            self.prets.push(e);
        }
        match (garder_ouvert, self.prets.is_empty()) {
            (true, _) => self.aller(n),
            (false, true) => Suite::Rien,
            (false, false) => Suite::Envoyer(Envoi::Ecrire(self.prets.concat())),
        }
    }
}
impl Page for Emojis {
    fn dim(&self) -> (f32, f32) {
        (L, H)
    }
    fn touche(&mut self, k: VIRTUAL_KEY, ctrl: bool, maj: bool) -> Suite {
        let (n, page) = (self.vus.len(), COLONNES * RANGS);
        match k {
            VK_ESCAPE if self.q.is_empty() => Suite::Fermer,
            VK_ESCAPE => self.aller_a(self.onglet),
            VK_RETURN => self.prendre(self.choisi, maj),
            VK_LEFT => self.aller(self.choisi.saturating_sub(1)),
            VK_RIGHT => self.aller(self.choisi + 1),
            VK_UP => self.aller(self.choisi.checked_sub(COLONNES).unwrap_or(self.choisi)),
            VK_DOWN if self.choisi / COLONNES < n.saturating_sub(1) / COLONNES => self.aller(self.choisi + COLONNES),
            VK_PRIOR => self.aller(self.choisi.checked_sub(page).unwrap_or(self.choisi % COLONNES)),
            VK_NEXT => self.aller(self.choisi + page),
            VK_HOME => self.aller(0),
            VK_END => self.aller(n),
            VK_TAB => self.aller_a((self.onglet + if maj { ONGLETS.len() - 1 } else { 1 }) % ONGLETS.len()),
            VK_T if ctrl => self.teinter(),
            VK_BACK if self.q.is_empty() => {
                self.prets.pop();
                Suite::Peindre
            }
            VK_BACK => {
                if ctrl {
                    self.q.clear();
                } else {
                    self.q.pop();
                }
                self.proposer();
                Suite::Peindre
            }
            _ => Suite::Rien,
        }
    }
    fn lettre(&mut self, c: char) -> Suite {
        if c == ' ' && self.q.is_empty() || self.q.chars().count() >= 40 {
            return Suite::Rien;
        }
        self.q.push(c);
        self.proposer();
        Suite::Peindre
    }
    fn clic(&mut self, quoi: u32, maj: bool) -> Suite {
        match quoi {
            TEINTE => self.teinter(),
            o if o >= ONGLET => self.aller_a((o - ONGLET) as usize),
            n => self.prendre(n as usize, maj),
        }
    }
    fn molette(&mut self, crans: i32) -> Suite {
        let max = self.vus.len().div_ceil(COLONNES).saturating_sub(RANGS);
        self.haut = (self.haut as i32 - 2 * crans).clamp(0, max as i32) as usize;
        Suite::Peindre
    }
    fn peindre(&mut self, p: &mut Painter, pal: &Palette, survol: Option<u32>) -> Vec<(Rect, u32)> {
        let dessin = |taille: f32| TextStyle { size: taille, weight: SCRIPT + 400, align: Align::Center, color: pal.text, wrap: false };
        if std::mem::take(&mut self.trier) {
            p.shared().set_extra(&["Segoe UI"], &[POLICE]);
            // Une suite que la police ne connaît pas se dessine en morceaux : elle est plus large qu'un seul émoji.
            let large = |e: &str| p.shared().measure(e, 24.0, SCRIPT + 400, Some(1e4)).0;
            let (f, un) = (connus(), large("😀") * 1.4);
            self.tout.retain(|u| f.as_ref().is_none_or(|f| unsafe { f.HasCharacter(u.e.chars().next().map_or(0, u32::from)) }.is_ok_and(|b| b.as_bool())) && (!u.e.contains('\u{200d}') || large(&u.e) < un));
            self.proposer();
        }
        let mut zones = vec![];
        // La recherche, et la teinte de peau.
        let champ = rect(BORD, 14.0, L - 2.0 * BORD - 44.0, 36.0);
        p.fill(champ, 18.0, pal.track);
        p.icon('\u{E721}', rect(champ.x + 11.0, champ.y, 18.0, champ.h), 13.0, pal.dim);
        let prets = self.prets.concat();
        let large = if prets.is_empty() { 0.0 } else { (p.shared().measure(&prets, 17.0, SCRIPT + 400, Some(1e4)).0 + 8.0).min(130.0) };
        let ecrit = rect(champ.x + 36.0, champ.y, champ.w - 46.0 - large, champ.h);
        let trait_ = |p: &mut Painter, x: f32| p.fill(rect(x, champ.y + 9.0, 1.5, 18.0), 0.7, pal.accent);
        if self.q.is_empty() {
            trait_(p, ecrit.x - 3.0);
            p.text(t("Chercher un émoji"), ecrit, style(13.5, 400, pal.dim, Align::Left));
        } else {
            p.text(&self.q, ecrit, style(13.5, 500, pal.text, Align::Left));
            let x = p.measure(&self.q, 13.5, 500).min(ecrit.w);
            trait_(p, ecrit.x + x + 1.0);
        }
        if large > 0.0 {
            let r = rect(champ.right() - 10.0 - large, champ.y, large, champ.h);
            p.clip(r);
            // Les derniers choisis d'abord, s'il n'y a pas la place.
            p.text(&prets, r, TextStyle { align: Align::Right, ..dessin(17.0) });
            p.unclip();
        }
        let peau = rect(L - BORD - 36.0, 14.0, 36.0, 36.0);
        p.fill(peau, 18.0, if survol == Some(TEINTE) { pal.raised } else { pal.track });
        p.text(&teindre("✋", self.teinte), peau, dessin(17.0));
        zones.push((peau, TEINTE));
        // Les catégories.
        let l = (L - 2.0 * BORD) / ONGLETS.len() as f32;
        for (n, o) in ONGLETS.iter().enumerate() {
            let r = rect(BORD + n as f32 * l, 57.0, l, 34.0);
            let (id, ici) = (ONGLET + n as u32, n == self.onglet && self.q.is_empty());
            if ici || survol == Some(id) {
                p.fill(r.inset(2.0, 1.0), 10.0, if ici { pal.raised } else { pal.track });
            }
            if n == 0 {
                p.icon('\u{E823}', r, 15.0, pal.text);
            } else {
                p.text(o, r, dessin(16.0));
            }
            if ici {
                p.fill(rect(r.cx() - 8.0, r.bottom() - 2.0, 16.0, 2.5), 1.2, pal.accent);
            }
            zones.push((r, id));
        }
        // Seulement les rangs qui se voient.
        for (n, (e, _)) in self.vus.iter().enumerate().skip(self.haut * COLONNES).take(COLONNES * RANGS) {
            let r = rect(BORD + (n % COLONNES) as f32 * CASE, GRILLE + (n / COLONNES - self.haut) as f32 * CASE, CASE, CASE);
            let c = r.inset(1.5, 1.5);
            if n == self.choisi {
                p.fill(c, 11.0, pal.raised);
                p.stroke(c, 11.0, 2.0, pal.accent);
            } else if survol == Some(n as u32) {
                p.fill(c, 11.0, pal.raised);
            }
            p.text(e, r, dessin(24.0));
            zones.push((r, n as u32));
        }
        let rangs = self.vus.len().div_ceil(COLONNES);
        if rangs > RANGS {
            let tout = RANGS as f32 * CASE;
            let h = (tout * RANGS as f32 / rangs as f32).max(24.0);
            p.fill(rect(L - 9.0, GRILLE + (tout - h) * self.haut as f32 / (rangs - RANGS) as f32, 3.0, h), 1.5, pal.dim.alpha(pal.dim.a * 0.5));
        }
        if self.vus.is_empty() {
            let mot = if self.q.is_empty() { t("Ceux que tu choisis viendront ici") } else { t("Aucun émoji de ce nom") };
            p.text(mot, rect(BORD, GRILLE + 100.0, L - 2.0 * BORD, 24.0), style(13.0, 400, pal.dim, Align::Center));
        }
        // En bas : celui qui est choisi, ou celui sous la souris.
        let vu = survol.map(|s| s as usize).filter(|s| *s < self.vus.len()).unwrap_or(self.choisi);
        let bas = GRILLE + RANGS as f32 * CASE + 6.0;
        p.fill(rect(BORD, bas, L - 2.0 * BORD, 1.0), 0.5, pal.line);
        let ligne = |y: f32, x: f32| rect(x, bas + y, L - BORD - x, 17.0);
        if survol == Some(TEINTE) {
            p.text(t("Teinte de peau"), ligne(6.0, BORD + 4.0), style(12.5, 600, pal.text, Align::Left));
            p.text(t("Un clic, ou Ctrl + T, passe à la suivante"), ligne(23.0, BORD + 4.0), style(11.0, 400, pal.dim, Align::Left));
        } else if let Some((e, n)) = self.vus.get(vu) {
            p.text(e, rect(BORD, bas + 5.0, 36.0, 38.0), dessin(24.0));
            p.text(&self.tout[*n].nom(), ligne(6.0, BORD + 44.0), style(12.5, 600, pal.text, Align::Left));
            p.text(t("Entrée l'écrit, Maj + Entrée pour plusieurs"), ligne(23.0, BORD + 44.0), style(11.0, 400, pal.dim, Align::Left));
        }
        zones
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn premiers(q: &str, n: usize) -> Vec<String> {
        let v = liste();
        chercher(&v, q).into_iter().take(n).map(|n| v[n].e.clone()).collect()
    }
    #[test]
    fn liste_en_ordre() {
        let v = liste();
        assert_eq!(v.last().unwrap().onglet, ONGLETS.len() - 1);
        assert!(v.len() > 1500, "{}", v.len());
        let mut vus = std::collections::HashSet::new();
        for u in &v {
            assert!(vus.insert(nu(&u.e)), "deux fois : {}", u.e);
            assert!(!u.fr.is_empty() && !u.en.is_empty() && !u.e.contains(char::is_whitespace), "{}", u.e);
        }
        assert_eq!(LISTE.lines().filter(|l| !l.starts_with('#')).map(|l| l.split('\t').count()).find(|n| *n != 4), None);
    }
    #[test]
    fn trouve_dans_les_deux_langues() {
        for (q, e) in [("coeur rouge", "❤️"), ("Cœurs", "💖"), ("pouce", "👍"), ("thumbs", "👍"), ("mdr", "😂"), ("lol", "😂"), ("fusée", "🚀"), ("fusee", "🚀"), ("rocket", "🚀"), ("chat noir", "🐈‍⬛"), ("pompier femme", "👩‍🚒"), ("woman firefighter", "👩‍🚒"), ("anniv", "🎂"), ("feu", "🔥"), ("fire", "🔥")] {
            assert!(premiers(q, 24).iter().any(|x| x == e), "{q} : {:?}", premiers(q, 24));
        }
        assert_eq!((premiers("fusée", 1), premiers("coeur", 1)), (vec!["🚀".to_string()], vec!["❤️".to_string()]));
        assert!(premiers("zzzzqx", 5).is_empty());
    }
    #[test]
    fn teintes() {
        assert_eq!(teindre("👍", 3), "👍\u{1f3fd}");
        assert_eq!(teindre("👍", 0), "👍");
        // Le signe qui demande la couleur s'en va avec la teinte.
        assert_eq!(teindre("☝️", 1), "☝\u{1f3fb}");
        assert_eq!(teindre("👩‍🚒", 5), "👩\u{1f3ff}\u{200d}🚒");
        assert_eq!(teindre("🧑‍🤝‍🧑", 2), "🧑\u{1f3fc}\u{200d}🤝\u{200d}🧑\u{1f3fc}");
        assert_eq!(teindre("🕵️\u{200d}♀️", 4), "🕵\u{1f3fe}\u{200d}♀️");
        assert_eq!(nu(&teindre("☝️", 4)), nu("☝️"));
    }
    #[test]
    fn au_clavier() {
        let mut e = Emojis { tout: liste(), trier: false, q: String::new(), onglet: 1, vus: vec![], choisi: 0, haut: 0, teinte: 0, recents: vec![], prets: vec![] };
        e.proposer();
        let n = e.vus.len();
        e.touche(VK_UP, false, false);
        assert_eq!(e.choisi, 0);
        e.touche(VK_DOWN, false, false);
        assert_eq!((e.choisi, e.haut), (COLONNES, 0));
        e.touche(VK_NEXT, false, false);
        assert_eq!(e.choisi, COLONNES * (RANGS + 1));
        assert!(e.haut > 0);
        e.touche(VK_END, false, false);
        assert_eq!(e.choisi, n - 1);
        e.touche(VK_DOWN, false, false);
        assert_eq!(e.choisi, n - 1);
        e.touche(VK_HOME, false, false);
        assert_eq!((e.choisi, e.haut), (0, 0));
        "licorne".chars().for_each(|c| drop(e.lettre(c)));
        assert_eq!(e.vus[0].0, "🦄");
        assert!(matches!(e.touche(VK_ESCAPE, false, false), Suite::Peindre) && e.q.is_empty());
        assert!(matches!(e.touche(VK_ESCAPE, false, false), Suite::Fermer));
        e.touche(VK_TAB, false, true);
        assert_eq!(e.onglet, 0);
        assert!(e.vus.is_empty() && matches!(e.touche(VK_RETURN, false, false), Suite::Rien));
    }
}
