//! La recherche de la barre. Vide : tes applications et les boutons du PC. Dès qu'on tape : applications, réglages, fichiers, calculs,
//! et de quoi chercher ailleurs.
use crate::barre::{en_rect, Barre, Cible};
use crate::clavier::{appuyee, windows_et};
use crate::index::{ailleurs, chercher, garder_usages, Sorte, Trouve};
use crate::langue::t;
use crate::noter;
use crate::panneau::{style, Leger};
use crate::place::ouvrir_au_dessus;
use crate::reglages::{Champ, Cote, Genre};
use crate::surface::{Plaquette, MARGE};
use crate::{M_INDEX, T_CONFIRME, T_FINIR};
use smooth_compose::parts::Caret;
use smooth_compose::*;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, SetForegroundWindow};

pub const DIM: (f32, f32) = (560.0, 498.0);
const B: f32 = 18.0;
const CHAMP: Rect = Rect { x: B, y: 16.0, w: DIM.0 - 2.0 * B, h: 44.0 };
const MAX: usize = 6;
const RANG: f32 = 42.0;
const COLONNES: usize = 6;
/// Les rangées d'applications montrées à la fois ; la molette et les flèches font venir les suivantes.
const RANGEES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Energie {
    Verrouiller,
    Veille,
    Redemarrer,
    Eteindre,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bouton {
    /// Une ligne ou une case, dans l'ordre où elles sont montrées.
    Rang(usize),
    Opti,
    Reglages,
    Personnaliser,
    Energie(Energie),
}

pub struct Chercheur {
    pub p: Plaquette,
    pub texte: Vec<char>,
    curseur: usize,
    tout: bool,
    /// Ce qui est proposé : les applications si rien n'est écrit, sinon les réponses.
    pub lignes: Vec<Trouve>,
    pub choisi: usize,
    /// La première rangée d'applications montrée.
    pub rangee: usize,
    pub zones: Vec<(Rect, Bouton)>,
    survol: Option<Bouton>,
    appui: Option<Bouton>,
    confirme: Option<Energie>,
    trait_: Option<Caret>,
    /// Quand elle s'est fermée : un peu après, ce qu'elle a lu s'en va.
    pub fermee: Option<std::time::Instant>,
    /// Elle a bien reçu le clavier : si une autre fenêtre passe devant, elle se ferme.
    pub active: bool,
}
impl Chercheur {
    pub fn nouveau(gfx: &Rc<Gfx>) -> Result<Chercheur> {
        Ok(Chercheur {
            p: Plaquette::nouvelle(gfx, w!("Barre Opti Monor - recherche"), true)?,
            texte: vec![],
            curseur: 0,
            tout: false,
            lignes: vec![],
            choisi: 0,
            rangee: 0,
            zones: vec![],
            survol: None,
            appui: None,
            confirme: None,
            trait_: None,
            fermee: None,
            active: false,
        })
    }
    pub fn question(&self) -> String {
        self.texte.iter().collect()
    }
}

impl Barre {
    pub fn basculer_recherche(&mut self) -> Result<()> {
        if self.recherche.p.ouverte {
            return self.fermer_recherche();
        }
        // Par le clavier : elle est là tout de suite, sans glisser.
        self.revenir_au_bord(false)?;
        self.fermer_apercu()?;
        self.fermer_panneau()?;
        self.c.index.borrow_mut().rafraichir(&self.c.aide, (self.c.chef, M_INDEX));
        let r = &mut self.recherche;
        r.texte.clear();
        (r.curseur, r.tout, r.choisi, r.rangee, r.survol, r.confirme, r.active) = (0, false, 0, 0, None, None, false);
        self.proposer()?;
        self.replacer_recherche()?;
        // Le clavier vient ici ; la fenêtre d'avant le retrouve à la fermeture.
        let f = self.recherche.p.s.saisie;
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(());
        }
        unsafe {
            let _ = SetForegroundWindow(f);
            // Sans l'Explorateur, la touche Windows arrive par un message : Windows ne nous laisse passer devant qu'après une entrée de
            // notre part. Une souris qui ne bouge pas en est une.
            if crate::interface::tenue() && GetForegroundWindow() != f {
                use windows::Win32::UI::Input::KeyboardAndMouse::*;
                let rien = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: MOUSEINPUT { dwFlags: MOUSEEVENTF_MOVE, ..Default::default() } } };
                SendInput(&[rien], size_of::<INPUT>() as i32);
                let _ = SetForegroundWindow(f);
            }
            let _ = SetFocus(Some(f));
            self.recherche.active = GetForegroundWindow() == f;
        }
        Ok(())
    }
    fn replacer_recherche(&mut self) -> Result<()> {
        let Some(style) = self.style.clone_leger() else { return Ok(()) };
        let k = self.k;
        // Au-dessus de son bouton, sinon de celui de Windows ; sans l'un ni l'autre, au milieu de la barre.
        let bouton = [(Genre::Recherche, Cible::Rechercher), (Genre::Demarrer, Cible::Demarrer)].into_iter().find(|b| self.ilot(b.0).place.w > 0.0);
        let ancre = bouton.map_or_else(|| { let b = self.place_barre(); rect(b.cx() - 20.0 * k, b.y, 40.0 * k, b.h) }, |b| self.place_de(b.1));
        let au_milieu = bouton.is_none_or(|b| match self.reglages.de(Champ::Centre) {
            0 => self.reglages.pose(b.0).cote == Cote::Milieu,
            c => c == 1,
        });
        let haut = self.reglages.oui(Champ::Haut);
        let (l, h) = ((DIM.0 * k).round(), (DIM.1 * k).round());
        let marge = (MARGE * k).round();
        let (fl, fh) = (l + 2.0 * marge, h + 2.0 * marge);
        let e = en_rect(self.ecran);
        let jour = 8.0 * k;
        let o = ouvrir_au_dessus((ancre.x, ancre.w), l, (e.x, e.w), au_milieu, 12.0 * k);
        let x = o.x - marge;
        let y = if haut { ancre.bottom() + jour - marge } else { ancre.y - jour - fh + marge }.round();
        self.recherche.p.poser(rect(x, y, fl, fh), &self.gfx, &self.decor, &style, &self.palette)?;
        let but = rect(marge, marge, l, h);
        let depuis = rect(o.depuis.0 - x - o.depuis.1 / 2.0, if haut { but.y } else { but.bottom() - ancre.h }, o.depuis.1, ancre.h);
        self.peindre_recherche()?;
        self.recherche.p.aller(depuis, Shape { rect: but, radius: 22.0 * k }, (0.5, if haut { 0.0 } else { 1.0 }), &self.mouvement)?;
        self.eclairer()
    }
    pub fn fermer_recherche(&mut self) -> Result<()> {
        if self.recherche.p.ouverte {
            self.recherche.p.fermer(&self.mouvement)?;
            self.compter(T_FINIR, 100);
            self.recherche.fermee = Some(std::time::Instant::now());
        }
        Ok(())
    }

    /// Ce qui est proposé pour ce qui est écrit.
    pub fn proposer(&mut self) -> Result<()> {
        let q = self.recherche.question();
        self.recherche.lignes = if q.trim().is_empty() {
            self.mes_applications()
        } else {
            let (index, fichiers) = (self.c.index.borrow(), self.c.index.borrow().fichiers());
            let mut v = chercher(index.fixes().chain(fichiers.iter()), &q, &self.c.usages.borrow(), MAX);
            v.extend(ailleurs(&q, self.reglages.de(Champ::Web) as usize));
            v
        };
        let r = &mut self.recherche;
        r.choisi = r.choisi.min(r.lignes.len().saturating_sub(1));
        for l in &r.lignes {
            if matches!(l.sorte, Sorte::Application | Sorte::Dossier | Sorte::Fichier) {
                self.c.demander_image(&l.ouvrir);
            }
        }
        Ok(())
    }
    /// Celles que la personne a épinglées au menu Démarrer de Windows, toutes et dans son ordre. Sans elles : les plus ouvertes d'ici, puis les
    /// épinglées de la barre et celles qui sont ouvertes, puis les autres par ordre alphabétique.
    fn mes_applications(&mut self) -> Vec<Trouve> {
        let c = self.c.clone();
        let epingles_menu = c.epingles_menu.borrow();
        if !epingles_menu.is_empty() {
            return epingles_menu.iter().map(|e| Trouve { sorte: Sorte::Application, nom: c.nom(&e.cle, &e.chemin), detail: String::new(), ouvrir: e.lancer.clone() }).collect();
        }
        let index = c.index.borrow();
        let usages = c.usages.borrow();
        let tout: Vec<_> = index.fixes().collect();
        let place = COLONNES * RANGEES;
        let mut v: Vec<Trouve> = vec![];
        let ajouter = |v: &mut Vec<Trouve>, nom: &str, ouvrir: &str| {
            if v.len() < place && !nom.is_empty() && !v.iter().any(|t| t.ouvrir.eq_ignore_ascii_case(ouvrir) || t.nom == nom) {
                v.push(Trouve { sorte: Sorte::Application, nom: nom.into(), detail: String::new(), ouvrir: ouvrir.into() });
            }
        };
        let mut u: Vec<_> = usages.iter().filter(|u| u.0.starts_with("shell:")).collect();
        u.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        for (o, _) in u {
            if let Some(c) = tout.iter().find(|c| c.ouvrir == *o) {
                ajouter(&mut v, &c.nom, o);
            }
        }
        for e in self.entrees.clone() {
            let nom = self.nom_de(&e);
            let ouvrir = if e.cle.eq_ignore_ascii_case(&e.chemin) { e.chemin.clone() } else { format!("shell:AppsFolder\\{}", e.cle) };
            ajouter(&mut v, &nom, &ouvrir);
        }
        let mut autres: Vec<_> = tout.iter().filter(|c| c.ouvrir.starts_with("shell:")).collect();
        autres.sort_by_key(|c| crate::index::simplifier(&c.nom));
        for c in autres {
            ajouter(&mut v, &c.nom, &c.ouvrir);
        }
        v
    }
    /// De nouvelles choses à trouver viennent d'arriver.
    pub fn index_pret(&mut self) -> Result<()> {
        if self.recherche.p.ouverte {
            self.proposer()?;
            self.peindre_recherche()?;
        }
        Ok(())
    }
    pub fn images_pretes(&mut self) -> Result<()> {
        if self.recherche.p.ouverte {
            self.peindre_recherche()?;
        }
        Ok(())
    }

    // -------------------------------------------------------------- Clavier ------

    fn ecrit(&mut self) -> Result<()> {
        (self.recherche.choisi, self.recherche.rangee) = (0, 0);
        self.recherche.confirme = None;
        self.proposer()?;
        self.peindre_recherche()
    }
    fn effacer_choix(&mut self) {
        let r = &mut self.recherche;
        if std::mem::take(&mut r.tout) {
            r.texte.clear();
            r.curseur = 0;
        }
    }
    pub fn lettre(&mut self, c: char) -> Result<()> {
        if c.is_control() || !self.recherche.p.ouverte {
            return Ok(());
        }
        self.inserer(&c.to_string())
    }
    pub fn inserer(&mut self, t: &str) -> Result<()> {
        self.effacer_choix();
        let r = &mut self.recherche;
        for c in t.chars().filter(|c| !c.is_control()) {
            if r.texte.len() < 200 {
                r.texte.insert(r.curseur, c);
                r.curseur += 1;
            }
        }
        self.ecrit()
    }
    pub fn touche(&mut self, t: VIRTUAL_KEY) -> Result<()> {
        if !self.recherche.p.ouverte {
            return Ok(());
        }
        let ctrl = appuyee(VK_CONTROL);
        self.touche_avec(t, ctrl)
    }
    pub fn touche_avec(&mut self, t: VIRTUAL_KEY, ctrl: bool) -> Result<()> {
        let vide = self.recherche.texte.is_empty();
        let r = &mut self.recherche;
        let n = r.lignes.len();
        match t {
            VK_ESCAPE if vide => return self.fermer_recherche(),
            VK_ESCAPE => {
                r.texte.clear();
                (r.curseur, r.tout) = (0, false);
                return self.ecrit();
            }
            VK_RETURN => {
                return match r.lignes.get(r.choisi).cloned() {
                    Some(l) => self.ouvrir_trouve(l),
                    None => Ok(()),
                }
            }
            VK_DOWN => r.choisi = if vide { (r.choisi + COLONNES).min(n.saturating_sub(1)) } else { (r.choisi + 1) % n.max(1) },
            VK_UP => r.choisi = if vide { r.choisi.checked_sub(COLONNES).unwrap_or(r.choisi) } else { (r.choisi + n.max(1) - 1) % n.max(1) },
            VK_TAB if n > 0 => r.choisi = (r.choisi + if appuyee(VK_SHIFT) { n - 1 } else { 1 }) % n,
            VK_LEFT if vide => r.choisi = r.choisi.saturating_sub(1),
            VK_RIGHT if vide => r.choisi = (r.choisi + 1).min(n.saturating_sub(1)),
            VK_LEFT => (r.curseur, r.tout) = (if r.tout { 0 } else { r.curseur.saturating_sub(1) }, false),
            VK_RIGHT => (r.curseur, r.tout) = ((r.curseur + 1).min(r.texte.len()), false),
            VK_HOME => (r.curseur, r.tout) = (0, false),
            VK_END => (r.curseur, r.tout) = (r.texte.len(), false),
            VK_A if ctrl => r.tout = !vide,
            VK_V if ctrl => {
                let t = presse_papiers(r.p.s.saisie);
                return self.inserer(&t);
            }
            VK_BACK | VK_DELETE if r.tout => {
                self.effacer_choix();
                return self.ecrit();
            }
            VK_BACK if ctrl => {
                // Le mot d'avant.
                let mut d = r.curseur;
                while d > 0 && r.texte[d - 1] == ' ' {
                    d -= 1;
                }
                while d > 0 && r.texte[d - 1] != ' ' {
                    d -= 1;
                }
                r.texte.drain(d..r.curseur);
                r.curseur = d;
                return self.ecrit();
            }
            VK_BACK if r.curseur > 0 => {
                r.curseur -= 1;
                r.texte.remove(r.curseur);
                return self.ecrit();
            }
            VK_DELETE if r.curseur < r.texte.len() => {
                r.texte.remove(r.curseur);
                return self.ecrit();
            }
            _ => return Ok(()),
        }
        // La rangée de celle qu'on vient de choisir reste à l'écran.
        let r = &mut self.recherche;
        r.rangee = r.rangee.min(r.choisi / COLONNES).max((r.choisi / COLONNES + 1).saturating_sub(RANGEES));
        self.peindre_recherche()
    }
    /// La molette fait venir les applications suivantes.
    pub fn molette_recherche(&mut self, crans: i32) -> Result<()> {
        let r = &mut self.recherche;
        let derniere = r.lignes.len().div_ceil(COLONNES).saturating_sub(RANGEES) as i32;
        let v = (r.rangee as i32 - crans).clamp(0, derniere) as usize;
        if !r.p.ouverte || !r.texte.is_empty() || v == r.rangee {
            return Ok(());
        }
        r.rangee = v;
        r.choisi = r.choisi.clamp(v * COLONNES, ((v + RANGEES) * COLONNES).min(r.lignes.len()) - 1);
        self.peindre_recherche()?;
        self.souris_recherche(false)
    }

    fn ouvrir_trouve(&mut self, l: Trouve) -> Result<()> {
        match l.sorte {
            Sorte::Calcul => {
                copier(self.recherche.p.s.saisie, &l.ouvrir);
                return self.fermer_recherche();
            }
            Sorte::Windows => {
                self.fermer_recherche()?;
                windows_et(Some(VK_S));
                return Ok(());
            }
            Sorte::Web | Sorte::Explorateur => {}
            _ => {
                *self.c.usages.borrow_mut().entry(l.ouvrir.clone()).or_default() += 1;
                if let Err(e) = garder_usages(&self.c.fichier_usages, &self.c.usages.borrow()) {
                    noter(&format!("habitudes de recherche non gardées : {e}"));
                }
            }
        }
        // D'abord ouvrir, tant que le clavier est à nous : Windows laisse alors le programme passer devant.
        self.ouvrir_programme(&l.ouvrir);
        self.fermer_recherche()
    }

    // --------------------------------------------------------------- Souris ------

    pub fn souris_recherche(&mut self, dehors: bool) -> Result<()> {
        let (x, y) = self.recherche.p.dedans(self.pointeur(), self.k);
        let s = if dehors { None } else { self.recherche.zones.iter().find(|z| z.0.contains(x, y)).map(|z| z.1) };
        if s != self.recherche.survol {
            self.recherche.survol = s;
            if let Some(Bouton::Rang(n)) = s {
                self.recherche.choisi = n;
            }
            self.peindre_recherche()?;
        }
        Ok(())
    }
    pub fn appuyer_recherche(&mut self) -> Result<()> {
        self.souris_recherche(false)?;
        self.recherche.appui = self.recherche.survol;
        Ok(())
    }
    pub fn relacher_recherche(&mut self) -> Result<()> {
        self.souris_recherche(false)?;
        let Some(b) = self.recherche.appui.take().filter(|b| Some(*b) == self.recherche.survol) else { return Ok(()) };
        match b {
            Bouton::Rang(n) => match self.recherche.lignes.get(n).cloned() {
                Some(l) => self.ouvrir_trouve(l),
                None => Ok(()),
            },
            Bouton::Opti => {
                if let Some(d) = &self.opti {
                    self.ouvrir_programme(&crate::donnees::application(d).to_string_lossy());
                }
                self.fermer_recherche()
            }
            Bouton::Reglages => {
                self.ouvrir_programme("ms-settings:");
                self.fermer_recherche()
            }
            Bouton::Personnaliser => {
                self.fermer_recherche()?;
                self.ouvrir(crate::panneau::Detail::Reglages)
            }
            // Éteindre et redémarrer demandent un second clic.
            Bouton::Energie(e) if matches!(e, Energie::Redemarrer | Energie::Eteindre) && self.recherche.confirme != Some(e) => {
                self.recherche.confirme = Some(e);
                self.compter(T_CONFIRME, 4000);
                self.peindre_recherche()
            }
            Bouton::Energie(e) => {
                self.fermer_recherche()?;
                faire(e);
                Ok(())
            }
        }
    }
    pub fn oublier_confirmation(&mut self) -> Result<()> {
        self.arreter(T_CONFIRME);
        if self.recherche.confirme.take().is_some() && self.recherche.p.ouverte {
            self.peindre_recherche()?;
        }
        Ok(())
    }

    // --------------------------------------------------------------- Dessin ------

    pub fn peindre_recherche(&mut self) -> Result<()> {
        let pal = self.palette;
        let mut zones: Vec<(Rect, Bouton)> = vec![];
        let r = &self.recherche;
        let images = self.c.images.borrow();
        let (q, vide) = (r.question(), r.texte.is_empty());
        let avant: String = r.texte[..r.curseur].iter().collect();
        let x_curseur = self.gfx.shared.measure(&avant, 15.0, 500, None).0;
        let champ = rect(CHAMP.x + 44.0, CHAMP.y, CHAMP.w - 60.0, CHAMP.h);
        // Un texte trop long glisse pour que l'endroit où l'on écrit reste visible.
        let decale = (x_curseur - champ.w + 4.0).max(0.0);
        let (opti, survol, epinglees) = (self.opti.is_some(), r.survol, !self.c.epingles_menu.borrow().is_empty());
        let c = |size, weight, color, align| style(size, weight, color, align);
        r.p.calque.paint(DIM.0, DIM.1, self.k, |p| {
            p.fill(CHAMP, 22.0, pal.track);
            p.icon('\u{E721}', rect(CHAMP.x + 14.0, CHAMP.y, 20.0, CHAMP.h), 15.0, pal.dim);
            if vide {
                p.text(t("Applications, réglages, fichiers, calculs…"), champ, c(15.0, 400, pal.dim, Align::Left));
            } else {
                p.clip(champ);
                let l = p.measure(&q, 15.0, 500);
                if r.tout {
                    p.fill(rect(champ.x - decale, champ.y + 11.0, l, 22.0), 4.0, pal.accent.alpha(0.45));
                }
                p.text(&q, rect(champ.x - decale, champ.y, l + 20.0, champ.h), c(15.0, 500, pal.text, Align::Left));
                p.unclip();
            }
            if vide {
                p.text(t(if epinglees { "Épinglées" } else { "Mes applications" }), rect(B + 4.0, 74.0, 300.0, 20.0), c(12.0, 600, pal.dim, Align::Left));
                let large = (DIM.0 - 2.0 * B) / COLONNES as f32;
                let rangees = r.lignes.len().div_ceil(COLONNES);
                if rangees > RANGEES {
                    // Où l'on en est : un point par page, plus long pour celle-ci.
                    let pages = rangees.div_ceil(RANGEES);
                    let ici = if r.rangee + RANGEES >= rangees { pages - 1 } else { r.rangee / RANGEES };
                    let mut x = DIM.0 - B - 8.0;
                    for n in (0..pages).rev() {
                        let l = if n == ici { 16.0 } else { 6.0 };
                        x -= l;
                        p.fill(rect(x, 81.0, l, 6.0), 3.0, if n == ici { pal.text } else { pal.dim.alpha(0.5) });
                        x -= 5.0;
                    }
                }
                for (n, l) in r.lignes.iter().enumerate().skip(r.rangee * COLONNES).take(RANGEES * COLONNES) {
                    let z = rect(B + (n % COLONNES) as f32 * large, 100.0 + (n / COLONNES - r.rangee) as f32 * 104.0, large, 100.0).inset(2.0, 0.0);
                    if n == r.choisi {
                        p.fill(z, 14.0, pal.track);
                    }
                    image(p, images.get(&l.ouvrir), l, rect(z.cx() - 20.0, z.y + 14.0, 40.0, 40.0), pal.dim, pal.dark);
                    // Deux lignes au plus : les noms du menu Démarrer sont parfois longs.
                    let ecrit = TextStyle { size: 11.5, weight: 500, align: Align::Center, color: pal.text, wrap: true };
                    let court = raccourcir(p, &l.nom, z.w - 10.0);
                    let haut = p.height(&court, 11.5, 500, z.w - 10.0);
                    p.text(&court, rect(z.x + 5.0, z.y + 60.0, z.w - 10.0, haut), ecrit);
                    zones.push((z, Bouton::Rang(n)));
                }
                if r.lignes.is_empty() {
                    p.text(t("Je lis tes applications…"), rect(B, 180.0, DIM.0 - 2.0 * B, 24.0), c(12.5, 400, pal.dim, Align::Center));
                }
                // En bas : Opti Monor, les réglages, puis les boutons du PC.
                let y = DIM.1 - 52.0;
                let mut x = B;
                for (nom, b) in [("Opti Monor", Bouton::Opti), (t("Paramètres"), Bouton::Reglages), (t("Modifier la barre"), Bouton::Personnaliser)] {
                    if b == Bouton::Opti && !opti {
                        continue;
                    }
                    let z = rect(x, y, p.measure(nom, 12.0, 600) + 26.0, 34.0);
                    p.fill(z, 17.0, if survol == Some(b) { pal.raised } else { pal.track });
                    p.text(nom, z, c(12.0, 600, pal.text, Align::Center));
                    zones.push((z, b));
                    x = z.right() + 6.0;
                }
                let mut x = DIM.0 - B;
                for (e, i, sur) in [(Energie::Eteindre, '\u{E7E8}', t("Éteindre ?")), (Energie::Redemarrer, '\u{E777}', t("Redémarrer ?")), (Energie::Veille, '\u{E708}', ""), (Energie::Verrouiller, '\u{E72E}', "")] {
                    let demande = r.confirme == Some(e);
                    let l = if demande { p.measure(sur, 12.0, 650) + 26.0 } else { 34.0 };
                    x -= l;
                    let z = rect(x, y, l, 34.0);
                    let b = Bouton::Energie(e);
                    p.fill(z, 17.0, if demande { pal.accent } else if survol == Some(b) { pal.raised } else { pal.track });
                    if demande {
                        p.text(sur, z, c(12.0, 650, pal.on_accent, Align::Center));
                    } else {
                        p.icon(i, z, 14.0, pal.text);
                    }
                    zones.push((z, b));
                    x -= 6.0;
                }
            } else {
                let mut y = CHAMP.bottom() + 12.0;
                for (n, l) in r.lignes.iter().enumerate() {
                    let plus = matches!(l.sorte, Sorte::Web | Sorte::Explorateur | Sorte::Windows);
                    // Un petit espace avant « chercher ailleurs ».
                    if l.sorte == Sorte::Web && n > 0 {
                        p.fill(rect(B + 10.0, y + 5.0, DIM.0 - 2.0 * B - 20.0, 1.0), 0.5, pal.line);
                        y += 11.0;
                    }
                    let h = if plus { 34.0 } else { RANG };
                    let z = rect(B - 6.0, y, DIM.0 - 2.0 * B + 12.0, h);
                    let ici = n == r.choisi;
                    if ici {
                        p.fill(z, 12.0, pal.raised);
                    }
                    let i = if plus { rect(z.x + 16.0, z.y, 20.0, h) } else { rect(z.x + 12.0, z.y + 7.0, 28.0, 28.0) };
                    image(p, images.get(&l.ouvrir), l, i, if l.sorte == Sorte::Calcul { pal.accent } else { pal.dim }, pal.dark);
                    let x = z.x + 52.0;
                    let droite = if ici { 60.0 } else { 14.0 };
                    if plus {
                        p.text(&l.nom, rect(x, z.y, z.w - 52.0 - droite, h), c(12.5, 500, pal.text, Align::Left));
                    } else {
                        let gros = l.sorte == Sorte::Calcul;
                        p.text(&l.nom, rect(x, z.y + 3.0, z.w - 52.0 - droite, 20.0), c(if gros { 15.0 } else { 13.0 }, 600, pal.text, Align::Left));
                        p.text(&l.detail, rect(x, z.y + 22.0, z.w - 52.0 - droite, 15.0), c(11.0, 400, pal.dim, Align::Left));
                    }
                    if ici {
                        p.text(t("Entrée"), rect(z.right() - 58.0, z.y, 46.0, h), c(11.0, 500, pal.dim, Align::Right));
                    }
                    zones.push((z, Bouton::Rang(n)));
                    y += h;
                }
            }
        })?;
        drop(images);
        let r = &mut self.recherche;
        r.zones = zones;
        if r.trait_.is_none() {
            let t = Caret::new(&self.gfx, Color::WHITE)?;
            r.p.boite.Children()?.InsertAtTop(&t.visual)?;
            r.trait_ = Some(t);
        }
        if let Some(t) = &r.trait_ {
            t.place(rect(champ.x - decale + x_curseur, champ.y + 12.0, 1.4, 20.0).scale(self.k))?;
        }
        Ok(())
    }
}

