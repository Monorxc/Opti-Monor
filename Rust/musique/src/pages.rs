//! Ce qui se voit. Chaque page se redessine en entier à la demande, et note au passage où l'on peut cliquer.
use crate::appli::*;
use crate::catalogue::*;
use crate::egaliseur::{BANDES, FORMES};
use crate::file::Repeter;
use crate::langue::{t, tf};
use crate::paroles::{en_cours, Paroles};
use crate::reglages::{Module, MODULES};
use crate::soloist::{Etape, Panne};
use crate::themes::THEMES;
use crate::toile::{police, r, rvb, Police, Toile, C, R};
use windows::Win32::Foundation::RECT;

pub const HAUT: f32 = 48.0;
const BAS: f32 = 92.0;
const M: f32 = 10.0;
const RANG: f32 = 54.0;
const CARTE: f32 = 156.0;

const P_LIRE: char = '\u{E768}';
const P_PAUSE: char = '\u{E769}';
const P_AVANT: char = '\u{E892}';
const P_APRES: char = '\u{E893}';
const P_HASARD: char = '\u{E8B1}';
const P_TOUT: char = '\u{E8EE}';
const P_UN: char = '\u{E8ED}';
const P_SON: char = '\u{E767}';
const P_MUET: char = '\u{E74F}';
const P_LOUPE: char = '\u{E721}';
const P_ACCUEIL: char = '\u{E80F}';
const P_COEUR: char = '\u{EB52}';
const P_NOTE: char = '\u{EC4F}';
const P_DOSSIER: char = '\u{E8B7}';
const P_MODULES: char = '\u{EA86}';
const P_FILE: char = '\u{E8FD}';
const P_PAROLES: char = '\u{E8D2}';
const P_ECRAN: char = '\u{E740}';
const P_MINI: char = '\u{E8A7}';
const P_LUNE: char = '\u{E708}';
const P_PLUS: char = '\u{E710}';
const P_FERMER: char = '\u{E711}';
const P_RETOUR: char = '\u{E72B}';
const P_COCHE: char = '\u{E73E}';
const P_POINTS: char = '\u{E712}';

const T_CORPS: Police = police(14.0, 400);
const T_FORT: Police = police(14.0, 600);
const T_PETIT: Police = police(12.5, 400);
const T_TITRE: Police = police(20.0, 650);
const T_GRAND: Police = police(34.0, 700);

impl Appli {
    /// Peint cette partie de la fenêtre (en points de l'écran).
    pub fn peindre(&mut self, zone: RECT) -> windows::core::Result<()> {
        let Some(mut t) = self.toile.take() else { return Ok(()) };
        t.echelle(self.k);
        let r = t.commencer(zone);
        if r.is_ok() {
            // Une partie seulement : les zones sont toutes notées quand même, mais les pochettes hors de cette partie ne sont pas demandées.
            let entier = self.entiere(&zone);
            if entier {
                self.images.nouveau_dessin();
            }
            self.zones.clear();
            t.fond(&self.teintes.fond, self.taille.0, self.taille.1);
            match self.forme {
                Forme::Normale => self.normale(&mut t),
                Forme::Mini => self.mini(&mut t),
                Forme::Cinema => self.cinema(&mut t),
            }
            let bas = self.avis(&mut t);
            self.bulle(&mut t, bas);
            self.menu(&mut t);
            self.etiquette(&mut t);
            if entier {
                self.images.alleger();
            }
        }
        self.toile = Some(t);
        r
    }

    // ----------------------------------------------------------- Les pièces ------
    fn zone(&mut self, z: R, geste: Geste, aide: &'static str) {
        if !z.vide() {
            self.zones.push(Zone { r: z, geste, aide });
        }
    }
    fn anneau(&self, g: &mut Toile, z: R, rayon: f32, geste: &Geste) {
        if self.active && self.focus.as_ref() == Some(geste) {
            g.bord(z.dedans(-2.0), rayon + 2.0, 2.0, self.teintes.accent, self.teintes.accent);
        }
    }
    /// Une phrase entière, sur autant de lignes qu'il faut. Rend sa hauteur.
    fn phrase(&self, g: &mut Toile, s: &str, x: f32, y: f32, w: f32, c: C) -> f32 {
        let h = g.hauteur(s, T_CORPS.plusieurs(), w);
        g.texte(s, r(x, y, w, h + 2.0), T_CORPS.plusieurs(), c);
        h
    }
    fn verre(&self, g: &mut Toile, z: R, rayon: f32) {
        let c = &self.teintes;
        g.degrade(z, rayon, c.verre.0, c.verre.1);
        g.bord(z, rayon, 1.0, c.bord.0, c.bord.1);
    }
    /// Un bouton rond avec un pictogramme.
    fn rond(&mut self, g: &mut Toile, z: R, p: char, taille: f32, geste: Geste, choisi: bool, aide: &'static str) {
        if self.dessus(z) {
            g.plein(z, z.h / 2.0, self.teintes.creux);
        }
        let c = if choisi { self.teintes.accent } else { self.teintes.texte };
        g.picto(p, z, taille, c);
        if choisi {
            g.plein(r(z.x + z.w / 2.0 - 2.0, z.bas() - 5.0, 4.0, 4.0), 2.0, c);
        }
        self.anneau(g, z, z.h / 2.0, &geste);
        self.zone(z, geste, aide);
    }
    /// Un bouton avec un texte. Rend sa largeur.
    fn touche(&mut self, g: &mut Toile, x: f32, y: f32, texte: &str, geste: Geste, principal: bool) -> f32 {
        let p = T_FORT.centre();
        let z = r(x, y, g.largeur(texte, p) + 36.0, 38.0);
        self.touche_dans(g, z, texte, geste, principal);
        z.w
    }
    fn touche_dans(&mut self, g: &mut Toile, z: R, texte: &str, geste: Geste, principal: bool) {
        let c = &self.teintes;
        let (fond, encre) = if principal { (c.pastille, c.sur_pastille) } else { (c.touche, c.texte) };
        g.plein(z, z.h / 2.0, fond);
        if self.dessus(z) {
            g.plein(z, z.h / 2.0, if principal { encre.a(0.10) } else { c.survol });
        }
        g.texte(texte, z, T_FORT.centre(), encre);
        self.anneau(g, z, z.h / 2.0, &geste);
        self.zone(z, geste, "");
    }
    /// Un choix parmi d'autres. Rend sa largeur.
    fn puce(&mut self, g: &mut Toile, x: f32, y: f32, texte: &str, geste: Geste, choisi: bool) -> f32 {
        let p = police(13.0, 500).centre();
        let z = r(x, y, g.largeur(texte, p) + 26.0, 32.0);
        let c = &self.teintes;
        g.plein(z, 16.0, if choisi { c.pastille } else { c.touche });
        if !choisi && self.dessus(z) {
            g.plein(z, 16.0, c.survol);
        }
        g.texte(texte, z, p, if choisi { c.sur_pastille } else { c.texte });
        self.anneau(g, z, 16.0, &geste);
        self.zone(z, geste, "");
        z.w
    }
    fn interrupteur(&mut self, g: &mut Toile, z: R, oui: bool, geste: Geste) {
        let c = &self.teintes;
        g.plein(z, z.h / 2.0, if oui { c.accent } else { c.creux });
        let d = z.h - 6.0;
        let x = if oui { z.droite() - d - 3.0 } else { z.x + 3.0 };
        g.plein(r(x, z.y + 3.0, d, d), d / 2.0, if oui && c.sombre { rvb(0x0d0f14) } else { C::BLANC });
        self.anneau(g, z, z.h / 2.0, &geste);
        self.zone(z.dedans(-6.0), geste, "");
    }
    fn reglette(&mut self, g: &mut Toile, z: R, part: f32, geste: Geste, aide: &'static str) {
        let tient = self.tenu.as_ref().is_some_and(|t| t.0 == geste);
        let part = if tient && geste == Geste::Position { ((self.souris.0 - z.x) / z.w).clamp(0.0, 1.0) } else { part.clamp(0.0, 1.0) };
        let piste = r(z.x, z.y + z.h / 2.0 - 2.5, z.w, 5.0);
        let sur = tient || self.dessus(z);
        g.plein(piste, 2.5, self.teintes.creux);
        g.plein(r(piste.x, piste.y, piste.w * part, piste.h), 2.5, if sur { self.teintes.accent } else { self.teintes.texte });
        if sur {
            g.plein(r(piste.x + piste.w * part - 7.0, z.y + z.h / 2.0 - 7.0, 14.0, 14.0), 7.0, self.teintes.texte);
        }
        self.anneau(g, z, 6.0, &geste);
        self.zone(z, geste, aide);
    }
    fn pochette(&mut self, g: &mut Toile, z: R, uri: &Mot, rayon: f32) {
        if !g.visible(z) {
            return;
        }
        let rayon = coins(uri, z.w, rayon);
        match self.image(uri, z.w) {
            Some(i) => g.image(&i, z, rayon),
            None => {
                g.plein(z, rayon, self.teintes.touche);
                g.picto(P_NOTE, z, (z.w * 0.36).min(60.0), self.teintes.discret);
            }
        }
    }
    /// « Ouvrir dans Spotify », ou juste « Spotify » s'il n'y a pas la place : d'où vient ce titre, et le chemin pour y aller.
    fn vers_spotify(&mut self, g: &mut Toile, z: R, uri: &Mot, milieu: bool) {
        if !de_spotify(uri) {
            return;
        }
        let long = t("Ouvrir dans Spotify");
        let lien = page_spotify(uri).is_some();
        let s = if lien && g.largeur(long, T_PETIT) <= z.w { long } else { "Spotify" };
        let l = g.largeur(s, T_PETIT) + 2.0;
        let k = r(if milieu { z.x + (z.w - l) / 2.0 } else { z.x }, z.y, l, z.h);
        let sur = lien && self.dessus(k);
        g.texte(s, k, T_PETIT, if sur { self.teintes.texte } else { self.teintes.accent });
        if lien {
            let geste = Geste::DansSpotify(uri.clone());
            self.anneau(g, k, 4.0, &geste);
            self.zone(k, geste, if s == long { "" } else { long });
        }
    }
    /// Le titre d'une partie, et « Spotify » au bout quand ce qu'elle montre vient de là.
    fn partie(&self, g: &mut Toile, d: R, y: f32, nom: &str, spotify: bool) {
        g.texte(nom, r(d.x, y, d.w - 70.0, 30.0), T_TITRE, self.teintes.texte);
        if spotify {
            g.texte("Spotify", r(d.droite() - 70.0, y, 68.0, 30.0), T_PETIT.droite(), self.teintes.discret);
        }
    }
    /// La barre de défilement, seulement s'il y a de quoi défiler. `z` : ce qui défile.
    fn ascenseur(&mut self, g: &mut Toile, z: R, geste: Geste) {
        let (d, max) = if geste == Geste::Defiler { (self.defile, self.defile_max) } else { (self.defile_panneau, self.defile_panneau_max) };
        if max <= 0.0 {
            return;
        }
        let rail = r(z.droite() - 9.0, z.y + 8.0, 5.0, z.h - 16.0);
        let h = (rail.h * z.h / (z.h + max)).max(36.0);
        let sur = self.dessus(r(rail.x - 5.0, rail.y, 14.0, rail.h)) || self.tenu.as_ref().is_some_and(|t| t.0 == geste);
        g.plein(r(rail.x, rail.y + (rail.h - h) * d / max, rail.w, h), 2.5, self.teintes.texte.a(if sur { 0.55 } else { 0.28 }));
        self.zone(r(rail.x - 4.0, rail.y, 12.0, rail.h), geste, "");
    }
    /// Garde le défilement dans ses limites, maintenant qu'on connaît la hauteur de la page.
    fn borner(&mut self, geste: Geste, contenu: f32, vue: f32) {
        let max = (contenu - vue).max(0.0);
        let (d, m) = if geste == Geste::Defiler { (&mut self.defile, &mut self.defile_max) } else { (&mut self.defile_panneau, &mut self.defile_panneau_max) };
        *m = max;
        if *d > max {
            *d = max;
            self.tout();
        }
    }

