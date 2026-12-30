//! La pilule : fermée, elle montre ce qu'on a choisi ; ouverte, les commandes du PC. Son panneau ne lit rien tant qu'il est fermé.
use crate::barre::{icone_batterie, pour_cent, Barre, Cible};
use crate::dessin::{Morceau, Ton};
use crate::langue::{t, tf};
use crate::musique::Ordre;
use crate::panneau::{style, Action, Detail, MICRO};
use crate::reglages::{Champ, Genre};
use crate::T_PILULE;
use smooth_compose::*;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{POWER_REQUEST_CONTEXT_SIMPLE_STRING, REASON_CONTEXT, REASON_CONTEXT_0};

const LARGE: f32 = 400.0;
const TUILE: f32 = 58.0;
const ECART: f32 = 8.0;
const BORD: f32 = 16.0;
const TETE: f32 = 48.0;
/// La tuile de la musique.
const DISQUE: f32 = 72.0;
/// Le bouton au début d'une tuile à réglette.
const POUCE: f32 = 46.0;
/// Le temps d'aller de la pilule à son panneau.
const DEPART: u32 = 350;

/// Garde le PC et ses écrans allumés, avec la demande prévue par Windows (`powercfg /requests` la montre). Finie dès qu'on la lâche.
pub struct Eveil(HANDLE);
impl Eveil {
    #[cfg_attr(feature = "scenario", allow(dead_code))]
    pub fn prendre() -> Result<Eveil> {
        let mut raison: Vec<u16> = t("Opti Monor garde l'écran allumé").encode_utf16().chain([0]).collect();
        unsafe {
            let c = REASON_CONTEXT { Version: 0, Flags: POWER_REQUEST_CONTEXT_SIMPLE_STRING, Reason: REASON_CONTEXT_0 { SimpleReasonString: PWSTR(raison.as_mut_ptr()) } };
            let e = Eveil(PowerCreateRequest(&c)?);
            PowerSetRequest(e.0, PowerRequestDisplayRequired)?;
            PowerSetRequest(e.0, PowerRequestSystemRequired)?;
            Ok(e)
        }
    }
    /// Pendant un essai, rien n'est demandé à Windows.
    #[cfg(feature = "scenario")]
    pub fn faux() -> Eveil {
        Eveil(HANDLE::default())
    }
}
impl Drop for Eveil {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            // Fermer la demande la termine.
            let _ = unsafe { CloseHandle(self.0) };
        }
    }
}

