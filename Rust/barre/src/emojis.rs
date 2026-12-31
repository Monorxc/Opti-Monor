//! Windows + point : les émojis, dessinés avec la police de Windows. Rien n'est ajouté ni téléchargé ; un émoji que cette police ne connaît pas
//! n'est pas montré (les drapeaux de pays, que Windows ne dessine pas, ne sont donc pas dans la liste).
//!
//! `emojis.tsv` : l'émoji, ses marques, le français, l'anglais. Avant la virgule, son nom ; après, d'autres mots pour le trouver. Les marques :
//! `p` prend une teinte de peau, `g` existe aussi en femme et en homme, `m` pareil, pour un métier. La liste n'est lue qu'à l'ouverture.
//!
//! Un émoji de Windows 11 se dessine en 4 ms environ : une page entière figerait la barre. Deux fils les dessinent donc à part, ceux qui se voient
//! d'abord, chacun une seule fois. Ils s'en vont avec le panneau, et leur mémoire avec eux (mesuré : 30 Mo au plus fort, contre 150 en les
//! dessinant avec le reste).
use crate::index::simplifier;
use crate::langue::{anglais, t};
use crate::panneau::style;
use crate::saisie::{self, garde, garder, Envoi, Page, Suite};
use smooth_compose::*;
use smooth_shapes::color::Palette;
use smooth_shapes::{rect, Rect};
use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows::Win32::Graphics::DirectWrite::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

const LISTE: &str = include_str!("emojis.tsv");
const POLICE: &str = "Segoe UI Emoji";
const COLONNES: usize = 8;
const RANGS: usize = 6;
const CASE: f32 = 44.0;
/// Le côté du dessin d'un émoji de 24.
const IMAGE: f32 = 40.0;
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
    /// La police sait-elle le dessiner ? Demandé seulement quand il va se montrer.
    connu: Cell<Option<bool>>,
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
        let mut un = |e: String, genre| v.push(Un { e, peau: marques.contains('p'), genre, onglet, connu: Cell::new(None), fr, en });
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
struct Police {
    u: IDWriteFactory,
    font: IDWriteFont,
    format: IDWriteTextFormat,
    /// La largeur d'un seul émoji.
    un: f32,
}
fn format(u: &IDWriteFactory, taille: f32) -> Result<IDWriteTextFormat> {
    unsafe {
        let f = u.CreateTextFormat(&HSTRING::from(POLICE), None, DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL, taille, w!("fr-FR"))?;
        f.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        f.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        f.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        Ok(f)
    }
}
impl Police {
    fn nouvelle() -> Result<Police> {
        unsafe {
            let u: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let (mut c, mut n, mut la) = (None, 0, BOOL(0));
            u.GetSystemFontCollection(&mut c, false)?;
            let c = c.ok_or_else(Error::empty)?;
            c.FindFamilyName(&HSTRING::from(POLICE), &mut n, &mut la)?;
            let font = c.GetFontFamily(n)?.GetFirstMatchingFont(DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL)?;
            let format = format(&u, 24.0)?;
            let mut p = Police { u, font, format, un: 0.0 };
            p.un = p.large("😀");
            Ok(p)
        }
    }
    fn large(&self, e: &str) -> f32 {
        let mut m = DWRITE_TEXT_METRICS::default();
        let _ = unsafe { self.u.CreateTextLayout(&e.encode_utf16().collect::<Vec<_>>(), &self.format, 1e4, 1e4).and_then(|l| l.GetMetrics(&mut m)) };
        m.width
    }
    fn connait(&self, e: &str) -> bool {
        // Une suite que la police ne connaît pas se dessine en morceaux : elle est plus large qu'un seul émoji.
        unsafe { self.font.HasCharacter(e.chars().next().map_or(0, u32::from)) }.is_ok_and(|b| b.as_bool()) && (!e.contains('\u{200d}') || self.large(e) < self.un * 1.4)
    }
}