    // ------------------------------------------------------- La fenêtre normale ------
    fn normale(&mut self, g: &mut Toile) {
        let (w, h) = self.taille;
        if self.page == Page::Connexion {
            self.connexion(g, r(0.0, HAUT, w, h - HAUT));
            return self.bandeau(g, false);
        }
        let large = w >= 940.0;
        let rail = r(M, HAUT, if large { 230.0 } else { 64.0 }, h - HAUT - BAS - M);
        self.rail(g, rail, large);
        let mut page = r(rail.droite() + M, HAUT, w - rail.droite() - 2.0 * M, rail.h);
        if let Some(p) = self.panneau {
            let x = self.x_panneau();
            let z = r(x, HAUT, w - x - M, rail.h);
            page.w = x - M - page.x;
            self.verre(g, z, 18.0);
            g.decouper(z.dedans(1.0));
            match p {
                Panneau::File => self.panneau_file(g, z),
                Panneau::Paroles => self.paroles(g, z, false),
            }
            g.rendre();
        }
        self.verre(g, page, 18.0);
        g.decouper(page.dedans(1.0));
        let avant = self.zones.len();
        match self.page.clone() {
            Page::Accueil => self.accueil(g, page),
            Page::Modules => self.modules(g, page),
            Page::Egaliseur => self.egaliseur(g, page),
            Page::Soloist => self.soloist(g, page),
            _ => self.liste(g, page),
        }
        g.rendre();
        // Rien n'est cliquable hors de la page, même à moitié caché.
        for z in &mut self.zones[avant..] {
            z.r = z.r.croise(&page);
        }
        self.zones.retain(|z| !z.r.vide());
        self.ascenseur(g, page, Geste::Defiler);
        self.lecteur(g, r(M, h - BAS, w - 2.0 * M, BAS - M));
        self.bandeau(g, true);
    }
    fn bandeau(&mut self, g: &mut Toile, recherche: bool) {
        let w = self.taille.0;
        for (i, (p, geste, aide)) in [('\u{E8BB}', Geste::Fermer, "Fermer"), (if self.grande { '\u{E923}' } else { '\u{E922}' }, Geste::Agrandir, "Agrandir"), ('\u{E921}', Geste::Reduire, "Réduire")].into_iter().enumerate() {
            let z = r(w - 46.0 * (i as f32 + 1.0), 0.0, 46.0, 34.0);
            let sur = self.dessus(z);
            if sur {
                g.plein(z, 0.0, if i == 0 { rvb(0xc42b1c) } else { self.teintes.creux });
            }
            g.picto(p, z, 10.0, if sur && i == 0 { C::BLANC } else { self.teintes.texte });
            self.zone(z, geste, match aide { "Fermer" => t("Fermer"), "Agrandir" => t("Agrandir"), _ => t("Réduire") });
        }
        if !recherche {
            return g.texte(t("Musique"), r(18.0, 0.0, 200.0, 40.0), T_FORT, self.teintes.texte);
        }
        if !self.avant.is_empty() {
            self.rond(g, r(14.0, 7.0, 34.0, 34.0), P_RETOUR, 14.0, Geste::Retour, false, t("Retour"));
        } else {
            g.picto(P_NOTE, r(14.0, 7.0, 34.0, 34.0), 17.0, self.teintes.texte);
        }
        let l = (w * 0.38).clamp(240.0, 460.0);
        let z = r(((w - l) / 2.0).max(60.0), 6.0, l.min(w - 210.0), 36.0);
        let ecrit = self.focus == Some(Geste::Champ);
        g.plein(z, 18.0, self.teintes.touche);
        if ecrit {
            g.bord(z, 18.0, 1.5, self.teintes.accent, self.teintes.accent);
        }
        g.picto(P_LOUPE, r(z.x + 6.0, z.y, 32.0, z.h), 14.0, self.teintes.texte);
        let zt = r(z.x + 40.0, z.y, z.w - 80.0, z.h);
        let large = if self.champ.is_empty() { 0.0 } else { g.largeur(&self.champ, T_CORPS) };
        if self.champ.is_empty() {
            g.texte(t("Rechercher (Ctrl+K)"), zt, T_CORPS, self.teintes.discret);
        } else {
            // Un texte plus long que le champ montre sa fin, là où on écrit.
            let recul = (large - zt.w + 4.0).max(0.0);
            g.decouper(zt);
            if ecrit && self.champ_tout {
                g.plein(r(zt.x, zt.y + 8.0, large.min(zt.w), 20.0), 3.0, self.teintes.accent.a(0.35));
            }
            g.texte(&self.champ, r(zt.x - recul, zt.y, large + 20.0, zt.h), T_CORPS, self.teintes.texte);
            g.rendre();
        }
        if ecrit && !self.champ_tout {
            g.plein(r(zt.x + large.min(zt.w - 4.0) + 1.0, z.y + 9.0, 1.5, 18.0), 0.0, self.teintes.texte);
        }
        self.zone(z, Geste::Champ, "");
        if !self.champ.is_empty() {
            self.rond(g, r(z.droite() - 33.0, z.y + 4.0, 28.0, 28.0), P_FERMER, 11.0, Geste::Effacer, false, t("Effacer"));
        }
    }
    fn rail(&mut self, g: &mut Toile, z: R, large: bool) {
        self.verre(g, z, 18.0);
        g.decouper(z.dedans(1.0));
        let mut y = z.y + 10.0;
        let mut v = vec![(P_ACCUEIL, t("Accueil"), Geste::Aller(Page::Accueil), self.page == Page::Accueil)];
        if self.a_une_source() {
            let a = self.aimes();
            v.push((P_COEUR, t("Titres aimés"), Geste::Aller(Page::Liste(a.clone())), self.page == Page::Liste(a)));
        }
        v.push((P_DOSSIER, t("Fichiers de ce PC"), Geste::Aller(Page::Fichiers), self.page == Page::Fichiers));
        v.push((P_MODULES, t("Modules et thèmes"), Geste::Aller(Page::Modules), matches!(self.page, Page::Modules | Page::Egaliseur | Page::Soloist)));
        for (p, nom, geste, ici) in v {
            let l = r(z.x + 8.0, y, z.w - 16.0, 40.0);
            if ici {
                g.plein(l, 12.0, self.teintes.touche);
            } else if self.dessus(l) {
                g.plein(l, 12.0, self.teintes.survol);
            }
            g.picto(p, r(l.x + if large { 4.0 } else { (l.w - 40.0) / 2.0 }, l.y, 40.0, l.h), 16.0, if ici { self.teintes.accent } else { self.teintes.texte });
            if large {
                g.texte(nom, r(l.x + 48.0, l.y, l.w - 54.0, l.h), if ici { T_FORT } else { T_CORPS }, self.teintes.texte);
            }
            self.anneau(g, l, 12.0, &geste);
            self.zone(l, geste, if large { "" } else { nom });
            y += 42.0;
        }
        if !self.playlists.is_empty() {
            y += 8.0;
            if large {
                g.texte(t("Playlists"), r(z.x + 20.0, y, z.w - 30.0, 24.0), police(12.5, 600), self.teintes.discret);
                if !self.demo {
                    g.texte("Spotify", r(z.droite() - 90.0, y, 74.0, 24.0), T_PETIT.droite(), self.teintes.discret);
                }
                y += 28.0;
            }
            let v = std::mem::take(&mut self.playlists);
            for c in v.iter().take_while(|_| y + 48.0 < z.bas()).collect::<Vec<_>>() {
                let l = r(z.x + 8.0, y, z.w - 16.0, 48.0);
                let geste = Geste::Aller(Page::Liste(c.uri.clone()));
                if self.page == Page::Liste(c.uri.clone()) {
                    g.plein(l, 12.0, self.teintes.touche);
                } else if self.dessus(l) {
                    g.plein(l, 12.0, self.teintes.survol);
                }
                self.pochette(g, r(l.x + if large { 6.0 } else { (l.w - 36.0) / 2.0 }, l.y + 6.0, 36.0, 36.0), &c.pochette, 8.0);
                if large {
                    g.texte(&c.nom, r(l.x + 52.0, l.y, l.w - 58.0, l.h), T_CORPS, self.teintes.texte);
                }
                self.anneau(g, l, 12.0, &geste);
                self.zone(l, geste, "");
                y += 50.0;
            }
            self.playlists = v;
        }
        g.rendre();
    }
    fn lecteur(&mut self, g: &mut Toile, z: R) {
        self.verre(g, z, 20.0);
        let titre = self.file.actuel().cloned();
        let cote = ((z.w - 420.0) / 2.0).clamp(170.0, 320.0);
        if let Some(x) = &titre {
            self.pochette(g, r(z.x + 12.0, z.y + 12.0, 58.0, 58.0), &x.pochette, 12.0);
            let zt = r(z.x + 82.0, z.y + if de_spotify(&x.uri) { 8.0 } else { 17.0 }, cote - 86.0, 24.0);
            g.texte(&x.nom, zt, T_FORT, self.teintes.texte);
            g.texte(&x.artistes, r(zt.x, zt.y + 23.0, zt.w, 20.0), T_PETIT, self.teintes.discret);
            if !x.album_uri.is_empty() {
                self.zone(r(z.x + 12.0, z.y + 12.0, cote - 16.0, 58.0), Geste::Aller(Page::Liste(x.album_uri.clone())), t("Voir l'album"));
            }
            self.vers_spotify(g, r(zt.x, zt.y + 44.0, zt.w, 20.0), &x.uri, false);
        } else {
            g.texte(t("Rien ne joue"), r(z.x + 24.0, z.y, cote, z.h), T_CORPS, self.teintes.discret);
        }
        let cx = z.x + z.w / 2.0;
        self.commandes(g, cx, z.y + 28.0, 1.0);
        let l = (z.w - 2.0 * cote - 20.0).clamp(220.0, 560.0);
        self.progres(g, r(cx - l / 2.0, z.y + 53.0, l, 20.0));
        // À droite : la minuterie, la file, les paroles, les autres formes et le volume.
        let serre = z.w < 860.0;
        let mut x = z.droite() - 14.0;
        let y = z.y + z.h / 2.0;
        if !serre {
            self.reglette(g, r(x - 86.0, y - 12.0, 86.0, 24.0), self.reglages.volume, Geste::Volume, t("Volume"));
            x -= 94.0;
        }
        let muet = self.reglages.volume <= 0.0;
        let mut v = vec![(if muet { P_MUET } else { P_SON }, Geste::Muet, false, t("Couper ou remettre le son")), (P_MINI, Geste::Forme(Forme::Mini), false, t("Petit lecteur"))];
        if self.reglages.allume(Module::Cinema) && !serre {
            v.push((P_ECRAN, Geste::Forme(Forme::Cinema), false, t("Mode cinéma (F11)")));
        }
        v.push((P_FILE, Geste::Montrer(Panneau::File), self.panneau == Some(Panneau::File), t("À suivre")));
        if self.reglages.allume(Module::Paroles) {
            v.push((P_PAROLES, Geste::Montrer(Panneau::Paroles), self.panneau == Some(Panneau::Paroles), t("Paroles")));
        }
        if !serre {
            v.push((P_LUNE, Geste::MenuSommeil, self.sommeil != Sommeil::Jamais, t("Minuterie")));
        }
        for (p, geste, choisi, aide) in v {
            x -= 33.0;
            self.rond(g, r(x, y - 16.0, 32.0, 32.0), p, 15.0, geste, choisi, aide);
        }
    }
    /// Hasard, précédent, lecture, suivant, répéter : centrés sur `cx`, `cy`.
    fn commandes(&mut self, g: &mut Toile, cx: f32, cy: f32, k: f32) {
        let b = |x: f32, c: f32| r(cx + x * k - c * k / 2.0, cy - c * k / 2.0, c * k, c * k);
        self.rond(g, b(-88.0, 32.0), P_HASARD, 14.0 * k, Geste::Hasard, self.file.hasard, t("Au hasard"));
        self.rond(g, b(-46.0, 34.0), P_AVANT, 15.0 * k, Geste::Precedent, false, t("Précédent"));
        let z = b(0.0, 40.0);
        let c = &self.teintes;
        g.plein(z, z.h / 2.0, c.pastille);
        if self.dessus(z) {
            g.plein(z, z.h / 2.0, c.sur_pastille.a(0.10));
        }
        g.picto(if matches!(self.etat, Etat::Joue | Etat::Charge) { P_PAUSE } else { P_LIRE }, z, 16.0 * k, c.sur_pastille);
        self.anneau(g, z, z.h / 2.0, &Geste::Lire);
        self.zone(z, Geste::Lire, t("Lecture ou pause (Espace)"));
        self.rond(g, b(46.0, 34.0), P_APRES, 15.0 * k, Geste::Suivant, false, t("Suivant"));
        self.rond(g, b(88.0, 32.0), if self.file.repeter == Repeter::Un { P_UN } else { P_TOUT }, 14.0 * k, Geste::Repeter, self.file.repeter != Repeter::Non, t("Répéter"));
    }
    fn progres(&mut self, g: &mut Toile, z: R) {
        self.z_progres = z;
        let (p, d) = (self.position(), self.duree());
        let p = match &self.tenu {
            Some((Geste::Position, z)) => ((self.souris.0 - z.x) / z.w).clamp(0.0, 1.0) * d as f32,
            _ => p as f32,
        };
        g.texte(&duree(p as u32), r(z.x, z.y, 44.0, z.h), T_PETIT.droite(), self.teintes.discret);
        if d > 0 {
            g.texte(&duree(d), r(z.droite() - 44.0, z.y, 44.0, z.h), T_PETIT, self.teintes.discret);
        }
        self.reglette(g, r(z.x + 54.0, z.y, z.w - 108.0, z.h), if d > 0 { p / d as f32 } else { 0.0 }, Geste::Position, "");
    }