impl Barre {
    /// Ce qu'elle montre, fermée.
    pub fn contenu_pilule(&self) -> Vec<Morceau> {
        use Morceau::*;
        let r = &self.reglages;
        let mut v: Vec<Morceau> = vec![];
        let mut ajouter = |m: Vec<Morceau>| {
            if !v.is_empty() {
                v.push(Espace(12.0));
            }
            v.extend(m);
        };
        // La couleur va à l'icône : le nombre garde celle de l'écriture, qui se lit toujours.
        let valeur = |i: char, m: String, ton: Ton, l: f32| vec![Icone(i, 14.0, ton), Espace(5.0), Fixe(m, 12.5, 600, Ton::Texte, l)];
        if r.oui(Champ::PMusique) {
            if let Some(p) = &self.piste {
                ajouter(match &self.pochette {
                    Some((_, b)) => vec![Image(crate::dessin::Img(b.clone()), (self.taille.barre - 22.0).clamp(18.0, 30.0))],
                    None => vec![Icone(if p.joue { '\u{E769}' } else { '\u{E768}' }, 14.0, Ton::Texte)],
                });
            }
        }
        if r.oui(Champ::PHeure) {
            let h = unsafe { GetLocalTime() };
            ajouter(vec![Texte(format!("{:02}:{:02}", h.wHour, h.wMinute), 13.5, 650, Ton::Texte, 0.0)]);
        }
        let m = self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(c) = m.chaleur.filter(|_| r.oui(Champ::PChaleur)) {
            ajouter(valeur('\u{E9CA}', degres(c), if c >= 90.0 { Ton::Mauvais } else if c >= 80.0 { Ton::Attention } else { Ton::Texte }, 26.0));
        }
        if r.oui(Champ::PMemoire) {
            ajouter(valeur('\u{E964}', pour_cent(m.ram), Ton::charge(m.ram).calme(), 34.0));
        }
        drop(m);
        if let Some(b) = self.batteries.iter().find(|b| b.genre == "casque").filter(|_| r.oui(Champ::PCasque)) {
            ajouter(valeur(icone_batterie("casque"), pour_cent(b.pourcent as f32 / 100.0), Ton::batterie(b.pourcent, b.charge), 34.0));
        }
        if r.oui(Champ::PVolume) {
            ajouter(match self.etats.son {
                Some((v, false)) => valeur(self.etats.dessin_son(), pour_cent(v), Ton::Texte, 34.0),
                _ => vec![Icone(self.etats.dessin_son(), 14.0, Ton::Texte)],
            });
        }
        if self.c.eveil.borrow().is_some() {
            ajouter(vec![Icone('\u{E7B3}', 14.0, Ton::Accent)]);
        }
        if v.is_empty() {
            // Rien à montrer : de quoi l'ouvrir quand même.
            v.push(Icone('\u{E9E9}', 16.0, Ton::Texte));
        }
        v
    }
    /// La même chose en toutes lettres, quand elle ne s'ouvre qu'au clic.
    pub fn dire_pilule(&self) -> Vec<String> {
        let mut v = vec![self.dire_son()];
        v.extend(self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()).chaleur.filter(|_| self.reglages.oui(Champ::PChaleur)).map(|c| tf("Carte graphique : %1", &[&degres(c)])));
        if self.c.eveil.borrow().is_some() {
            v.push(t("L'écran reste allumé").into());
        }
        v
    }
    /// Elle s'ouvre toute seule sous la souris.
    pub fn pilule_au_survol(&self) -> bool {
        self.reglages.oui(Champ::PSurvol)
    }
    pub fn survoler_pilule(&mut self) -> Result<()> {
        // Un panneau ouvert exprès n'est pas remplacé.
        if self.panneau.ouvert.is_some() || self.recherche.p.ouverte {
            return Ok(());
        }
        self.fermer_apercu()?;
        self.ouvrir(Detail::Ilot(Genre::Pilule))?;
        self.panneau.au_survol = true;
        Ok(())
    }
    /// La souris quitte la pilule ou son panneau.
    pub fn quitter_pilule(&self) {
        if self.panneau.au_survol {
            self.compter(T_PILULE, DEPART);
        }
    }
    pub fn refermer_pilule(&mut self) -> Result<()> {
        self.arreter(T_PILULE);
        let p = self.pointeur();
        let (x, y) = (p.x as f32, p.y as f32);
        let dedans = self.place_de(Cible::Ilot(Genre::Pilule)).contains(x, y) || self.panneau.p.verre.target().rect.offset(self.panneau.p.fenetre.x, self.panneau.p.fenetre.y).contains(x, y);
        if !self.panneau.au_survol || dedans {
            return Ok(());
        }
        if self.panneau.glisse() {
            self.quitter_pilule();
            return Ok(());
        }
        self.fermer_panneau()
    }

    pub fn basculer_eveil(&mut self) -> Result<()> {
        let avait = self.c.eveil.borrow_mut().take().is_some();
        if !avait {
            #[cfg(feature = "scenario")]
            let e = Eveil::faux();
            #[cfg(not(feature = "scenario"))]
            let e = Eveil::prendre()?;
            *self.c.eveil.borrow_mut() = Some(e);
        }
        self.refaire(true)?;
        self.repeindre_panneau()
    }

    pub fn dim_pilule(&self) -> (f32, f32) {
        let musique = if self.piste.is_some() { DISQUE + ECART } else { 0.0 };
        (LARGE, TETE + 3.0 * (TUILE + ECART) + musique - ECART + BORD)
    }
    pub fn peindre_pilule(&self, p: &Painter, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let son = &self.panneau.son;
        let vise = |z: &[(Rect, Action)]| self.panneau.survol == Some(z.len());
        // Des tuiles plus claires que le verre, jamais plus sombres.
        let clair = |jour: f32, nuit: f32| Color::WHITE.alpha(if pal.dark { nuit } else { jour });
        let (pose, plein) = (clair(0.30, 0.09), clair(0.62, 0.22));
        let h = unsafe { GetLocalTime() };
        p.text(t("Commandes"), rect(BORD + 4.0, 13.0, 200.0, 24.0), style(15.0, 650, pal.text, Align::Left));
        p.text(&format!("{:02}:{:02}", h.wHour, h.wMinute), rect(LARGE - BORD - 104.0, 13.0, 68.0, 24.0), style(14.0, 650, pal.text, Align::Right));
        let z = rect(LARGE - BORD - 28.0, 11.0, 28.0, 28.0);
        if vise(zones) {
            p.fill(z, 14.0, pal.raised);
        }
        p.icon('\u{E713}', z, 14.0, pal.text);
        zones.push((z, Action::Personnaliser));

        let large = (LARGE - 2.0 * BORD - ECART) / 2.0;
        let place = |n: usize| rect(BORD + (n % 2) as f32 * (large + ECART), TETE + (n / 2) as f32 * (TUILE + ECART), large, TUILE);
        // Une tuile qui se remplit : son début coupe, le reste se règle.
        let reglette = |zones: &mut Vec<(Rect, Action)>, z: Rect, nom: &str, qui: Option<usize>, v: Option<(f32, bool)>, dessins: (char, char)| {
            p.fill(z, 16.0, pose);
            let Some((v, muet)) = v else {
                p.icon(dessins.1, rect(z.x, z.y, POUCE, z.h), 17.0, pal.dim);
                p.text(t(nom), rect(z.x + POUCE, z.y + 11.0, z.w - POUCE - 8.0, 18.0), style(12.5, 600, pal.text, Align::Left));
                p.text(t("Aucun appareil"), rect(z.x + POUCE, z.y + 29.0, z.w - POUCE - 8.0, 16.0), style(11.0, 450, pal.dim, Align::Left));
                return;
            };
            if !muet {
                p.fill(rect(z.x, z.y, POUCE + (z.w - POUCE) * v, z.h), 16.0, plein);
            }
            let bouton = rect(z.x, z.y, POUCE, z.h);
            if vise(zones) {
                p.fill(bouton.center(36.0, 36.0), 18.0, pal.track);
            }
            p.icon(if muet { dessins.1 } else { dessins.0 }, bouton, 17.0, if muet { pal.dim } else { pal.text });
            zones.push((bouton, Action::CouperSon(qui)));
            let r = rect(z.x + POUCE, z.y, z.w - POUCE, z.h);
            p.text(t(nom), rect(r.x, r.y, r.w - 52.0, r.h), style(12.5, 600, if muet { pal.dim } else { pal.text }, Align::Left));
            p.text(&if muet { t("Coupé").to_string() } else { pour_cent(v) }, rect(r.right() - 64.0, r.y, 52.0, r.h), style(12.5, 650, if muet { pal.dim } else { pal.text }, Align::Right));
            if vise(zones) || self.panneau.tient(Action::GlisserSon(qui)) {
                p.stroke(z, 16.0, 1.5, pal.accent);
            }
            zones.push((r, Action::GlisserSon(qui)));
        };
        let dessin_son = crate::etats::Etats { son: son.volume.map(|v| (v.0, false)), ..Default::default() }.dessin_son();
        reglette(zones, place(0), "Volume", None, son.volume, (dessin_son, '\u{E74F}'));
        reglette(zones, place(1), "Micro", Some(MICRO), son.micro, ('\u{E720}', '\u{F781}'));

        let tuile = |zones: &mut Vec<(Rect, Action)>, z: Rect, dessin: char, nom: &str, dit: &str, active: bool, a: Action| {
            p.fill(z, 16.0, if active { plein } else { pose });
            if vise(zones) {
                p.stroke(z, 16.0, 1.5, pal.accent);
            }
            p.icon(dessin, rect(z.x, z.y, POUCE, z.h), 17.0, if active { pal.accent } else { pal.text });
            p.text(t(nom), rect(z.x + POUCE, z.y + 11.0, z.w - POUCE - 8.0, 18.0), style(12.5, 600, pal.text, Align::Left));
            p.text(dit, rect(z.x + POUCE, z.y + 29.0, z.w - POUCE - 8.0, 16.0), style(11.0, 450, pal.dim, Align::Left));
            zones.push((z, a));
        };
        let sortie = son.sorties.iter().find(|s| s.choisie).map_or(t("Aucune sortie audio"), |s| s.nom.as_str());
        tuile(zones, place(2), '\u{E7F6}', "Sortie audio", sortie, false, Action::OuvrirSon);
        let eveil = self.c.eveil.borrow().is_some();
        tuile(zones, place(3), '\u{E7B3}', "Garder allumé", t(if eveil { "Activé" } else { "Arrêté" }), eveil, Action::Eveil);
        // Windows n'offre aucun moyen officiel de les changer : ces deux-là ouvrent sa page de réglages.
        tuile(zones, place(4), '\u{E708}', "Lumière nocturne", t("Ouvrir les réglages"), false, Action::Aller("ms-settings:nightlight"));
        tuile(zones, place(5), '\u{E7ED}', "Ne pas déranger", t("Ouvrir les réglages"), false, Action::Aller("ms-settings:notifications"));

        let Some(m) = &self.piste else { return };
        let z = rect(BORD, TETE + 3.0 * (TUILE + ECART), LARGE - 2.0 * BORD, DISQUE);
        p.fill(z, 16.0, pose);
        let c = rect(z.x + 10.0, z.y + 10.0, DISQUE - 20.0, DISQUE - 20.0);
        match &self.pochette {
            Some((_, i)) => p.image(i, c, 10.0, 1.0),
            None => {
                p.fill(c, 10.0, pal.raised);
                p.icon('\u{EC4F}', c, 22.0, pal.accent);
            }
        }
        let x = c.right() + 12.0;
        let bout = z.right() - 122.0;
        p.text(&m.titre, rect(x, z.y + 17.0, bout - x - 6.0, 20.0), style(13.5, 650, pal.text, Align::Left));
        p.text(&m.artiste, rect(x, z.y + 37.0, bout - x - 6.0, 17.0), style(11.5, 450, pal.dim, Align::Left));
        for (n, (g, o)) in [('\u{E892}', Ordre::Precedent), (if m.joue { '\u{E769}' } else { '\u{E768}' }, Ordre::LecturePause), ('\u{E893}', Ordre::Suivant)].into_iter().enumerate() {
            let q = rect(bout + n as f32 * 38.0, z.cy() - 18.0, 36.0, 36.0);
            if vise(zones) {
                p.fill(q, 18.0, pal.raised);
            }
            p.icon(g, q, 15.0, pal.text);
            zones.push((q, Action::Musique(o)));
        }
    }
}
/// Une température, sans fausse précision.
pub fn degres(c: f32) -> String {
    format!("{}°", c.round() as i32)
}