/// L'image du programme ou du fichier, sinon un dessin qui dit ce que c'est.
fn image(p: &Painter, i: Option<&Option<Rc<Bitmap>>>, l: &Trouve, r: Rect, ton: Color, nuit: bool) {
    if let Some(Some(b)) = i {
        return p.image_fit(&crate::encre::pour(b, nuit), r, 1.0);
    }
    let g = match l.sorte {
        Sorte::Application => '\u{ECAA}',
        Sorte::Reglage => '\u{E713}',
        Sorte::Dossier => '\u{E8B7}',
        Sorte::Fichier => '\u{E8A5}',
        Sorte::Calcul => '\u{E8EF}',
        Sorte::Web => '\u{E774}',
        Sorte::Explorateur => '\u{E8B7}',
        Sorte::Windows => '\u{E721}',
    };
    p.icon(g, r, (r.w.min(r.h) * 0.62).clamp(14.0, 26.0), ton);
}
/// Coupe un nom qui prendrait plus de deux lignes.
fn raccourcir(p: &Painter, t: &str, l: f32) -> String {
    let deux = p.height("a\na", 11.5, 500, l) + 1.0;
    if p.height(t, 11.5, 500, l) <= deux {
        return t.to_string();
    }
    let mut c: Vec<char> = t.chars().collect();
    while c.len() > 4 {
        c.pop();
        let essai = format!("{}…", c.iter().collect::<String>().trim_end());
        if p.height(&essai, 11.5, 500, l) <= deux {
            return essai;
        }
    }
    t.chars().take(4).collect()
}