    // ------------------------------------------------------------ Les pages ------
    fn connexion(&mut self, g: &mut Toile, z: R) {
        let w = (z.w - 60.0).min(620.0);
        let avis = [
            t("Ce n'est pas une application officielle de Spotify : il pourrait bloquer un jour ce genre de lecteur."),
            t("Pour Spotify, il faut un compte Premium. Les fichiers de ton PC n'en ont pas besoin."),
            t("La connexion se fait dans ton navigateur, sur le site de Spotify : ton mot de passe n'est jamais vu ici. Seul un jeton reste sur ce PC, chiffré pour ta session Windows."),
        ];
        let hauteurs = avis.map(|a| g.hauteur(a, T_CORPS.plusieurs(), w - 92.0));
        let (etat, souci) = match &self.compte {
            Compte::Navigateur => (t("Termine la connexion dans ton navigateur, puis reviens ici.").to_string(), false),
            Compte::EnCours => (t("Connexion à Spotify...").to_string(), false),
            Compte::Souci(s) => (s.clone(), true),
            _ => (String::new(), false),
        };
        let h_etat = if etat.is_empty() { 0.0 } else { g.hauteur(&etat, T_CORPS.plusieurs(), w - 56.0) };
        let h = 200.0 + hauteurs.iter().map(|h| h + 12.0).sum::<f32>() + h_etat.max(40.0);
        let c = r(z.x + (z.w - w) / 2.0, z.y + ((z.h - h) / 2.0 - 16.0).max(0.0), w, h);
        self.verre(g, c, 24.0);
        let mut y = c.y + 26.0;
        g.texte(t("Ta musique, en tout léger"), r(c.x + 28.0, y, w - 56.0, 40.0), police(27.0, 700), self.teintes.texte);
        y += 42.0;
        g.texte(t("Un vrai programme Windows, sans navigateur caché derrière."), r(c.x + 28.0, y, w - 56.0, 24.0), T_CORPS, self.teintes.discret);
        y += 42.0;
        for (a, h) in avis.iter().zip(hauteurs) {
            g.plein(r(c.x + 32.0, y + 6.0, 7.0, 7.0), 3.5, self.teintes.accent);
            g.texte(a, r(c.x + 54.0, y, w - 90.0, h + 2.0), T_CORPS.plusieurs(), self.teintes.texte);
            y += h + 12.0;
        }
        y += 10.0;
        let attend = matches!(self.compte, Compte::Navigateur | Compte::EnCours);
        let mut x = c.x + 28.0;
        // La même place pour les deux : rien ne se déplace sous la souris quand on clique.
        let connecter = t("Se connecter à Spotify");
        let z = r(x, y, g.largeur(connecter, T_FORT.centre()) + 36.0, 38.0);
        if attend {
            self.touche_dans(g, z, t("Annuler"), Geste::Annuler, false);
        } else {
            self.touche_dans(g, z, connecter, Geste::Connecter, true);
        }
        x += z.w + 10.0;
        x += self.touche(g, x, y, t("Fichiers de ce PC"), Geste::Aller(Page::Fichiers), false) + 10.0;
        self.touche(g, x, y, t("Essayer sans compte"), Geste::Demo, false);
        self.phrase(g, &etat, c.x + 28.0, y + 54.0, w - 56.0, if souci { self.teintes.alerte } else { self.teintes.texte });
    }
    fn cartes(&mut self, g: &mut Toile, z: R, mut y: f32, v: &[Carte]) -> f32 {
        let n = ((z.w + 14.0) / (CARTE + 14.0)).floor().max(1.0);
        let l = (z.w + 14.0) / n - 14.0;
        let h = l + 58.0;
        for (i, c) in v.iter().enumerate() {
            let (col, rang) = (i as f32 % n, (i as f32 / n).floor());
            let k = r(z.x + col * (l + 14.0), y + rang * (h + 6.0), l, h);
            let geste = Geste::Aller(Page::Liste(c.uri.clone()));
            // Notée même si cette partie n'est pas à redessiner : on peut cliquer dessus.
            self.zone(k, geste.clone(), "");
            if !g.visible(k) {
                continue;
            }
            if self.dessus(k) {
                g.plein(k.dedans(-6.0), 18.0, self.teintes.survol);
            }
            let artiste = c.uri.contains(":artist");
            self.pochette(g, r(k.x, k.y, l, l), &c.pochette, if artiste { l / 2.0 } else { 14.0 });
            g.texte(&c.nom, r(k.x + 2.0, k.y + l + 6.0, l - 4.0, 24.0), T_FORT, self.teintes.texte);
            g.texte(&c.sous, r(k.x + 2.0, k.y + l + 28.0, l - 4.0, 20.0), T_PETIT, self.teintes.discret);
            self.anneau(g, k.dedans(-4.0), 16.0, &geste);
        }
        y += (v.len() as f32 / n).ceil() * (h + 6.0);
        y
    }
    fn accueil(&mut self, g: &mut Toile, z: R) {
        let d = r(z.x + 24.0, z.y, z.w - 48.0, z.h);
        let haut = z.y + 20.0 - self.defile;
        let mut y = haut;
        let bonjour = if (5..18).contains(&heure().0) { t("Bonjour") } else { t("Bonsoir") };
        g.texte(bonjour, r(d.x, y, d.w, 40.0), police(27.0, 700), self.teintes.texte);
        y += 54.0;
        if !crate::SPOTIFY && !self.demo {
            y += self.phrase(g, t("Choisis un dossier de musique sur ce PC."), d.x, y, d.w, self.teintes.discret) + 18.0;
            self.touche(g, d.x, y, t("Fichiers de ce PC"), Geste::Aller(Page::Fichiers), true);
            y += 60.0;
        } else if !self.a_une_source() {
            let s = t("Connecte-toi à Spotify, ou choisis un dossier de musique sur ce PC.");
            y += self.phrase(g, s, d.x, y, d.w, self.teintes.discret) + 18.0;
            let l = self.touche(g, d.x, y, t("Se connecter à Spotify"), Geste::Aller(Page::Connexion), true);
            self.touche(g, d.x + l + 10.0, y, t("Fichiers de ce PC"), Geste::Aller(Page::Fichiers), false);
            y += 60.0;
        }
        let dire = match &self.compte {
            Compte::Garde => {
                y += self.phrase(g, t("Spotify n'est pas encore contacté : la connexion reprend quand tu le demandes."), d.x, y, d.w, self.teintes.discret) + 18.0;
                self.touche(g, d.x, y, t("Reprendre avec Spotify"), Geste::Reprendre, true);
                y += 60.0;
                None
            }
            Compte::EnCours => Some((t("Connexion à Spotify...").to_string(), self.teintes.discret)),
            Compte::Navigateur => Some((t("Termine la connexion dans ton navigateur, puis reviens ici.").to_string(), self.teintes.texte)),
            Compte::Souci(s) => Some((s.clone(), self.teintes.alerte)),
            _ => None,
        };
        if let Some((s, c)) = dire {
            y += self.phrase(g, &s, d.x, y, d.w, c) + 28.0;
        }
        // Le moteur officiel : seulement quand il y a quelque chose à faire.
        if crate::SPOTIFY && self.reglages.officiel && self.reglages.compte && !self.demo {
            let page = Geste::Aller(Page::Soloist);
            let faire = match (self.bientot_finie(), &self.etape) {
                (_, Etape::Souci(Panne::Expire, s)) => Some((s.clone(), t("Prendre la nouvelle version"), Geste::Soloist(Pas::Prendre))),
                (Some(j), _) => Some((crate::soloist::fin_proche(j), t("Prendre la nouvelle version"), Geste::Soloist(Pas::Prendre))),
                (_, e) if !e.en_route() => Some((t("Pour écouter Spotify ici, il reste à mettre en route Soloist, son moteur officiel. Trois petites étapes.").to_string(), t("Mettre en route"), page)),
                _ => None,
            };
            if let Some((s, bouton, geste)) = faire {
                y += self.phrase(g, &s, d.x, y, d.w, self.teintes.texte) + 14.0;
                self.touche(g, d.x, y, bouton, geste, true);
                y += 62.0;
            }
        }
        let v = std::mem::take(&mut self.playlists);
        if !v.is_empty() {
            self.partie(g, d, y, t("Tes playlists"), !self.demo);
            y = self.cartes(g, d, y + 42.0, &v) + 14.0;
        } else if matches!(self.compte, Compte::Connecte(_)) {
            g.texte(t("Chargement..."), r(d.x, y, d.w, 24.0), T_CORPS, self.teintes.discret);
            y += 40.0;
        }
        self.playlists = v;
        if self.demo {
            g.texte(t("Albums"), r(d.x, y, d.w, 30.0), T_TITRE, self.teintes.texte);
            y = self.cartes(g, d, y + 42.0, &crate::demo::albums()) + 14.0;
        }
        self.borner(Geste::Defiler, y - haut + 30.0, z.h);
    }
    fn liste(&mut self, g: &mut Toile, z: R) {
        let d = r(z.x + 24.0, z.y, z.w - 48.0, z.h);
        let haut = z.y + 22.0 - self.defile;
        let mut y = haut;
        let Some(l) = self.liste_page() else {
            self.phrase(g, t("Écris le nom d'un titre, d'un artiste ou d'un album."), d.x, y, d.w, self.teintes.discret);
            return self.borner(Geste::Defiler, 0.0, z.h);
        };
        let recherche = l.genre == Genre::Recherche;
        if recherche {
            let spotify = l.titres.iter().map(|x| &x.uri).chain(l.cartes.iter().map(|c| &c.uri)).any(de_spotify);
            g.texte(&tf("Résultats pour « %1 »", &[&l.nom]), r(d.x, y, d.w - 76.0, 36.0), police(24.0, 700), self.teintes.texte);
            if spotify {
                g.texte("Spotify", r(d.droite() - 70.0, y, 68.0, 36.0), T_PETIT.droite(), self.teintes.discret);
            }
            y += 50.0;
        } else {
            y = self.entete(g, d, y, &l);
        }
        let dire = if !l.souci.is_empty() {
            Some((l.souci.clone(), self.teintes.alerte))
        } else if l.attend && l.titres.is_empty() {
            Some((t("Chargement...").to_string(), self.teintes.discret))
        } else if l.titres.is_empty() && l.cartes.is_empty() {
            Some((if recherche { t("Rien trouvé.") } else { t("Il n'y a aucun titre ici.") }.to_string(), self.teintes.discret))
        } else {
            None
        };
        if let Some((s, c)) = dire {
            y += self.phrase(g, &s, d.x, y, d.w, c) + 20.0;
        }
        // Les titres d'une recherche d'abord, en petit nombre, puis les albums et les artistes.
        let montres = if recherche && !l.cartes.is_empty() { l.titres.len().min(6) } else { l.titres.len() };
        let ici = self.file.actuel().map(|t| t.uri.clone()).filter(|_| self.file.source == *l.uri);
        let premier = (((z.y - y) / RANG).floor().max(0.0) as usize).min(montres);
        let dernier = ((((z.bas() - y) / RANG).ceil()).max(0.0) as usize).min(montres);
        for i in premier..dernier {
            self.rang(g, r(d.x - 8.0, y + i as f32 * RANG, d.w + 12.0, RANG), i, &l, ici.as_ref() == Some(&l.titres[i].uri));
        }
        self.demander_titres(&l, premier, dernier);
        y += montres as f32 * RANG;
        if !l.cartes.is_empty() {
            y += 20.0;
            g.texte(if recherche { t("Albums, artistes et playlists") } else { t("Albums") }, r(d.x, y, d.w, 30.0), T_TITRE, self.teintes.texte);
            y = self.cartes(g, d, y + 42.0, &l.cartes);
        }
        self.borner(Geste::Defiler, y - haut + 34.0, z.h);
    }
    fn entete(&mut self, g: &mut Toile, d: R, y: f32, l: &Liste) -> f32 {
        let c = if d.w < 520.0 || self.reglages.economie { 116.0 } else { 172.0 };
        let z = r(d.x, y, c, c);
        if g.visible(z.dedans(-30.0)) {
            match l.genre {
                Genre::Aimes | Genre::Fichiers => {
                    g.degrade(z, 20.0, self.teintes.accent.a(0.85), self.teintes.accent.a(0.35));
                    g.picto(if l.genre == Genre::Aimes { P_COEUR } else { P_DOSSIER }, z, c * 0.34, if self.teintes.sombre { rvb(0x0d0f14) } else { C::BLANC });
                }
                Genre::Artiste => self.pochette(g, z, &l.pochette, c / 2.0),
                // Une playlist sans image prend celle de son premier titre.
                _ => self.pochette(g, z, if l.pochette.is_empty() { l.titres.first().map_or(&l.pochette, |t| &t.pochette) } else { &l.pochette }, 20.0),
            }
        }
        let (x, w) = (z.droite() + 24.0, d.droite() - z.droite() - 24.0);
        let mut ty = z.y + (c - 146.0) / 2.0;
        g.texte(&l.nom, r(x, ty, w, 46.0), T_GRAND, self.teintes.texte);
        ty += 48.0;
        let mut infos: Vec<String> = vec![];
        if de_spotify(&l.uri) {
            infos.push("Spotify".into());
        }
        if !l.sous.is_empty() {
            infos.push(l.sous.to_string());
        }
        if !l.titres.is_empty() {
            infos.push(if l.titres.len() == 1 { t("1 titre").into() } else { tf("%1 titres", &[&l.titres.len()]) });
            let m = l.duree() / 60_000;
            if m > 0 && l.titres.iter().all(|t| t.duree > 0) {
                infos.push(if m >= 60 { tf("%1 h %2", &[&(m / 60), &format!("{:02}", m % 60)]) } else { tf("%1 min", &[&m]) });
            }
        }
        g.texte(&infos.join("  ·  "), r(x, ty, w, 24.0), T_CORPS, self.teintes.discret);
        ty += 40.0;
        let mut bx = x;
        if !l.titres.is_empty() {
            let en_cours = self.file.source == *l.uri && matches!(self.etat, Etat::Joue | Etat::Charge);
            bx += self.touche(g, bx, ty, if en_cours { t("Pause") } else { t("Lire") }, Geste::ToutJouer(false), true) + 10.0;
            bx += self.touche(g, bx, ty, t("Au hasard"), Geste::ToutJouer(true), false) + 10.0;
        }
        if l.genre == Genre::Fichiers {
            self.touche(g, bx, ty, t("Choisir un dossier"), Geste::ChoisirDossier, false);
        }
        if page_spotify(&l.uri).is_some() {
            let (s, geste) = (t("Ouvrir dans Spotify"), Geste::DansSpotify(l.uri.clone()));
            if bx + g.largeur(s, T_FORT) + 36.0 <= d.droite() {
                self.touche(g, bx, ty, s, geste, false);
            } else {
                // Pas la place : c'est le mot « Spotify », juste au-dessus, qui y mène.
                self.zone(r(x, ty - 40.0, g.largeur("Spotify", T_CORPS), 24.0), geste, s);
            }
        }
        z.bas() + 24.0
    }
    fn rang(&mut self, g: &mut Toile, z: R, i: usize, l: &Liste, ici: bool) {
        let x = &l.titres[i];
        let (sur, geste) = (self.dessus(z), Geste::Jouer(i));
        if sur || ici {
            g.plein(z.dedans(1.0), 12.0, if ici { self.teintes.touche } else { self.teintes.survol });
        }
        self.zone(z, geste.clone(), "");
        let gauche = r(z.x + 8.0, z.y + 7.0, 40.0, 40.0);
        if l.genre == Genre::Album {
            g.texte(&(i + 1).to_string(), gauche, T_CORPS.centre(), if ici { self.teintes.accent } else { self.teintes.discret });
        } else {
            self.pochette(g, gauche, &x.pochette, 9.0);
        }
        let large = z.w > 620.0 && l.genre != Genre::Album;
        let fin = z.droite() - 104.0;
        let w = if large { (fin - z.x - 60.0) * 0.56 } else { fin - z.x - 60.0 };
        let nom: &str = if x.nom.is_empty() { "..." } else { &x.nom };
        g.texte(nom, r(z.x + 60.0, z.y + 6.0, w - 12.0, 22.0), T_FORT, if ici { self.teintes.accent } else { self.teintes.texte });
        g.texte(&x.artistes, r(z.x + 60.0, z.y + 27.0, w - 12.0, 20.0), T_PETIT, self.teintes.discret);
        if large {
            g.texte(&x.album, r(z.x + 60.0 + w, z.y, fin - z.x - 60.0 - w - 10.0, z.h), T_PETIT, self.teintes.discret);
        }
        if sur {
            self.rond(g, r(z.droite() - 102.0, z.y + 12.0, 30.0, 30.0), P_PLUS, 13.0, Geste::Enfiler(i), false, t("Lire ensuite"));
            self.rond(g, r(z.droite() - 72.0, z.y + 12.0, 30.0, 30.0), P_POINTS, 13.0, Geste::MenuTitre(i), false, t("Plus"));
        }
        if x.duree > 0 {
            g.texte(&duree(x.duree), r(z.droite() - 66.0, z.y, 54.0, z.h), T_PETIT.droite(), self.teintes.discret);
        }
        self.anneau(g, z.dedans(1.0), 12.0, &geste);
    }