/// Ceux qui dessinent les émojis à part.
#[derive(Default)]
struct Atelier {
    commande: Arc<(Mutex<Commande>, Condvar)>,
    /// Déjà dessinés. Aucun des deux fils n'y touche.
    faits: HashMap<String, Rc<Bitmap>>,
}
#[derive(Default)]
struct Commande {
    /// Le prochain d'abord. Refaite à chaque image : ce qui ne se voit plus n'est plus dessiné.
    voulus: Vec<String>,
    en_main: Vec<String>,
    finis: Vec<(String, u32, Vec<u8>)>,
    /// Le côté d'un dessin, en points de l'écran. 0 : pas encore commencé.
    cote: u32,
    repeint: Option<Instant>,
    fin: bool,
}
/// Ce qui est gardé tant que le panneau est ouvert : les dernières pages vues.
const GARDES: usize = 400;
impl Atelier {
    fn tenir(&self) -> MutexGuard<'_, Commande> {
        self.commande.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Reçoit ce qui est fait, et demande ce qui manque.
    fn suivre(&mut self, cote: u32, visibles: Vec<String>, bientot: Vec<String>) {
        let mut c = self.commande.0.lock().unwrap_or_else(|e| e.into_inner());
        if self.faits.len() > GARDES {
            self.faits.retain(|e, _| visibles.contains(e));
        }
        for (e, l, v) in c.finis.drain(..) {
            self.faits.insert(e, Bitmap::new(l, l, v));
        }
        c.voulus.clear();
        for e in visibles.into_iter().chain(bientot) {
            if !self.faits.contains_key(&e) && !c.en_main.contains(&e) && !c.voulus.contains(&e) {
                c.voulus.push(e);
            }
        }
        let premiere = std::mem::replace(&mut c.cote, cote) == 0;
        drop(c);
        if premiere {
            for _ in 0..2 {
                let c = self.commande.clone();
                std::thread::spawn(move || {
                    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                    if let Err(e) = dessiner(&c, cote) {
                        crate::noter(&format!("émojis non dessinés : {e}"));
                    }
                    unsafe { CoUninitialize() };
                });
            }
        }
        self.commande.1.notify_all();
    }
}
impl Drop for Atelier {
    fn drop(&mut self) {
        self.tenir().fin = true;
        self.commande.1.notify_all();
    }
}
/// Un des fils : il dessine tant que le panneau est ouvert.
fn dessiner(c: &(Mutex<Commande>, Condvar), cote: u32) -> Result<()> {
    unsafe {
        let w: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let u: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let f = format(&DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?, cote as f32 * 24.0 / IMAGE)?;
        let b = w.CreateBitmap(cote, cote, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let genre = D2D1_RENDER_TARGET_PROPERTIES { r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE, pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED }, dpiX: 96.0, dpiY: 96.0, ..Default::default() };
        let r = u.CreateWicBitmapRenderTarget(&b, &genre)?;
        let noir = r.CreateSolidColorBrush(&D2D1_COLOR_F { a: 1.0, ..Default::default() }, None)?;
        let tout = D2D_RECT_F { left: 0.0, top: 0.0, right: cote as f32, bottom: cote as f32 };
        let mut m = c.0.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            if m.fin {
                return Ok(());
            }
            if m.voulus.is_empty() {
                m = c.1.wait(m).unwrap_or_else(|e| e.into_inner());
                continue;
            }
            let e = m.voulus.remove(0);
            m.en_main.push(e.clone());
            drop(m);
            r.BeginDraw();
            r.Clear(None);
            r.DrawText(&e.encode_utf16().collect::<Vec<_>>(), &f, &tout, &noir, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, DWRITE_MEASURING_MODE_NATURAL);
            r.EndDraw(None, None)?;
            let mut v = vec![0u8; (cote * cote * 4) as usize];
            b.CopyPixels(std::ptr::null(), cote * 4, &mut v)?;
            m = c.0.lock().unwrap_or_else(|e| e.into_inner());
            m.en_main.retain(|x| *x != e);
            m.finis.push((e, cote, v));
            // Montrés par petits groupes, puis dès que tout est là.
            if m.voulus.is_empty() && m.en_main.is_empty() || m.repeint.is_none_or(|t| t.elapsed() > Duration::from_millis(40)) {
                m.repeint = Some(Instant::now());
                saisie::repeindre();
            }
        }
    }
}

