//! La pilule : fermée, elle montre ce qu'on a choisi ; ouverte, les commandes du PC. Son panneau ne lit rien tant qu'il est fermé.
use crate::barre::{pour_cent, Barre, Cible};
use crate::dessin::{Morceau, Ton};
use crate::langue::{t, tf};
use crate::musique::Ordre;
use crate::panneau::{style, Action, Detail, MICRO};
use crate::modifier::Pastille;
use crate::reglages::{Champ, Genre};
use crate::widgets::{ranger, Pilule, Widget};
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
pub const TUILE: f32 = 58.0;
const ECART: f32 = 8.0;
const BORD: f32 = 16.0;
const TETE: f32 = 48.0;
/// Le bouton au début d'une tuile à réglette.
const POUCE: f32 = 46.0;
/// Windows n'offre pas aux programmes de voie officielle pour « Ne pas déranger » : sa page de réglages l'a en premier.
pub const DERANGER: &str = "ms-settings:notifications";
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

/// Un élément de la pilule que la souris tient, dans le panneau.
pub struct Tenu {
    w: Widget,
    ouverte: bool,
    depart: POINT,
    avant: Pilule,
    /// La hauteur du panneau quand on l'a pris.
    pub haut: f32,
    parti: bool,
    pastille: Option<Pastille>,
}