    // ----------------------------------------------------- Les modules et les thèmes ------
    fn modules(&mut self, g: &mut Toile, z: R) {
        let d = r(z.x + 24.0, z.y, z.w - 48.0, z.h);
        let haut = z.y + 20.0 - self.defile;
        let mut y = haut;
        g.texte(t("Modules et thèmes"), r(d.x, y, d.w, 40.0), police(27.0, 700), self.teintes.texte);
        y += 42.0;
        y += self.phrase(g, t("Tout est déjà dans le programme : rien n'est téléchargé. Un module éteint n'est pas chargé."), d.x, y, d.w, self.teintes.discret) + 20.0;
        y = self.choix(g, d, y, t("Économie de mémoire"), t("Petites pochettes, et beaucoup moins de choses gardées pour plus tard."), self.reglages.economie, Geste::Economie);
        for m in MODULES {
            let (nom, texte) = match m {
                Module::Paroles => (t("Paroles synchronisées"), t("Pour trouver les paroles, le site lrclib.net reçoit le titre (ou le nom du fichier, s'il n'a pas de titre), l'artiste, l'album et la durée. Rien ne part quand ce module est éteint, ou que les paroles ne sont pas affichées.")),
                Module::Touches => (t("Touches multimédia"), t("Les touches du clavier et le petit lecteur de Windows, à côté du volume.")),
                Module::Couleurs => (t("Couleurs de la pochette"), t("Le fond prend les couleurs du titre en cours. Les textes restent toujours lisibles.")),
                Module::Egaliseur => (t("Égaliseur"), t("Dix réglages, des basses aux aigus. Éteint, le son n'est pas touché.")),
                Module::Fondu => (t("Fondu entre les titres"), t("La fin d'un titre se mélange au début du suivant.")),
                Module::Cinema => (t("Mode cinéma"), t("Le titre en cours en plein écran : pochette, paroles ou horloge.")),
            };
            let oui = self.reglages.allume(m);
            y = self.choix(g, d, y, nom, texte, oui, Geste::Module(m));
            if !crate::SPOTIFY {
            } else if m == Module::Fondu {
                y += self.sans_spotify(g, d, y - 8.0, t("Spotify interdit de mélanger ses titres : le fondu ne sert qu'entre deux fichiers de ce PC, quel que soit le moteur.")) + 2.0;
            } else if m == Module::Egaliseur && self.reglages.officiel {
                y += self.sans_spotify(g, d, y - 8.0, t("Soloist joue lui-même les titres de Spotify : ce module ne peut pas y toucher.")) + 2.0;
            }
            if !oui {
                continue;
            }
            let mut x = d.x + 16.0;
            match m {
                Module::Egaliseur => {
                    self.puce(g, x, y - 6.0, t("Régler l'égaliseur"), Geste::Aller(Page::Egaliseur), false);
                    y += 40.0;
                }
                Module::Fondu => {
                    for s in [3u32, 6, 9, 12] {
                        x += self.puce(g, x, y - 6.0, &tf("%1 s", &[&s]), Geste::Fondu(s), self.reglages.fondu == s) + 8.0;
                    }
                    y += 40.0;
                }
                Module::Cinema => {
                    for (i, s) in [t("Pochette"), t("Paroles"), t("Horloge")].into_iter().enumerate() {
                        x += self.puce(g, x, y - 6.0, s, Geste::StyleCinema(i as u8), self.reglages.cinema == i as u8) + 8.0;
                    }
                    y += 40.0;
                }
                _ => {}
            }
        }
        y += 12.0;
        g.texte(t("Thèmes"), r(d.x, y, d.w, 30.0), T_TITRE, self.teintes.texte);
        y += 42.0;
        let n = (d.w / 150.0).floor().clamp(2.0, 6.0);
        let l = (d.w + 12.0) / n - 12.0;
        for (i, th) in THEMES.iter().enumerate() {
            let k = r(d.x + (i as f32 % n) * (l + 12.0), y + (i as f32 / n).floor() * 104.0, l, 62.0);
            g.degrade(k, 14.0, rvb(th.lueurs[1]), rvb(th.lueurs[3]));
            g.plein(r(k.x + 10.0, k.bas() - 22.0, 12.0, 12.0), 6.0, rvb(th.accent));
            let geste = Geste::Theme(i);
            if self.reglages.theme == i {
                g.bord(k.dedans(-3.0), 17.0, 2.0, self.teintes.texte, self.teintes.texte);
            } else if self.dessus(k) {
                g.bord(k.dedans(-3.0), 17.0, 1.5, self.teintes.discret, self.teintes.discret);
            }
            self.anneau(g, k, 14.0, &geste);
            g.texte(nom_theme(i), r(k.x, k.bas() + 6.0, l, 22.0), T_PETIT.centre(), self.teintes.texte);
            self.zone(k, geste, "");
        }
        y += (THEMES.len() as f32 / n).ceil() * 104.0 + 8.0;
        if !crate::SPOTIFY {
            // Une version d'avant a pu garder une connexion : elle doit pouvoir s'effacer.
            if crate::coffre::existe(&self.donnees) || self.jalons[1] {
                g.texte(t("Ancienne connexion à Spotify"), r(d.x, y, d.w, 30.0), T_TITRE, self.teintes.texte);
                y += 38.0;
                y += self.phrase(g, t("Cette version ne s'en sert plus. Une connexion d'avant est encore gardée, chiffrée, sur ce PC."), d.x, y, d.w, self.teintes.discret) + 14.0;
                self.touche(g, d.x, y, t("Effacer"), Geste::Deconnecter, false);
                y += 60.0;
            }
            return self.borner(Geste::Defiler, y - haut + 10.0, z.h);
        }
        g.texte(t("Compte Spotify"), r(d.x, y, d.w, 30.0), T_TITRE, self.teintes.texte);
        y += 38.0;
        if !self.demo {
            y = self.moteurs(g, d, y);
        }
        // Le jeton de la dernière fois peut être là sans qu'on soit connecté : il doit pouvoir s'effacer aussi.
        let connecte = matches!(self.compte, Compte::Connecte(_));
        if connecte && self.reglages.officiel {
            let s = if self.qualite_soloist.is_empty() { t("Soloist choisit lui-même la qualité du son.").to_string() } else { tf("Soloist choisit lui-même la qualité du son. En ce moment : %1.", &[&self.qualite_soloist]) };
            y += self.phrase(g, &s, d.x, y, d.w, self.teintes.discret) + 14.0;
        } else if connecte {
            let mut x = d.x;
            for (q, s) in [(96u32, t("Son léger")), (160, t("Son normal")), (320, t("Meilleur son"))] {
                x += self.puce(g, x, y, s, Geste::Qualite(q), self.reglages.qualite == q) + 8.0;
            }
            y += 48.0;
        } else {
            y += self.phrase(g, t("Pas connecté. Ce lecteur n'est pas une application officielle de Spotify, et demande un compte Premium."), d.x, y, d.w, self.teintes.discret) + 14.0;
        }
        if connecte || self.reglages.compte {
            y += self.phrase(g, if self.jalons[1] { t("Se déconnecter efface aussi le jeton gardé sur ce PC, et la clé de Soloist.") } else { t("Se déconnecter efface aussi le jeton gardé sur ce PC.") }, d.x, y, d.w, self.teintes.discret) + 14.0;
            let mut x = d.x;
            if self.compte == Compte::Garde {
                x += self.touche(g, x, y, t("Reprendre avec Spotify"), Geste::Reprendre, false) + 10.0;
            }
            self.touche(g, x, y, t("Se déconnecter"), Geste::Deconnecter, false);
        } else {
            self.touche(g, d.x, y, t("Se connecter à Spotify"), Geste::Aller(Page::Connexion), false);
        }
        y += 60.0;
        self.borner(Geste::Defiler, y - haut + 10.0, z.h);
    }
    /// Ce module ne peut rien sur Spotify quand Soloist le joue : grisé pour lui, actif pour les fichiers de ce PC.
    fn sans_spotify(&mut self, g: &mut Toile, d: R, y: f32, s: &str) -> f32 {
        let p = police(12.0, 600).centre();
        let mut x = d.x + 4.0;
        for (nom, oui) in [(t("Fichiers de ce PC"), true), ("Spotify", false)] {
            let l = g.largeur(nom, p) + 38.0;
            let z = r(x, y, l, 24.0);
            let c = if oui { self.teintes.texte } else { self.teintes.discret.a(0.75) };
            g.plein(z, 12.0, if oui { self.teintes.touche } else { self.teintes.survol });
            g.picto(if oui { P_COCHE } else { P_FERMER }, r(x + 7.0, y, 16.0, 24.0), 10.0, if oui { self.teintes.accent } else { c });
            g.texte(nom, r(x + 24.0, y, l - 32.0, 24.0), p, c);
            x += l + 6.0;
        }
        let h = g.hauteur(s, T_PETIT.plusieurs(), d.w - 90.0);
        g.texte(s, r(d.x + 4.0, y + 28.0, d.w - 90.0, h + 2.0), T_PETIT.plusieurs(), self.teintes.discret);
        h + 42.0
    }
    /// Qui joue les titres de Spotify.
    fn moteurs(&mut self, g: &mut Toile, d: R, mut y: f32) -> f32 {
        let officiel = self.reglages.officiel;
        g.texte(t("Qui joue le son de Spotify"), r(d.x, y, d.w, 24.0), T_FORT, self.teintes.texte);
        y += 30.0;
        let mut x = d.x;
        x += self.puce(g, x, y, t("Spotify Soloist (officiel), conseillé"), Geste::Moteur(true), officiel) + 8.0;
        if cfg!(feature = "spotify") {
            self.puce(g, x, y, "librespot", Geste::Moteur(false), !officiel);
        }
        y += 44.0;
        y += self.phrase(g, t("Soloist : le moteur de Spotify lui-même, à installer une fois. Il demande un compte Premium et une clé personnelle, gratuite."), d.x, y, d.w, if officiel { self.teintes.texte } else { self.teintes.discret }) + 6.0;
        if cfg!(feature = "spotify") {
            // Dit avant de choisir, pas après.
            y += self.phrase(g, t("librespot : un moteur non officiel, sans rien à installer. Spotify ne l'autorise pas, et peut le refuser ou le bloquer à tout moment."), d.x, y, d.w, if officiel { self.teintes.discret } else { self.teintes.texte }) + 6.0;
        }
        y += 8.0;
        if officiel {
            self.touche(g, d.x, y, if self.jalons[2] { t("Réglages de Soloist") } else { t("Mettre en route") }, Geste::Aller(Page::Soloist), !self.jalons[2]);
            y += 56.0;
        }
        y
    }
    /// La mise en route de Soloist, en trois étapes. La suivante à faire est la seule avec un bouton coloré.
    fn soloist(&mut self, g: &mut Toile, z: R) {
        let d = r(z.x + 24.0, z.y, z.w - 48.0, z.h);
        let haut = z.y + 20.0 - self.defile;
        let mut y = haut;
        g.texte("Spotify Soloist", r(d.x, y, d.w, 40.0), police(27.0, 700), self.teintes.texte);
        y += 42.0;
        let tout = self.jalons[2] && self.etape.en_route();
        let s = match &self.etape {
            Etape::Pret => t("Tout est prêt : Soloist joue les titres de Spotify."),
            _ if tout => t("Tout est prêt : Soloist s'ouvre tout seul au premier titre de Spotify, et se ferme avec le lecteur."),
            _ => t("Le moteur officiel de Spotify, à mettre en route une seule fois. Il faut un compte Premium. Spotify interdit de le livrer avec ce lecteur : c'est toi qui le prends chez eux."),
        };
        y += self.phrase(g, s, d.x, y, d.w, self.teintes.discret) + 16.0;
        if !self.souci_soloist.is_empty() {
            let s = self.souci_soloist.clone();
            y += self.phrase(g, &s, d.x, y, d.w, self.teintes.alerte) + 16.0;
        }
        let [la, cle, choisi] = self.jalons;
        let expire = matches!(self.etape, Etape::Souci(Panne::Expire, _));
        let charge = if let Etape::Telecharge(a, b) = self.etape { Some((a, b)) } else { None };

        // 1. Le programme.
        let texte = match (&self.version, la) {
            (Some(v), true) => match v.jours() {
                Some(j) if j > 0 => tf("Version %1. Spotify arrête chaque version au bout de 90 jours : il en reste %2 à celle-ci.", &[&v.nom, &j]),
                _ => tf("Version %1.", &[&v.nom]),
            },
            _ => t("Il est pris sur le site de Spotify, seulement quand tu cliques. Sa signature est vérifiée avant de l'ouvrir : s'il ne vient pas de Spotify, il est jeté.").into(),
        };
        y = self.etape(g, d, y, 1, t("Obtenir Soloist"), &texte, la && !expire, |a, g, x, y, w| {
            if let Some((fait, total)) = charge {
                let s = if total > 0 { tf("%1 Mo sur %2", &[&fait, &total]) } else { tf("%1 Mo", &[&fait]) };
                let l = a.touche(g, x, y, t("Annuler"), Geste::Soloist(Pas::Arreter), false) + 16.0;
                let piste = r(x + l, y + 25.0, (w - l).min(320.0), 5.0);
                g.texte(&s, r(piste.x, y, piste.w, 22.0), T_PETIT, a.teintes.discret);
                g.plein(piste, 2.5, a.teintes.creux);
                if total > 0 {
                    g.plein(r(piste.x, piste.y, piste.w * (fait as f32 / total as f32).min(1.0), piste.h), 2.5, a.teintes.accent);
                }
                return 38.0;
            }
            let v = [
                (if la { t("Prendre la nouvelle version") } else { t("Télécharger chez Spotify") }, Geste::Soloist(Pas::Prendre), !la || expire),
                (t("Page officielle"), Geste::Soloist(Pas::PageOfficielle), false),
                (t("Choisir le fichier téléchargé"), Geste::Soloist(Pas::Fichier), false),
            ];
            a.touches_de_suite(g, x, y, w, &v)
        });

        // 2. La clé.
        let texte = t("Crée-la sur le site de Spotify, copie-la, puis colle-la ici. Elle est donnée à Soloist et n'est pas gardée par ce lecteur. Ne la montre à personne.");
        y = self.etape(g, d, y, 2, t("Coller ta clé personnelle"), texte, cle, |a, g, x, y, w| {
            let l = w.min(440.0);
            let z = r(x, y, l, 38.0);
            let ecrit = a.focus == Some(Geste::Cle);
            g.plein(z, 19.0, a.teintes.touche);
            if ecrit {
                g.bord(z, 19.0, 1.5, a.teintes.accent, a.teintes.accent);
            }
            // Des points à la place, et jamais plus que le champ : même sa longueur ne se lit pas.
            let points = "•".repeat(a.cle.len().min(((l - 60.0) / 9.0) as usize));
            let zt = r(z.x + 18.0, z.y, l - 36.0, z.h);
            let bout = if points.is_empty() { 0.0 } else { g.largeur(&points, T_CORPS) };
            if points.is_empty() {
                g.texte(if cle { t("Une clé est déjà donnée. Colle ici pour la remplacer.") } else { t("Ta clé (Ctrl+V)") }, zt, T_CORPS, a.teintes.discret);
            } else {
                g.texte(&points, zt, T_CORPS, a.teintes.texte);
            }
            if ecrit {
                g.plein(r(zt.x + bout + 1.0, z.y + 10.0, 1.5, 18.0), 0.0, a.teintes.texte);
            }
            a.zone(z, Geste::Cle, "");
            let mut v = vec![(t("Coller"), Geste::Soloist(Pas::Coller), false), (t("Créer ma clé chez Spotify"), Geste::Soloist(Pas::PageCle), la && !cle && a.cle.is_empty())];
            if !a.cle.is_empty() {
                v.insert(0, (t("Valider"), Geste::Soloist(Pas::Valider), true));
            }
            // Sans le programme, il n'y a encore personne à qui la donner.
            if !la {
                v.retain(|v| v.1 == Geste::Soloist(Pas::PageCle));
            }
            48.0 + a.touches_de_suite(g, x, y + 48.0, w, &v)
        });

        // 3. L'appareil.
        let texte = t("Ouvre l'application Spotify sur ce PC, avec le même compte, et lance un titre. Clique sur l'icône des appareils, en bas à droite, puis sur « Opti Monor ». Si Windows demande d'autoriser le réseau privé, accepte.");
        let etat = match &self.etape {
            Etape::Demarre => t("Soloist s'ouvre..."),
            Etape::Jumelage => t("Soloist attend d'être choisi dans Spotify..."),
            _ => "",
        };
        y = self.etape(g, d, y, 3, t("Choisir « Opti Monor » dans Spotify"), texte, choisi, |a, g, x, y, w| {
            if !etat.is_empty() {
                g.texte(etat, r(x, y, w, 26.0), T_FORT, a.teintes.accent);
                return 28.0;
            }
            if !cle || choisi && a.etape.en_route() {
                return 0.0;
            }
            a.touche(g, x, y, t("Ouvrir Soloist"), Geste::Soloist(Pas::Demarrer), true);
            38.0
        });
        if cle {
            y += self.phrase(g, t("Cette clé et la connexion de Soloist restent sur ce PC, dans un dossier que seule ta session Windows peut ouvrir."), d.x, y, d.w, self.teintes.discret) + 12.0;
            self.touche(g, d.x, y, t("Effacer la clé et la connexion"), Geste::Soloist(Pas::Oublier), false);
            y += 54.0;
        }
        self.borner(Geste::Defiler, y - haut + 14.0, z.h);
    }
    /// Une étape dans son cadre de verre : son numéro (ou une coche), son titre, son texte, puis `dedans`, qui rend sa hauteur.
    #[allow(clippy::too_many_arguments)]
    fn etape(&mut self, g: &mut Toile, d: R, y: f32, n: u32, nom: &str, texte: &str, faite: bool, dedans: impl Fn(&mut Self, &mut Toile, f32, f32, f32) -> f32) -> f32 {
        let (x, w) = (d.x + 62.0, d.w - 82.0);
        let h = g.hauteur(texte, T_CORPS.plusieurs(), w);
        let bouton = y + 46.0 + h + 14.0;
        // Le cadre vient sous ce qu'il contient : mesuré d'abord, bien au-dessus de la fenêtre.
        let avant = self.zones.len();
        let l = dedans(self, g, x, -1e5, w);
        self.zones.truncate(avant);
        let ht = 46.0 + h + if l > 0.0 { 14.0 + l } else { 0.0 } + 18.0;
        self.verre(g, r(d.x, y, d.w, ht), 18.0);
        let rond = r(d.x + 18.0, y + 16.0, 30.0, 30.0);
        g.plein(rond, 15.0, if faite { self.teintes.accent } else { self.teintes.touche });
        if faite {
            g.picto(P_COCHE, rond, 14.0, if self.teintes.sombre { rvb(0x0d0f14) } else { C::BLANC });
        } else {
            g.texte(&n.to_string(), rond, T_FORT.centre(), self.teintes.texte);
        }
        g.texte(nom, r(x, y + 18.0, w, 26.0), police(16.0, 650), self.teintes.texte);
        g.texte(texte, r(x, y + 46.0, w, h + 2.0), T_CORPS.plusieurs(), self.teintes.discret);
        dedans(self, g, x, bouton, w);
        y + ht + 12.0
    }
    /// Des boutons côte à côte, à la ligne au besoin. Rend leur hauteur.
    fn touches_de_suite(&mut self, g: &mut Toile, x: f32, y: f32, w: f32, v: &[(&str, Geste, bool)]) -> f32 {
        let (mut bx, mut by) = (x, y);
        for (s, geste, principal) in v {
            if bx > x && bx + g.largeur(s, T_FORT) + 36.0 > x + w {
                (bx, by) = (x, by + 46.0);
            }
            bx += self.touche(g, bx, by, s, geste.clone(), *principal) + 10.0;
        }
        by - y + 38.0
    }
    fn choix(&mut self, g: &mut Toile, d: R, y: f32, nom: &str, texte: &str, oui: bool, geste: Geste) -> f32 {
        let w = d.w - 90.0;
        let h = g.hauteur(texte, T_PETIT.plusieurs(), w);
        let z = r(d.x - 8.0, y, d.w + 12.0, h + 38.0);
        if self.dessus(z) {
            g.plein(z, 14.0, self.teintes.survol);
        }
        self.zone(z, geste.clone(), "");
        g.texte(nom, r(d.x + 4.0, y + 7.0, w, 22.0), T_FORT, self.teintes.texte);
        g.texte(texte, r(d.x + 4.0, y + 29.0, w, h + 2.0), T_PETIT.plusieurs(), self.teintes.discret);
        self.interrupteur(g, r(d.droite() - 52.0, z.y + z.h / 2.0 - 12.0, 44.0, 24.0), oui, geste);
        z.bas() + 8.0
    }
    fn egaliseur(&mut self, g: &mut Toile, z: R) {
        let d = r(z.x + 24.0, z.y, z.w - 48.0, z.h);
        let haut = z.y + 20.0 - self.defile;
        let mut y = haut;
        let oui = self.reglages.allume(Module::Egaliseur);
        g.texte(t("Égaliseur"), r(d.x, y, d.w - 80.0, 40.0), police(27.0, 700), self.teintes.texte);
        self.interrupteur(g, r(d.droite() - 48.0, y + 9.0, 44.0, 24.0), oui, Geste::Module(Module::Egaliseur));
        y += 56.0;
        let mut x = d.x;
        for (i, (nom, b)) in FORMES.iter().enumerate() {
            let nom = nom_forme(nom);
            let l = g.largeur(nom, police(13.0, 500)) + 34.0;
            if x + l > d.droite() && x > d.x {
                (x, y) = (d.x, y + 40.0);
            }
            x += self.puce(g, x, y, nom, Geste::Egalisation(i), self.reglages.bandes == *b) + 8.0;
        }
        y += 54.0;
        let h = (z.h - (y - haut) - 90.0).clamp(150.0, 280.0);
        let l = d.w / BANDES.len() as f32;
        for (i, hz) in BANDES.iter().enumerate() {
            let (v, k) = (self.reglages.bandes[i], r(d.x + i as f32 * l, y + 26.0, l, h));
            let cx = k.x + l / 2.0;
            let ty = |v: f32| k.y + (12.0 - v) / 24.0 * k.h;
            g.texte(&format!("{v:+.0}").replace("+0", "0").replace("-0", "0"), r(k.x, y, l, 20.0), T_PETIT.centre(), self.teintes.discret);
            g.plein(r(cx - 2.5, k.y, 5.0, k.h), 2.5, self.teintes.creux);
            let (a, b) = (ty(v.max(0.0)), ty(v.min(0.0)));
            g.plein(r(cx - 2.5, a, 5.0, b - a), 2.5, self.teintes.accent);
            g.plein(r(cx - 8.0, ty(v) - 8.0, 16.0, 16.0), 8.0, self.teintes.texte);
            let nom = if *hz >= 1000.0 { format!("{:.0}k", hz / 1000.0) } else { format!("{hz:.0}") };
            g.texte(&nom, r(k.x, k.bas() + 10.0, l, 20.0), T_PETIT.centre(), self.teintes.discret);
            self.anneau(g, r(cx - 12.0, k.y - 4.0, 24.0, k.h + 8.0), 12.0, &Geste::Bande(i));
            self.zone(k, Geste::Bande(i), "");
        }
        y += h + 64.0;
        if !oui {
            y += self.phrase(g, t("L'égaliseur est éteint : le son n'est pas touché."), d.x, y, d.w, self.teintes.discret) + 10.0;
        }
        if crate::SPOTIFY && self.reglages.officiel {
            y += self.sans_spotify(g, d, y, t("Soloist joue lui-même les titres de Spotify : ce module ne peut pas y toucher.")) + 6.0;
        }
        self.borner(Geste::Defiler, y - haut + 10.0, z.h);
    }