#[cfg(feature = "scenario")]
pub fn faire(e: Energie) {
    crate::scenario::noter_ouverture(&format!("{e:?}"));
}
#[cfg(not(feature = "scenario"))]
pub fn faire(e: Energie) {
    use std::os::windows::process::CommandExt;
    use windows::Win32::System::Power::SetSuspendState;
    use windows::Win32::System::Shutdown::LockWorkStation;
    let arret = |quoi: &[&str]| {
        const SANS_FENETRE: u32 = 0x0800_0000;
        let exe = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\System32\\shutdown.exe";
        if let Err(e) = std::process::Command::new(exe).args(quoi).creation_flags(SANS_FENETRE).spawn() {
            noter(&format!("arrêt refusé : {e}"));
        }
    };
    match e {
        Energie::Verrouiller => {
            let _ = unsafe { LockWorkStation() };
        }
        // À part : cet appel ne rend la main qu'au réveil.
        Energie::Veille => {
            std::thread::spawn(|| unsafe { SetSuspendState(false, false, false) });
        }
        Energie::Redemarrer => arret(&["/r", "/t", "0"]),
        // Comme le menu Démarrer : avec le démarrage rapide s'il est activé.
        Energie::Eteindre => arret(&["/s", "/hybrid", "/t", "0"]),
    }
}