impl Barre {
    /// Ce qu'elle montre, fermée, dans l'ordre choisi.
    pub fn contenu_pilule(&self) -> Vec<Morceau> {
        use Morceau::*;
        // La couleur va à l'icône : le nombre garde celle de l'écriture, qui se lit toujours.
        let valeur = |i: char, m: String, ton: Ton, long: String| vec![Icone(i, 14.0, ton), Espace(5.0), Fixe(m, 12.5, 600, Ton::Texte, long)];
        let part = |i: char, x: f32| valeur(i, pour_cent(x), Ton::charge(x).calme(), pour_cent(1.0));
        let mesures = |f: &dyn Fn(&crate::systeme::Mesures) -> Vec<Morceau>| f(&self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()));
        let mut v: Vec<Morceau> = vec![];
        for w in &self.reglages.pilule.fermee {
            let m = match w {
                Widget::Modes => vec![Icone(if self.jeu { '\u{E7FC}' } else { '\u{E821}' }, 15.0, Ton::Accent)],
                Widget::Musique => match (&self.piste, &self.pochette) {
                    (None, _) => vec![],
                    (_, Some((_, b))) => vec![Image(crate::dessin::Img(b.clone()), (self.taille.barre - 22.0).clamp(18.0, 30.0))],
                    (Some(p), None) => vec![Icone(if p.joue { '\u{E769}' } else { '\u{E768}' }, 14.0, Ton::Texte)],
                },
                Widget::Heure => {
                    let h = unsafe { GetLocalTime() };
                    vec![Texte(format!("{:02}:{:02}", h.wHour, h.wMinute), 13.5, 650, Ton::Texte, 0.0)]
                }
                Widget::Chaleur => mesures(&|m| m.chaleur.map_or(vec![], |c| valeur('\u{E9CA}', degres(c), chaud(c), degres(100.0)))),
                Widget::Memoire => mesures(&|m| part('\u{E964}', m.ram)),
                Widget::Processeur => mesures(&|m| part('\u{E950}', m.cpu)),
                Widget::Graphique => mesures(&|m| m.gpu.map_or(vec![], |g| part('\u{E7F4}', g))),
                Widget::Batteries => self.piles(false),
                Widget::Volume => match self.etats.son {
                    Some((v, false)) => valeur(self.etats.dessin_son(), pour_cent(v), Ton::Texte, pour_cent(1.0)),
                    _ => vec![Icone(self.etats.dessin_son(), 14.0, Ton::Texte)],
                },
                Widget::Reseau => vec![Icone(self.etats.dessin_reseau(), 14.0, Ton::Texte)],
                // Ces deux-là ne se montrent que pendant qu'ils servent.
                Widget::Micro if !self.etats.micro.is_empty() => vec![Icone('\u{E720}', 14.0, Ton::Texte)],
                Widget::Eveil if self.c.eveil.borrow().is_some() => vec![Icone('\u{E7B3}', 14.0, Ton::Texte)],
                _ => vec![],
            };
            if !m.is_empty() {
                if !v.is_empty() {
                    v.push(Espace(12.0));
                }
                v.extend(m);
            }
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
        v.extend(self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()).chaleur.filter(|_| self.reglages.pilule.a(false, Widget::Chaleur)).map(|c| tf("Carte graphique : %1", &[&degres(c)])));
        if self.c.eveil.borrow().is_some() {
            v.push(t("L'écran reste allumé").into());
        }
        v
    }
    /// La pilule et l'heure s'ouvrent toutes seules sous la souris.
    pub fn vivant(&self, g: Genre) -> bool {
        matches!(g, Genre::Pilule | Genre::Heure) && self.reglages.oui(Champ::PSurvol)
    }
    pub fn survoler(&mut self, g: Genre) -> Result<()> {
        // Un panneau ouvert exprès n'est pas remplacé.
        if self.panneau.ouvert.is_some_and(|d| !self.panneau.au_survol || d == Detail::Ilot(g)) || self.recherche.p.ouverte {
            return Ok(());
        }
        self.fermer_apercu()?;
        self.ouvrir(Detail::Ilot(g))?;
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
        let Some(Detail::Ilot(g)) = self.panneau.ouvert else { return Ok(()) };
        let dedans = self.place_de(Cible::Ilot(g)).contains(x, y) || self.panneau.p.verre.target().rect.offset(self.panneau.p.fenetre.x, self.panneau.p.fenetre.y).contains(x, y);
        if !self.panneau.au_survol || dedans {
            return Ok(());
        }
        if self.panneau.tient_quelque_chose() || self.menu {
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

    /// Ses tuiles à l'écran : chacune, si elle est large, et sa place. Sans musique, la sienne s'en va.
    pub fn tuiles(&self) -> Vec<(Widget, bool, Rect)> {
        let v: Vec<(Widget, bool)> = self.reglages.pilule.ouverte.iter().copied().filter(|x| x.0 != Widget::Musique || self.piste.is_some()).collect();
        let demie = (LARGE - 2.0 * BORD - ECART) / 2.0;
        ranger(&v).into_iter().zip(&v).map(|((c, r, large), (w, _))| (*w, large, rect(BORD + c as f32 * (demie + ECART), TETE + r as f32 * (TUILE + ECART), if large { LARGE - 2.0 * BORD } else { demie }, TUILE))).collect()
    }
    pub fn dim_pilule(&self) -> (f32, f32) {
        (LARGE, self.tuiles().last().map_or(TETE, |t| t.2.bottom()) + BORD)
    }
    pub fn peindre_pilule(&self, p: &Painter, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let h = unsafe { GetLocalTime() };
        p.text(t("Commandes"), rect(BORD + 4.0, 13.0, 200.0, 24.0), style(15.0, 650, pal.text, Align::Left));
        p.text(&format!("{:02}:{:02}", h.wHour, h.wMinute), rect(LARGE - BORD - 104.0, 13.0, 68.0, 24.0), style(14.0, 650, pal.text, Align::Right));
        let z = rect(LARGE - BORD - 28.0, 11.0, 28.0, 28.0);
        if self.panneau.survol == Some(zones.len()) {
            p.fill(z, 14.0, pal.raised);
        }
        p.icon('\u{E70F}', z, 14.0, pal.text);
        zones.push((z, Action::ModifierPilule));
        for (w, _, z) in self.tuiles() {
            self.peindre_tuile(p, w, z, zones);
        }
    }
    /// Une tuile, de n'importe quelle largeur.
    pub fn peindre_tuile(&self, p: &Painter, w: Widget, z: Rect, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let son = &self.panneau.son;
        let vise = |z: &[(Rect, Action)]| self.panneau.survol == Some(z.len());
        // Des tuiles plus claires que le verre, jamais plus sombres.
        let clair = |jour: f32, nuit: f32| Color::WHITE.alpha(if pal.dark { nuit } else { jour });
        let (pose, plein) = (clair(0.30, 0.09), clair(0.62, 0.22));
        let x = z.x + POUCE;
        let mots = |haut: &str, bas: &str, large: f32| {
            p.text(haut, rect(x, z.y + 11.0, large, 18.0), style(12.5, 600, pal.text, Align::Left));
            p.text(bas, rect(x, z.y + 29.0, large, 16.0), style(11.0, 450, pal.dim, Align::Left));
        };
        // Une tuile qui se remplit : son début coupe, le reste se règle.
        let reglette = |zones: &mut Vec<(Rect, Action)>, qui: Option<usize>, v: Option<(f32, bool)>, dessins: (char, char)| {
            p.fill(z, 16.0, pose);
            let Some((v, muet)) = v else {
                p.icon(dessins.1, rect(z.x, z.y, POUCE, z.h), 17.0, pal.dim);
                return mots(t(w.nom()), t("Aucun appareil"), z.w - POUCE - 8.0);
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
            let r = rect(x, z.y, z.w - POUCE, z.h);
            p.text(t(w.nom()), rect(r.x, r.y, r.w - 60.0, r.h), style(12.5, 600, if muet { pal.dim } else { pal.text }, Align::Left));
            p.text(&if muet { t("Coupé").to_string() } else { pour_cent(v) }, rect(r.right() - 64.0, r.y, 52.0, r.h), style(12.5, 650, if muet { pal.dim } else { pal.text }, Align::Right));
            if vise(zones) || self.panneau.tient(Action::GlisserSon(qui)) {
                p.stroke(z, 16.0, 1.5, pal.accent);
            }
            zones.push((r, Action::GlisserSon(qui)));
        };
        let tuile = |zones: &mut Vec<(Rect, Action)>, haut: &str, bas: &str, active: bool, a: Action| {
            p.fill(z, 16.0, if active { plein } else { pose });
            if vise(zones) {
                p.stroke(z, 16.0, 1.5, pal.accent);
            }
            p.icon(w.icone(), rect(z.x, z.y, POUCE, z.h), 17.0, if active { pal.accent } else { pal.text });
            mots(haut, bas, z.w - POUCE - 8.0);
            zones.push((z, a));
        };
        // Une mesure : son nom, sa valeur, et un trait qui se remplit.
        let mesure = |v: Option<(String, f32, Ton)>| {
            p.fill(z, 16.0, pose);
            p.icon(w.icone(), rect(z.x, z.y, POUCE, z.h), 17.0, pal.text);
            let large = z.w - POUCE - 14.0;
            p.text(t(w.nom()), rect(x, z.y + 11.0, large, 18.0), style(12.5, 600, pal.text, Align::Left));
            let Some((dit, part, ton)) = v else { return p.text(t("non lue"), rect(x, z.y + 29.0, large, 16.0), style(11.0, 450, pal.dim, Align::Left)) };
            p.text(&dit, rect(x, z.y + 29.0, large, 17.0), style(12.0, 650, pal.text, Align::Right));
            let j = rect(x, z.y + 36.0, large - 46.0, 4.0);
            p.fill(j, 2.0, pal.track);
            p.fill(rect(j.x, j.y, (j.w * part.clamp(0.0, 1.0)).max(4.0), 4.0), 2.0, if ton == Ton::Texte { pal.accent } else { ton.couleur(pal) });
        };
        let m = || self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner());
        let part = |x: f32| (pour_cent(x), x, Ton::charge(x));
        match w {
            Widget::Volume => {
                let dessin = crate::etats::Etats { son: son.volume.map(|v| (v.0, false)), ..Default::default() }.dessin_son();
                reglette(zones, None, son.volume, (dessin, '\u{E74F}'));
            }
            Widget::Micro => reglette(zones, Some(MICRO), son.micro, ('\u{E720}', '\u{F781}')),
            Widget::Sortie => {
                let sortie = son.sorties.iter().find(|s| s.choisie).map_or(t("Aucune sortie audio"), |s| s.nom.as_str());
                tuile(zones, t(w.nom()), sortie, false, Action::OuvrirSon);
            }
            Widget::Eveil => {
                let oui = self.c.eveil.borrow().is_some();
                tuile(zones, t(w.nom()), t(if oui { "Activé" } else { "Arrêté" }), oui, Action::Eveil);
            }
            // Windows n'offre aucun moyen officiel de les changer : ces deux-là ouvrent sa page de réglages.
            Widget::Nuit => tuile(zones, t(w.nom()), t("Ouvrir les réglages"), false, Action::Aller("ms-settings:nightlight")),
            Widget::Deranger => tuile(zones, t(w.nom()), t("Ouvrir les réglages"), false, Action::Aller(DERANGER)),
            Widget::Reseau => tuile(zones, t(w.nom()), t(match self.etats.reseau {
                crate::etats::Reseau::Aucun => "Pas de réseau",
                crate::etats::Reseau::Cable => "Réseau par câble",
                crate::etats::Reseau::SansFil => "Wi-Fi",
            }), false, Action::Aller(crate::panneau::RAPIDES)),
            Widget::Capture => tuile(zones, t(w.nom()), t("Une partie de l'écran"), false, Action::Aller("ms-screenclip:")),
            Widget::Heure => {
                let h = unsafe { GetLocalTime() };
                tuile(zones, &format!("{:02}:{:02}", h.wHour, h.wMinute), &crate::barre::date_courte(&h, false), false, Action::OuvrirCalendrier);
            }
            Widget::Processeur => mesure(Some(part(m().cpu))),
            Widget::Graphique => mesure(m().gpu.map(part)),
            Widget::Memoire => mesure(Some(part(m().ram))),
            Widget::Chaleur => mesure(m().chaleur.map(|c| (degres(c), c / 100.0, chaud(c)))),
            Widget::Modes => {
                p.fill(z, 16.0, pose);
                for (n, (nom, dessin, jeu)) in [("Bureau", '\u{E821}', false), ("Jeu", '\u{E7FC}', true)].into_iter().enumerate() {
                    let q = rect(z.x + n as f32 * z.w / 2.0, z.y, z.w / 2.0, z.h);
                    let ici = self.jeu == jeu;
                    if ici {
                        p.fill(q.inset(4.0, 4.0), 12.0, plein);
                    }
                    if vise(zones) && !ici {
                        p.stroke(q.inset(4.0, 4.0), 12.0, 1.5, pal.accent);
                    }
                    let c = if self.opti.is_none() { pal.dim } else { pal.text };
                    p.icon(dessin, rect(q.x, q.y + 9.0, q.w, 20.0), 16.0, if ici { pal.accent } else { c });
                    p.text(t(nom), rect(q.x + 4.0, q.y + 31.0, q.w - 8.0, 17.0), style(11.5, if ici { 650 } else { 500 }, c, Align::Center));
                    if self.opti.is_some() {
                        zones.push((q, Action::PasserEnJeu(jeu)));
                    }
                }
            }
            Widget::Batteries => {
                p.fill(z, 16.0, pose);
                if vise(zones) {
                    p.stroke(z, 16.0, 1.5, pal.accent);
                }
                zones.push((z, Action::OuvrirBatteries));
                let v: Vec<_> = self.batteries_choisies().collect();
                if v.is_empty() {
                    p.icon(w.icone(), rect(z.x, z.y, POUCE, z.h), 17.0, pal.dim);
                    return mots(t(w.nom()), t("Aucune batterie lue"), z.w - POUCE - 8.0);
                }
                // L'anneau et son nombre, avec l'appareil dessous.
                let n = v.len().min(if z.w > 250.0 { 7 } else { 4 });
                let pas = z.w / n as f32;
                for (i, b) in v.into_iter().take(n).enumerate() {
                    let ton = Ton::batterie(b.pourcent, b.charge);
                    let c = rect(z.x + i as f32 * pas, z.y + 5.0, pas, 32.0);
                    p.ring(c.cx(), c.cy(), 14.0, 2.2, b.pourcent as f32 / 100.0, if ton == Ton::Texte { pal.accent } else { ton.couleur(pal) }, pal.track);
                    p.text(&b.pourcent.to_string(), c, style(if b.pourcent >= 100 { 9.5 } else { 11.5 }, 700, pal.text, Align::Center));
                    p.icon(crate::barre::icone_batterie(&b.genre), rect(c.x, z.y + 38.0, pas, 14.0), 11.0, if b.charge { ton.couleur(pal) } else { pal.dim });
                }
            }
            Widget::Musique => {
                p.fill(z, 16.0, pose);
                let Some(m) = &self.piste else {
                    p.icon(w.icone(), rect(z.x, z.y, POUCE, z.h), 17.0, pal.dim);
                    return mots(t(w.nom()), t("Rien ne joue"), z.w - POUCE - 8.0);
                };
                let c = rect(z.x + 8.0, z.y + 8.0, z.h - 16.0, z.h - 16.0);
                match &self.pochette {
                    Some((_, i)) => p.image(i, c, 9.0, 1.0),
                    None => {
                        p.fill(c, 9.0, pal.raised);
                        p.icon('\u{EC4F}', c, 19.0, pal.accent);
                    }
                }
                let lecture = (if m.joue { '\u{E769}' } else { '\u{E768}' }, Ordre::LecturePause);
                let large = z.w > 250.0;
                let boutons = if large { vec![('\u{E892}', Ordre::Precedent), lecture, ('\u{E893}', Ordre::Suivant)] } else { vec![lecture] };
                let x = c.right() + 10.0;
                let bout = z.right() - 6.0 - boutons.len() as f32 * 36.0;
                p.text(&m.titre, rect(x, z.y + 11.0, bout - x - 4.0, 18.0), style(12.5, 650, pal.text, Align::Left));
                p.text(&m.artiste, rect(x, z.y + 29.0, bout - x - 4.0, 16.0), style(11.0, 450, pal.dim, Align::Left));
                for (n, (g, o)) in boutons.into_iter().enumerate() {
                    let q = rect(bout + n as f32 * 36.0, z.cy() - 17.0, 34.0, 34.0);
                    if vise(zones) {
                        p.fill(q, 17.0, pal.raised);
                    }
                    p.icon(g, q, 15.0, pal.text);
                    zones.push((q, Action::Musique(o)));
                }
            }
        }
    }

    // --------------------------------------------------- « Modifier la pilule » ------

    /// La place d'une des deux listes dans le panneau.
    fn place_liste(&self, ouverte: bool) -> Option<Rect> {
        let mut y = crate::panneau::DEBUT;
        self.lignes(self.panneau.onglet).into_iter().find_map(|l| {
            let r = rect(crate::panneau::COTE, y, crate::panneau::REGLAGES - 2.0 * crate::panneau::COTE, l.haut());
            y += l.haut();
            matches!(l, crate::panneau::Ligne::Pilule(o, _) if o == ouverte).then_some(r)
        })
    }
    pub fn peindre_liste(&self, p: &Painter, ouverte: bool, r: Rect, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let tenu = self.panneau.widget.as_ref().filter(|t| t.parti && t.ouverte == ouverte).map(|t| t.w);
        for (w, la, z) in self.reglages.pilule.cases(ouverte, r.w) {
            let z = z.offset(r.x, r.y);
            let vise = |zones: &[(Rect, Action)]| self.panneau.survol == Some(zones.len());
            if la {
                p.fill(z, z.h / 2.0, if tenu == Some(w) { pal.track } else { pal.raised });
            } else {
                p.stroke(z, z.h / 2.0, 1.0, pal.track);
            }
            // Simple ou large : le petit bouton au bout, visé avant la case.
            let fin = if la && ouverte {
                let b = rect(z.right() - 28.0, z.y, 26.0, z.h);
                let large = self.reglages.pilule.ouverte.iter().any(|x| x.0 == w && x.1);
                if vise(zones) {
                    p.fill(b.center(20.0, 20.0), 10.0, pal.track);
                }
                p.icon(if large { '\u{E73F}' } else { '\u{E740}' }, b, 9.5, pal.dim);
                zones.push((b, Action::Elargir(w)));
                32.0
            } else {
                8.0
            };
            if vise(zones) || tenu == Some(w) {
                p.stroke(z, z.h / 2.0, 1.5, pal.accent);
            }
            // Retiré : un plus à la place de son dessin.
            p.icon(if la { w.icone() } else { '\u{E710}' }, rect(z.x + 6.0, z.y, 18.0, z.h), if la { 12.0 } else { 9.5 }, if la { pal.text } else { pal.dim });
            p.text(t(w.nom()), rect(z.x + 28.0, z.y, z.w - 28.0 - fin, z.h), style(11.0, if la { 600 } else { 450 }, if la { pal.text } else { pal.dim }, Align::Left));
            zones.push((z, Action::Tenir(ouverte, w)));
        }
    }
    pub fn tenir_widget(&mut self, ouverte: bool, w: Widget) {
        let haut = self.panneau.p.verre.target().rect.h / self.k;
        self.panneau.widget = Some(Tenu { haut, w, ouverte, depart: self.pointeur(), avant: self.reglages.pilule.clone(), parti: false, pastille: None });
    }
    /// La souris bouge avec un élément de la pilule : il prend sa place tout de suite, dans la liste et dans la barre.
    pub fn suivre_widget(&mut self) -> Result<()> {
        let p = self.pointeur();
        let (x, y) = self.panneau.p.dedans(p, self.k);
        let Some(mut u) = self.panneau.widget.take() else { return Ok(()) };
        let r = (|| {
            if !u.parti {
                if ((p.x - u.depart.x).abs().max((p.y - u.depart.y).abs()) as f32) < crate::modifier::SEUIL * self.k {
                    return Ok(());
                }
                u.parti = true;
                u.pastille = Some(Pastille::nouvelle(self)?);
            }
            let vers = self.place_liste(u.ouverte).and_then(|r| u.avant.viser(u.ouverte, u.w, r.w, x - r.x, y - r.y));
            let mut neuf = u.avant.clone();
            // Dehors : il est retiré, s'il y était.
            match vers {
                Some(n) => {
                    if neuf.a(u.ouverte, u.w) || neuf.basculer(u.ouverte, u.w) {
                        neuf.deplacer(u.ouverte, u.w, n);
                    }
                }
                None if neuf.a(u.ouverte, u.w) => drop(neuf.basculer(u.ouverte, u.w)),
                None => {}
            }
            if let Some(s) = &u.pastille {
                s.peindre(t(u.w.nom()), None, u.w.icone(), !neuf.a(u.ouverte, u.w) && u.avant.a(u.ouverte, u.w), &self.palette)?;
                s.suivre(p.x, p.y);
            }
            if neuf != self.reglages.pilule {
                self.reglages.pilule = neuf;
                self.refaire(true)?;
            }
            Ok(())
        })();
        self.panneau.widget = Some(u);
        r.and_then(|_| self.peindre_panneau())
    }
    /// Lâché. Sans avoir bougé, c'était un clic : il s'ajoute ou s'en va.
    pub fn lacher_widget(&mut self) -> Result<()> {
        let Some(u) = self.panneau.widget.take() else { return Ok(()) };
        if !u.parti {
            self.reglages.pilule.basculer(u.ouverte, u.w);
        }
        self.appliquer(true)
    }

    /// Demande à Opti Monor de changer de mode, comme le menu de son icône : elle montre ce qui va se fermer et attend la réponse.
    pub fn passer_en_jeu(&mut self, jeu: bool) -> Result<()> {
        if jeu == self.jeu {
            return Ok(());
        }
        self.fermer_panneau()?;
        #[cfg(feature = "scenario")]
        crate::scenario::noter_ouverture(if jeu { "mode Jeu" } else { "mode Bureau" });
        #[cfg(not(feature = "scenario"))]
        if let Some(d) = &self.opti {
            let ouverte = |exe: &std::path::Path| crate::fenetres::du_nom_de("Opti Monor.exe").into_iter().filter_map(crate::fenetres::chemin).any(|c| exe.as_os_str().eq_ignore_ascii_case(&c));
            match crate::donnees::demander_un_mode(d, jeu, ouverte) {
                Ok(exe) => self.ouvrir_programme(&exe.to_string_lossy()),
                Err(e) => crate::noter(&format!("changer de mode : {e}")),
            }
        }
        Ok(())
    }
}
fn chaud(c: f32) -> Ton {
    if c >= 90.0 { Ton::Mauvais } else if c >= 80.0 { Ton::Attention } else { Ton::Texte }
}
/// Une température, sans fausse précision.
pub fn degres(c: f32) -> String {
    format!("{}°", c.round() as i32)
}