    // ----------------------------------------------------- La suite et les paroles ------
    fn panneau_file(&mut self, g: &mut Toile, z: R) {
        let d = r(z.x + 18.0, z.y, z.w - 36.0, z.h);
        let haut = z.y + 16.0 - self.defile_panneau;
        let mut y = haut;
        let avant = self.zones.len();
        g.texte(t("À suivre"), r(d.x, y, d.w, 30.0), T_TITRE, self.teintes.texte);
        y += 42.0;
        let ajoutes: Vec<Titre> = self.file.ajoutes().iter().cloned().collect();
        if !ajoutes.is_empty() {
            g.texte(t("Ajoutés par toi"), r(d.x, y, d.w - 70.0, 24.0), police(12.5, 600), self.teintes.discret);
            let v = r(d.droite() - 64.0, y - 4.0, 70.0, 30.0);
            self.puce(g, v.x, v.y, t("Vider"), Geste::ViderFile, false);
            y += 32.0;
            for (i, x) in ajoutes.iter().enumerate() {
                self.petit_rang(g, r(d.x - 8.0, y, d.w + 16.0, 50.0), x, None, Some(i));
                y += 50.0;
            }
            y += 12.0;
        }
        let suite: Vec<(usize, Titre)> = self.file.suite(60).map(|(i, t)| (i, t.clone())).collect();
        if !suite.is_empty() {
            g.texte(&tf("Suite de : %1", &[&self.file.nom_source]), r(d.x, y, d.w, 24.0), police(12.5, 600), self.teintes.discret);
            y += 30.0;
            for (i, x) in &suite {
                self.petit_rang(g, r(d.x - 8.0, y, d.w + 16.0, 50.0), x, Some(*i), None);
                y += 50.0;
            }
        } else if ajoutes.is_empty() {
            g.texte(t("Rien pour l'instant. Le + d'un titre le met ici."), r(d.x, y, d.w, 60.0), T_CORPS.plusieurs(), self.teintes.discret);
        }
        for z2 in &mut self.zones[avant..] {
            z2.r = z2.r.croise(&z);
        }
        self.zones.retain(|z| !z.r.vide());
        self.borner(Geste::DefilerPanneau, y - haut + 24.0, z.h);
        self.ascenseur(g, z, Geste::DefilerPanneau);
    }
    fn petit_rang(&mut self, g: &mut Toile, z: R, x: &Titre, sauter: Option<usize>, retirer: Option<usize>) {
        // Cliquable même si cette partie n'est pas à redessiner.
        if let Some(i) = sauter {
            self.zone(z, Geste::Sauter(i), "");
        }
        let croix = r(z.droite() - 36.0, z.y + 10.0, 30.0, 30.0);
        if !g.visible(z) {
            if let Some(i) = retirer {
                self.zone(croix, Geste::Retirer(i), t("Retirer"));
            }
            return;
        }
        let sur = self.dessus(z);
        if sur {
            g.plein(z, 12.0, self.teintes.survol);
        }
        self.pochette(g, r(z.x + 8.0, z.y + 5.0, 40.0, 40.0), &x.pochette, 9.0);
        let w = z.w - 68.0 - if retirer.is_some() { 30.0 } else { 0.0 };
        g.texte(if x.nom.is_empty() { "..." } else { &x.nom }, r(z.x + 58.0, z.y + 4.0, w, 22.0), T_CORPS, self.teintes.texte);
        let artistes = if de_spotify(&x.uri) { format!("Spotify  ·  {}", x.artistes) } else { x.artistes.to_string() };
        g.texte(artistes.trim_end_matches("  ·  "), r(z.x + 58.0, z.y + 25.0, w, 20.0), T_PETIT, self.teintes.discret);
        if let Some(i) = retirer {
            self.rond(g, croix, P_FERMER, 11.0, Geste::Retirer(i), false, t("Retirer"));
        }
    }
    /// Les paroles : la phrase en cours au milieu, les autres autour.
    fn paroles(&mut self, g: &mut Toile, z: R, grandes: bool) {
        let (taille, marge) = if grandes { ((z.h / 19.0).clamp(26.0, 56.0), z.w * 0.12) } else { (19.0, 20.0) };
        let p = Police { plusieurs: true, ..police(taille, 650) };
        let d = r(z.x + marge, z.y, z.w - 2.0 * marge, z.h);
        let milieu = r(d.x, z.y, d.w, z.h);
        // Les autres phrases s'effacent un peu devant celle qui se chante.
        let loin = self.teintes.discret.vers(self.teintes.flottant, 0.42);
        let calme = |g: &mut Toile, s: &str, c: C| g.texte(s, milieu, T_CORPS.centre(), c);
        if self.file.vide() {
            return calme(g, t("Rien ne joue"), self.teintes.discret);
        }
        let Some((_, x)) = self.paroles.take() else { return calme(g, t("Recherche des paroles..."), self.teintes.discret) };
        let uri = self.file.actuel().map(|t| t.uri.clone()).unwrap_or_default();
        match &x {
            Err(s) => calme(g, s, self.teintes.discret),
            Ok(Paroles::Instrumental) => calme(g, t("Un morceau sans paroles."), self.teintes.discret),
            Ok(Paroles::Simples(v)) => {
                let geste = if grandes { Geste::Defiler } else { Geste::DefilerPanneau };
                let haut = z.y + 24.0 - if grandes { self.defile } else { self.defile_panneau };
                let mut y = haut;
                for l in v {
                    let h = g.hauteur(l, p, d.w).max(taille);
                    g.texte(l, r(d.x, y, d.w, h + 2.0), p, self.teintes.texte);
                    y += h + 6.0;
                }
                self.borner(geste, y - haut + 40.0, z.h);
            }
            Ok(Paroles::Calees(v)) => {
                let n = en_cours(v, self.position());
                let i = n.unwrap_or(0);
                let saut = taille * 0.7;
                let h_ici = g.hauteur(&v[i].texte, p, d.w);
                let y0 = z.y + z.h * 0.42 - h_ici / 2.0;
                let note = |s: &str| if s.is_empty() { "♪".to_string() } else { s.to_string() };
                g.texte(&note(&v[i].texte), r(d.x, y0, d.w, h_ici + 4.0), p, if n.is_some() { self.teintes.texte } else { loin });
                let mut y = y0 + h_ici + saut;
                for l in v[i + 1..].iter().take_while(|_| true) {
                    if y > z.bas() {
                        break;
                    }
                    let h = g.hauteur(&l.texte, p, d.w);
                    g.texte(&note(&l.texte), r(d.x, y, d.w, h + 4.0), p, loin);
                    y += h + saut;
                }
                let mut y = y0 - saut;
                for l in v[..i].iter().rev() {
                    if y < z.y {
                        break;
                    }
                    let h = g.hauteur(&l.texte, p, d.w);
                    g.texte(&note(&l.texte), r(d.x, y - h, d.w, h + 4.0), p, loin);
                    y -= h + saut;
                }
            }
        }
        self.paroles = Some((uri, x));
    }