pub struct Emojis {
    tout: Vec<Un>,
    police: Option<Police>,
    atelier: Atelier,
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
        let mut e = Emojis { tout: liste(), police: Police::nouvelle().ok(), atelier: Atelier::default(), q: String::new(), onglet: recents.is_empty() as usize, vus: vec![], choisi: 0, haut: 0, teinte, recents, prets: vec![] };
        e.proposer();
        e
    }
    fn proposer(&mut self) {
        // Sans réponse de la police, tout est montré.
        let connu = |n: &usize| {
            let u = &self.tout[*n];
            self.police.as_ref().is_none_or(|p| u.connu.get().unwrap_or_else(|| {
                u.connu.set(Some(p.connait(&u.e)));
                u.connu.get() == Some(true)
            }))
        };
        let teinte = |n: usize| {
            let u = &self.tout[n];
            (if u.peau { teindre(&u.e, self.teinte) } else { u.e.clone() }, n)
        };
        self.vus = if !self.q.trim().is_empty() {
            chercher(&self.tout, &self.q).into_iter().filter(connu).map(teinte).collect()
        } else if self.onglet == 0 {
            self.recents.iter().filter_map(|r| self.tout.iter().position(|u| nu(&u.e) == nu(r)).map(|n| (r.clone(), n))).collect()
        } else {
            (0..self.tout.len()).filter(|n| self.tout[*n].onglet == self.onglet).filter(connu).map(teinte).collect()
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
        let main = teindre("✋", self.teinte);
        let cases = |rangs: std::ops::Range<usize>| self.vus.iter().skip(rangs.start * COLONNES).take(rangs.len() * COLONNES).map(|v| v.0.clone());
        let visibles = cases(self.haut..self.haut + RANGS).chain(ONGLETS[1..].iter().map(|o| o.to_string())).chain([main.clone()]).chain(self.prets.clone()).collect();
        // Puis deux rangs d'avance : la molette les trouve prêts.
        let bientot = cases(self.haut + RANGS..self.haut + RANGS + 2).collect();
        self.atelier.suivre((IMAGE * p.scale).round() as u32, visibles, bientot);
        // Au centre de cette case, sur des points entiers : à sa taille, chaque point est montré tel quel.
        let faits = &self.atelier.faits;
        let dessin = |p: &Painter, e: &str, r: Rect, taille: f32| {
            if let Some(b) = faits.get(e) {
                let l = IMAGE * taille / 24.0;
                let entier = |v: f32| (v * p.scale).round() / p.scale;
                p.image_fit(b, rect(entier(r.cx() - l / 2.0), entier(r.y + (r.h - l) / 2.0), if taille == 24.0 { b.w as f32 / p.scale } else { l }, if taille == 24.0 { b.h as f32 / p.scale } else { l }), 1.0);
            }
        };
        let mut zones = vec![];
        // La recherche, et la teinte de peau.
        let champ = rect(BORD, 14.0, L - 2.0 * BORD - 44.0, 36.0);
        p.fill(champ, 18.0, pal.track);
        p.icon('\u{E721}', rect(champ.x + 11.0, champ.y, 18.0, champ.h), 13.0, pal.dim);
        const PRET: f32 = 24.0;
        let large = (self.prets.len() as f32 * PRET).min(5.0 * PRET);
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
            // Les derniers choisis, s'il n'y a pas la place.
            for (n, e) in self.prets.iter().rev().take(5).enumerate() {
                dessin(p, e, rect(r.right() - (n + 1) as f32 * PRET, r.y, PRET, r.h), 17.0);
            }
            p.unclip();
        }
        let peau = rect(L - BORD - 36.0, 14.0, 36.0, 36.0);
        p.fill(peau, 18.0, if survol == Some(TEINTE) { pal.raised } else { pal.track });
        dessin(p, &main, peau, 17.0);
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
                dessin(p, o, r, 16.0);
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
            dessin(p, e, r, 24.0);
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
            dessin(p, e, rect(BORD, bas + 5.0, 36.0, 38.0), 24.0);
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
        let mut e = Emojis { tout: liste(), police: None, atelier: Atelier::default(), q: String::new(), onglet: 1, vus: vec![], choisi: 0, haut: 0, teinte: 0, recents: vec![], prets: vec![] };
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