const TEXTE: u32 = 13; // CF_UNICODETEXT
fn presse_papiers(f: HWND) -> String {
    unsafe {
        if OpenClipboard(Some(f)).is_err() {
            return String::new();
        }
        let r = (|| {
            let h = HGLOBAL(GetClipboardData(TEXTE).ok()?.0);
            let p = GlobalLock(h) as *const u16;
            if p.is_null() {
                return None;
            }
            let max = GlobalSize(h) / 2;
            let n = (0..max.min(2000)).take_while(|n| *p.add(*n) != 0).count();
            let t = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
            let _ = GlobalUnlock(h);
            Some(t)
        })();
        let _ = CloseClipboard();
        r.unwrap_or_default().lines().next().unwrap_or("").to_string()
    }
}
#[cfg(feature = "scenario")]
fn copier(_: HWND, t: &str) {
    crate::scenario::noter_ouverture(&format!("copier {t}"));
}
#[cfg(not(feature = "scenario"))]
fn copier(f: HWND, t: &str) {
    let u: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(Some(f)).is_err() {
            return;
        }
        let _ = EmptyClipboard();
        if let Ok(h) = GlobalAlloc(GMEM_MOVEABLE, u.len() * 2) {
            let p = GlobalLock(h) as *mut u16;
            if !p.is_null() {
                std::ptr::copy_nonoverlapping(u.as_ptr(), p, u.len());
                let _ = GlobalUnlock(h);
                // Une fois donnée, cette mémoire est à Windows.
                if SetClipboardData(TEXTE, Some(HANDLE(h.0))).is_err() {
                    let _ = GlobalFree(Some(h));
                }
            }
        }
        let _ = CloseClipboard();
    }
}