    // --------------------------------------------------------- Les autres formes ------
    fn mini(&mut self, g: &mut Toile) {
        let (w, h) = self.taille;
        let z = r(0.0, 0.0, w, h);
        self.verre(g, z, 0.0);
        let c = h - 24.0;
        if let Some(x) = self.file.actuel().cloned() {
            self.pochette(g, r(12.0, 12.0, c, c), &x.pochette, 14.0);
            g.texte(&x.nom, r(c + 26.0, 10.0, w - c - 100.0, 22.0), T_FORT, self.teintes.texte);
            // Pas la place pour l'avis entier : il attend dans le grand lecteur.
            let zl = r(c + 26.0, 30.0, w - c - 38.0, 20.0);
            if self.avis.is_some() {
                g.texte(t("Spotify attend une réponse : clique ici."), zl, T_PETIT, self.teintes.alerte);
                self.zone(zl, Geste::Forme(Forme::Mini), "");
            } else {
                g.texte(&x.artistes, r(zl.x, zl.y, w - c - 100.0, zl.h), T_PETIT, self.teintes.discret);
                let l = g.largeur("Spotify", T_PETIT) + 2.0;
                self.vers_spotify(g, r(w - 12.0 - l, 35.0, l, 18.0), &x.uri, false);
            }
        } else {
            g.texte(t("Rien ne joue"), r(24.0, 10.0, w - 100.0, 24.0), T_CORPS, self.teintes.discret);
        }
        self.rond(g, r(w - 68.0, 8.0, 28.0, 28.0), P_ECRAN, 12.0, Geste::Forme(Forme::Mini), false, t("Revenir au grand lecteur"));
        self.rond(g, r(w - 36.0, 8.0, 28.0, 28.0), '\u{E8BB}', 10.0, Geste::Fermer, false, t("Fermer"));
        let cx = c + 26.0 + (w - c - 38.0) / 2.0;
        self.commandes(g, cx, h - 46.0, 0.9);
        self.progres(g, r(c + 16.0, h - 25.0, w - c - 24.0, 18.0));
    }
    fn cinema(&mut self, g: &mut Toile) {
        let (w, h) = self.taille;
        let z = r(0.0, 0.0, w, h);
        let k = (h / 900.0).clamp(0.7, 2.2);
        let x = self.file.actuel().cloned().unwrap_or_default();
        let nom: &str = if x.nom.is_empty() { t("Rien ne joue") } else { &x.nom };
        let grand = police(44.0 * k, 700);
        let moyen = police(22.0 * k, 450);
        match self.reglages.cinema {
            0 => {
                let c = (h * 0.52).min(w * 0.42);
                let p = r((w - c) / 2.0, h * 0.09, c, c);
                g.ombre(p, coins(&x.pochette, c, 28.0), 46.0 * k, 0.34);
                self.pochette(g, p, &x.pochette, 28.0);
                g.texte(nom, r(w * 0.08, p.bas() + 34.0 * k, w * 0.84, 60.0 * k), grand.centre(), self.teintes.texte);
                g.texte(&x.artistes, r(w * 0.08, p.bas() + 92.0 * k, w * 0.84, 36.0 * k), moyen.centre(), self.teintes.discret);
                self.vers_spotify(g, r(w * 0.08, p.bas() + 128.0 * k, w * 0.84, 22.0), &x.uri, true);
            }
            1 if self.reglages.allume(Module::Paroles) => self.paroles(g, r(0.0, 112.0, w, h * 0.80 - 112.0), true),
            1 => g.texte(t("Allume « Paroles synchronisées » dans les modules pour les voir ici."), z, moyen.centre(), self.teintes.discret),
            _ => {
                let (he, mi, _) = heure();
                g.texte(&format!("{he}:{mi:02}"), r(0.0, h * 0.14, w, h * 0.42), police(h * 0.30, 600).centre(), self.teintes.texte);
                let c = 92.0 * k;
                let l = (g.largeur(nom, moyen)).max(g.largeur(&x.artistes, moyen)).min(w * 0.6);
                let gx = (w - c - 24.0 - l) / 2.0;
                self.pochette(g, r(gx, h * 0.62, c, c), &x.pochette, 18.0);
                g.texte(nom, r(gx + c + 24.0, h * 0.62 + c * 0.10, l + 4.0, c * 0.4), Police { graisse: 650, ..moyen }, self.teintes.texte);
                g.texte(&x.artistes, r(gx + c + 24.0, h * 0.62 + c * 0.50, l + 4.0, c * 0.4), moyen, self.teintes.discret);
                self.vers_spotify(g, r(gx + c + 24.0, h * 0.62 + c * 0.90, l.max(130.0), 22.0), &x.uri, false);
            }
        }
        self.commandes(g, w / 2.0, h - 92.0 * k, 1.25 * k.max(0.9));
        let l = (w * 0.44).max(360.0);
        self.progres(g, r((w - l) / 2.0, h - 48.0 * k, l, 22.0));
        self.rond(g, r(w - 56.0, 16.0, 40.0, 40.0), P_FERMER, 15.0, Geste::Forme(Forme::Cinema), false, t("Quitter le mode cinéma (Échap)"));
        let mut px = 20.0;
        for (i, s) in [t("Pochette"), t("Paroles"), t("Horloge")].into_iter().enumerate() {
            px += self.puce(g, px, 20.0, s, Geste::StyleCinema(i as u8), self.reglages.cinema == i as u8) + 8.0;
        }
    }
    /// Une décision à prendre, avec ses boutons. Rend la place qu'il occupe en bas.
    fn avis(&mut self, g: &mut Toile) -> f32 {
        if self.forme == Forme::Mini {
            return 0.0;
        }
        let Some(a) = self.avis.take() else { return 0.0 };
        let (w, h) = self.taille;
        let l = (w - 60.0).min(620.0);
        let ht = g.hauteur(&a.texte, T_CORPS.plusieurs(), l - 74.0);
        let boutons: Vec<(&str, Geste, bool)> = a.boutons.iter().enumerate().map(|(i, b)| (b.0, b.1.clone(), i == 0)).collect();
        let z = r((w - l) / 2.0, h - BAS - 14.0 - ht - 78.0, l, ht + 78.0);
        self.flottant(g, z, 20.0);
        // Cliquer à côté d'un bouton ne traverse pas vers la page.
        self.zone(z, Geste::Rien, "");
        g.texte(&a.texte, r(z.x + 22.0, z.y + 16.0, l - 74.0, ht + 2.0), T_CORPS.plusieurs(), self.teintes.texte);
        self.touches_de_suite(g, z.x + 22.0, z.y + ht + 28.0, l - 44.0, &boutons);
        self.rond(g, r(z.droite() - 40.0, z.y + 10.0, 30.0, 30.0), P_FERMER, 11.0, Geste::FermerAvis, false, t("Fermer"));
        self.avis = Some(a);
        z.h + 10.0
    }
    /// Un mot en passant : il s'en va tout seul.
    fn bulle(&mut self, g: &mut Toile, bas: f32) {
        if self.bulle.is_empty() || self.forme == Forme::Mini {
            return;
        }
        let (w, h) = self.taille;
        // La raison d'un échec se lit en entier, sur plusieurs lignes au besoin.
        let l = (g.largeur(&self.bulle, T_CORPS) + 44.0).min(w - 60.0).min(680.0);
        let p = T_CORPS.plusieurs().centre();
        let ht = g.hauteur(&self.bulle, p, l - 40.0);
        let z = r((w - l) / 2.0, h - BAS - 34.0 - ht - bas, l, ht + 22.0);
        self.flottant(g, z, 21.0);
        g.texte(&self.bulle, r(z.x + 20.0, z.y + 11.0, l - 40.0, ht + 2.0), p, self.teintes.texte);
    }
    fn etiquette(&mut self, g: &mut Toile) {
        let Some((s, z)) = self.aide.filter(|_| self.menu.is_none()) else { return };
        let l = g.largeur(s, T_PETIT) + 24.0;
        let y = if z.y > 60.0 { z.y - 36.0 } else { z.bas() + 8.0 };
        let e = r((z.x + z.w / 2.0 - l / 2.0).clamp(6.0, (self.taille.0 - l - 6.0).max(6.0)), y, l, 28.0);
        self.flottant(g, e, 10.0);
        g.texte(s, e, T_PETIT.centre(), self.teintes.texte);
    }
    fn flottant(&self, g: &mut Toile, z: R, rayon: f32) {
        g.ombre(z, rayon, 18.0, 0.26);
        g.plein(z, rayon, self.teintes.flottant);
        g.bord(z, rayon, 1.0, self.teintes.bord.0, self.teintes.bord.1);
    }
    fn menu(&mut self, g: &mut Toile) {
        let Some(m) = self.menu.take() else { return };
        let (w, h) = self.taille;
        let l = m.lignes.iter().map(|x| g.largeur(&x.0, T_CORPS)).fold(120.0, f32::max) + 58.0;
        let haut = m.lignes.len() as f32 * 36.0 + 12.0;
        let z = r(m.coin.0.min(w - l - 12.0).max(8.0), if m.coin.1 + haut > h - 8.0 { (m.coin.1 - haut).max(8.0) } else { m.coin.1 }, l, haut);
        self.flottant(g, z, 16.0);
        // Un clic à côté ferme seulement le menu.
        self.zone(self.fenetre(), Geste::Rien, "");
        for (i, (s, geste, coche)) in m.lignes.iter().enumerate() {
            let k = r(z.x + 6.0, z.y + 6.0 + i as f32 * 36.0, l - 12.0, 36.0);
            if k.contient(self.souris.0, self.souris.1) || self.focus.as_ref() == Some(geste) {
                g.plein(k, 11.0, self.teintes.touche);
            }
            if *coche {
                g.picto(P_COCHE, r(k.x + 4.0, k.y, 26.0, k.h), 13.0, self.teintes.accent);
            }
            g.texte(s, r(k.x + 34.0, k.y, k.w - 40.0, k.h), T_CORPS, self.teintes.texte);
            self.zone(k, geste.clone(), "");
        }
        self.menu = Some(m);
    }
}
fn de_spotify(uri: &Mot) -> bool {
    uri.starts_with("spotify:")
}
/// Les coins d'une image : ceux que Spotify demande pour ses pochettes (4 points, 8 pour les grandes), les nôtres pour celles de ce PC. La photo ronde d'un artiste reste ronde.
pub fn coins(uri: &str, cote: f32, voulu: f32) -> f32 {
    let spotify = uri.starts_with("image:") || uri.starts_with("demo:");
    if !spotify || voulu >= cote / 2.0 { voulu } else if cote <= 100.0 { 4.0 } else { 8.0 }
}
fn nom_theme(i: usize) -> &'static str {
    [t("Nuit bleue"), t("Ultraviolet"), t("Braise"), t("Forêt"), t("Graphite"), t("Matin clair")][i]
}
fn nom_forme(n: &str) -> &'static str {
    match n {
        "Basses" => t("Basses"),
        "Voix" => t("Voix"),
        "Aigus" => t("Aigus"),
        "Fête" => t("Fête"),
        "Nuit" => t("Nuit"),
        _ => t("Plat"),
    }
}
