//! Alt + Tab pendant le remplacement : celui de Windows 11 part avec l'Explorateur, il ne reste que l'ancien, sans images.
//! La touche est demandée à Windows (`RegisterHotKey`), jamais en écoutant le clavier. Windows ne la donne que si l'Explorateur est
//! fermé, et la reprend de lui-même dès que notre programme s'arrête, même net. Rien n'existe en mémoire tant qu'il n'est pas ouvert.
//! Pendant un plein écran, elle est rendue à Windows : c'est lui qui sort le mieux d'un jeu.
use crate::apercu::{disposer_en, Carte, BAS, TETE};
use crate::barre::{en_rect, Barre};
use crate::jeu::{donner_le_clavier, Trace};
use crate::panneau::{style, Leger};
use crate::reglages::Champ;
use crate::surface::{Plaquette, MARGE};
use crate::{fenetres, T_BASCULE};
use smooth_compose::thumbs::Thumbs;
use smooth_compose::*;
use smooth_shapes::rect;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

/// Numéros de raccourcis, sous ceux de `touches`.
pub const AVANT: i32 = 90;
pub const ARRIERE: i32 = 91;
/// Tenu seulement quand la liste est ouverte : sinon Windows changerait de fenêtre lui-même.
pub const ECHAP: i32 = 92;
/// Une image : hauteur, puis largeur au moins et au plus. Rapetissées s'il le faut, comme dans Windows.
const IMAGE: (f32, f32, f32) = (180.0, 120.0, 340.0);
/// Autour des cartes.
const AIR: f32 = 14.0;
/// La part de l'écran que Windows lui laisse, mesurée sur le sien.
const PART: (f32, f32) = (0.83, 0.75);

static TENU: AtomicBool = AtomicBool::new(false);
/// Refus de suite : l'Explorateur met parfois un instant à lâcher la touche.
static REFUS: AtomicU32 = AtomicU32::new(0);
const ASSEZ: u32 = 20;
/// Prend la touche ou la rend. Sur un bureau d'essai, elle reste à la personne qui se sert du PC.
pub fn prendre(f: HWND, oui: bool) {
    if cfg!(feature = "scenario") || oui && TENU.load(Ordering::Relaxed) || !oui && !TENU.load(Ordering::Relaxed) && REFUS.load(Ordering::Relaxed) == 0 || !crate::explorateur::bureau().eq_ignore_ascii_case("Default") {
        return;
    }
    if !oui {
        REFUS.store(0, Ordering::Relaxed);
    } else if REFUS.load(Ordering::Relaxed) >= ASSEZ {
        return;
    }
    unsafe {
        if !oui {
            [AVANT, ARRIERE, ECHAP].iter().for_each(|n| drop(UnregisterHotKey(Some(f), *n)));
            TENU.store(false, Ordering::Relaxed);
            return;
        }
        // Un appui en cours reste à Windows jusqu'au bout : prise au milieu, la touche n'avancerait plus dans sa liste.
        if GetAsyncKeyState(VK_MENU.0 as i32) < 0 {
            windows::Win32::UI::WindowsAndMessaging::SetTimer(Some(f), crate::T_FENETRES, 150, None);
            return;
        }
        // Sans MOD_NOREPEAT : Tab maintenu fait défiler, comme dans Windows.
        let pris = RegisterHotKey(Some(f), AVANT, MOD_ALT, VK_TAB.0 as u32).and_then(|_| RegisterHotKey(Some(f), ARRIERE, MOD_ALT | MOD_SHIFT, VK_TAB.0 as u32));
        if let Err(e) = pris {
            let _ = UnregisterHotKey(Some(f), AVANT);
            if REFUS.fetch_add(1, Ordering::Relaxed) + 1 == ASSEZ {
                crate::noter(&format!("Alt + Tab reste celui de Windows : {e}"));
            }
            return;
        }
    }
    TENU.store(true, Ordering::Relaxed);
}

pub struct Bascule {
    pub p: Plaquette,
    miniatures: Thumbs,
    pub cartes: Vec<Carte>,
    /// Clé de l'icône de chaque carte.
    cles: Vec<String>,
    pub choisi: usize,
    /// Sous la souris, et si c'est sa croix.
    survol: Option<(usize, bool)>,
    /// Elle a le clavier.
    active: bool,
    /// Combien de fois elle l'a redemandé : un jeu qui se réduit le lui reprend un instant.
    reprises: u32,
}
/// Où l'on arrive en avançant ou en reculant de `pas`, en faisant le tour.
pub fn suivant(ici: usize, pas: isize, n: usize) -> usize {
    (ici as isize + pas).rem_euclid(n.max(1) as isize) as usize
}
/// La carte de la rangée d'au-dessus ou d'en dessous la plus proche. Au bout, celle où l'on est.
pub fn a_la_verticale(cartes: &[Carte], ici: usize, bas: bool) -> usize {
    let Some(c) = cartes.get(ici) else { return 0 };
    let loin = |r: &smooth_shapes::Rect| ((r.y - c.r.y).abs(), (r.cx() - c.r.cx()).abs());
    let autres = cartes.iter().enumerate().filter(|(_, x)| if bas { x.r.y > c.r.y } else { x.r.y < c.r.y });
    autres.min_by(|a, b| loin(&a.1.r).partial_cmp(&loin(&b.1.r)).unwrap_or(std::cmp::Ordering::Equal)).map_or(ici, |x| x.0)
}
/// Les fenêtres de la plus récente à la plus ancienne. `vues` : l'ordre où elles sont passées devant ; les autres suivent, dans leur ordre.
pub fn recentes(mut toutes: Vec<isize>, vues: &[isize]) -> Vec<isize> {
    toutes.sort_by_key(|f| vues.iter().position(|v| v == f).unwrap_or(usize::MAX));
    toutes
}

impl Barre {
    fn alt_tenu(&self) -> bool {
        #[cfg(feature = "scenario")]
        return crate::scenario::ALT.load(Ordering::Relaxed);
        #[cfg(not(feature = "scenario"))]
        unsafe {
            GetAsyncKeyState(VK_MENU.0 as i32) < 0
        }
    }
    /// Alt + Tab, ou Alt + Maj + Tab.
    pub fn basculer(&mut self, arriere: bool) -> Result<()> {
        let pas = if arriere { -1 } else { 1 };
        if let Some(b) = &mut self.bascule {
            b.choisi = suivant(b.choisi, pas, b.cartes.len());
            return self.peindre_bascule();
        }
        let devant = unsafe { GetForegroundWindow() }.0 as isize;
        #[cfg(feature = "scenario")]
        let devant = if self.faux.3.is_some() { self.devant } else { devant };
        // Deux appuis très rapprochés : la fenêtre demandée par le premier n'est peut-être pas encore devant.
        let devant = self.en_route().unwrap_or(devant);
        Trace::commencer(self.couverte != 0);
        if fenetres::compte(fenetres::h(devant)) {
            self.c.passee_devant(devant);
        }
        let toutes = fenetres::toutes().into_iter().filter(|f| fenetres::listee(fenetres::h(*f)) && !fenetres::a_nous(fenetres::h(*f))).collect();
        #[cfg(feature = "scenario")]
        let toutes = self.faux.3.as_ref().map_or(toutes, |p| p.iter().flat_map(|p| p.fenetres.clone()).collect());
        let f = recentes(toutes, &self.c.recentes.borrow());
        if f.is_empty() {
            return Ok(());
        }
        // Depuis le bureau, la première est déjà une autre fenêtre.
        let depart = if f[0] == devant { 0 } else { -1 };
        let choisi = if arriere { f.len() - 1 } else { suivant(0, depart + 1, f.len()) };
        // Alt déjà relâché : on y va, sans rien montrer.
        if !self.alt_tenu() {
            return self.mettre_devant(f[choisi]);
        }
        self.fermer_apercu()?;
        self.fermer_panneau()?;
        self.montrer_bascule(f, choisi)
    }
    pub fn montrer_bascule(&mut self, f: Vec<isize>, choisi: usize) -> Result<()> {
        let Some(style) = self.style.clone_leger() else { return self.mettre_devant(f[choisi]) };
        let (k, e) = (self.k, en_rect(self.ecran));
        let dims: Vec<_> = f.iter().map(|f| fenetres::dimensions(*f)).collect();
        let (places, dim) = disposer_en(IMAGE, &dims, e.w / k * PART.0, e.h / k * PART.1, 1.0);
        let cartes: Vec<Carte> = f
            .iter()
            .zip(places)
            .map(|(f, r)| {
                let r = r.offset(AIR, AIR);
                Carte { f: *f, titre: fenetres::titre(*f), r, image: rect(r.x + 6.0, r.y + TETE + 2.0, r.w - 12.0, r.h - TETE - BAS), croix: rect(r.right() - 28.0, r.y + 4.0, 24.0, 24.0) }
            })
            .collect();
        let cles = f
            .iter()
            .map(|f| {
                let (cle, chemin) = fenetres::programme_de(*f);
                self.c.icone(&cle, &chemin);
                cle
            })
            .collect();
        let (l, h) = (((dim.0 + 2.0 * AIR) * k).round(), ((dim.1 + 2.0 * AIR) * k).round());
        let bord = (MARGE * k).round();
        let ici = rect((e.cx() - l / 2.0 - bord).round(), (e.cy() - h / 2.0 - bord).round(), l + 2.0 * bord, h + 2.0 * bord);
        let mut b = match self.bascule.take() {
            Some(b) => b,
            None => {
                let p = Plaquette::nouvelle(&self.gfx, w!("Barre Opti Monor - alt-tab"), true)?;
                Bascule { miniatures: Thumbs::new(p.s.f.0 as isize), p, cartes: vec![], cles: vec![], choisi, survol: None, active: false, reprises: 0 }
            }
        };
        (b.cartes, b.cles, b.choisi, b.survol) = (cartes, cles, choisi, None);
        // Au milieu de l'écran, le fond n'est pas préparé : la bande de la barre est étirée derrière.
        let bande = self.decor.bande();
        b.p.regarde = Some(rect(ici.x, bande.y, ici.w, bande.h));
        b.p.poser(ici, &self.gfx, &self.decor, &style, &self.palette)?;
        let but = rect(bord, bord, l, h);
        // Une action du clavier : là tout de suite, sans mouvement.
        b.p.verre.move_to(Shape { rect: but, radius: 20.0 * k }, None)?;
        b.p.verre.pin(&b.p.boite, l, h)?;
        b.p.s.prendre(&[(but, 20.0 * k)]);
        let liste: Vec<_> = b.cartes.iter().map(|c| (c.f, c.image.scale(k).offset(but.x, but.y))).collect();
        let neuve = !b.p.ouverte;
        self.bascule = Some(b);
        self.peindre_bascule()?;
        let Some(b) = &mut self.bascule else { return Ok(()) };
        b.miniatures.show(&liste, 6.0 * k);
        if neuve {
            b.p.verre.show()?;
            b.p.ouverte = true;
            b.p.s.montrer(true);
        }
        let f = b.p.s.saisie;
        self.eclairer()?;
        if !neuve {
            return Ok(());
        }
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(Ordering::Relaxed) {
            return Ok(());
        }
        unsafe {
            #[cfg(not(feature = "scenario"))]
            let _ = RegisterHotKey(Some(self.c.chef), ECHAP, MOD_ALT, VK_ESCAPE.0 as u32);
            // Windows laisse passer devant celui qui vient de recevoir un raccourci.
            let active = donner_le_clavier(f);
            let _ = SetFocus(Some(f));
            Trace::noter(|t| t.liste = if active { "liste ouverte avec le clavier" } else { "liste ouverte sans le clavier" });
            if let Some(b) = &mut self.bascule {
                b.active = active;
            }
        }
        // Le relâchement d'Alt arrive à notre fenêtre ; s'il est tombé juste avant qu'elle ait le clavier, ceci le voit.
        self.compter(T_BASCULE, 30);
        Ok(())
    }
    pub fn peindre_bascule(&mut self) -> Result<()> {
        let (pal, k) = (self.palette, self.k);
        let Some(b) = &self.bascule else { return Ok(()) };
        let r = b.p.verre.target().rect;
        let icones = self.c.icones.borrow();
        b.p.calque.paint(r.w / k, r.h / k, k, |p| {
            for (n, c) in b.cartes.iter().enumerate() {
                let ici = b.survol.is_some_and(|s| s.0 == n);
                p.fill(c.r, 12.0, if n == b.choisi || ici { pal.raised } else { pal.track });
                if n == b.choisi {
                    p.stroke(rect(c.r.x - 3.5, c.r.y - 3.5, c.r.w + 7.0, c.r.h + 7.0), 16.0, 3.5, pal.accent);
                }
                let mut x = c.r.x + 10.0;
                if let Some(Some(i)) = icones.get(&b.cles[n]) {
                    p.image_fit(&crate::encre::pour(i, pal.dark), rect(x, c.r.y + 7.0, 16.0, 16.0), 1.0);
                    x += 23.0;
                }
                p.text(&c.titre, rect(x, c.r.y + 1.0, if ici { c.croix.x } else { c.r.right() - 6.0 } - x - 3.0, TETE - 1.0), style(12.5, 550, pal.text, Align::Left));
                p.fill(c.image, 6.0, pal.card);
                if ici {
                    let croix = b.survol == Some((n, true));
                    if croix {
                        p.fill(c.croix, 7.0, pal.bad);
                    }
                    p.icon('\u{E8BB}', c.croix, 10.0, if croix { smooth_shapes::color::rgb(0x101014) } else { pal.text });
                }
            }
        })
    }
    /// La ferme et rend tout ce qu'elle tenait.
    pub fn fermer_bascule(&mut self) -> Result<()> {
        if let Some(mut b) = self.bascule.take() {
            self.arreter(T_BASCULE);
            #[cfg(not(feature = "scenario"))]
            let _ = unsafe { UnregisterHotKey(Some(self.c.chef), ECHAP) };
            b.miniatures.recover();
            b.p.disparaitre()?;
            drop(b);
            self.compter(crate::T_FINIR, 100);
        }
        Ok(())
    }
    pub fn choisir_bascule(&mut self) -> Result<()> {
        let f = self.bascule.as_ref().and_then(|b| b.cartes.get(b.choisi)).map(|c| c.f);
        // La fenêtre passe devant avant que la liste ne parte : le clavier ne revient pas à l'ancienne entre les deux.
        if let Some(f) = f {
            self.mettre_devant(f)?;
        }
        self.fermer_bascule()
    }
    pub fn relacher_alt(&mut self) -> Result<()> {
        Trace::noter(|t| t.fin = ", fermée au relâchement");
        self.choisir_bascule()
    }
    /// Alt est-il encore tenu ?
    pub fn guetter_alt(&mut self) -> Result<()> {
        match &self.bascule {
            None => self.arreter(T_BASCULE),
            Some(_) if !self.alt_tenu() => return self.relacher_alt(),
            Some(_) => {}
        }
        // Une fois sur trois : au plus huit demandes, en trois quarts de seconde.
        if let Some(b) = self.bascule.as_mut().filter(|b| !b.active && b.reprises < 24) {
            b.reprises += 1;
            if b.reprises % 3 == 0 {
                let f = b.p.s.saisie;
                b.active = donner_le_clavier(f);
                let _ = unsafe { SetFocus(Some(f)) };
            }
        }
        Ok(())
    }
    /// Une autre fenêtre a pris le clavier. Alt encore tenu, ce n'est pas la personne : un jeu qui se réduit fait passer d'autres fenêtres devant.
    pub fn quitter_bascule(&mut self) -> Result<()> {
        let tenu = self.alt_tenu();
        let clic = [VK_LBUTTON, VK_RBUTTON].iter().any(|k| unsafe { GetAsyncKeyState(k.0 as i32) } < 0);
        match &mut self.bascule {
            Some(b) if b.active && tenu && !clic => {
                b.active = false;
                Ok(())
            }
            Some(b) if b.active && !tenu => {
                Trace::noter(|t| t.fin = ", fermée parce qu'une autre fenêtre a pris le clavier");
                self.choisir_bascule()
            }
            Some(b) if b.active => self.fermer_bascule(),
            _ => Ok(()),
        }
    }
    pub fn touche_bascule(&mut self, t: VIRTUAL_KEY) -> Result<()> {
        let Some(b) = &mut self.bascule else { return Ok(()) };
        let n = b.cartes.len();
        b.choisi = match t {
            VK_ESCAPE => return self.fermer_bascule(),
            VK_RETURN | VK_SPACE => return self.choisir_bascule(),
            VK_DELETE => {
                let n = b.choisi;
                return self.fermer_carte(n);
            }
            VK_LEFT => suivant(b.choisi, -1, n),
            VK_RIGHT => suivant(b.choisi, 1, n),
            VK_UP => a_la_verticale(&b.cartes, b.choisi, false),
            VK_DOWN => a_la_verticale(&b.cartes, b.choisi, true),
            VK_HOME => 0,
            VK_END => n - 1,
            _ => return Ok(()),
        };
        self.peindre_bascule()
    }
    fn fermer_carte(&mut self, n: usize) -> Result<()> {
        if let Some(f) = self.bascule.as_ref().and_then(|b| b.cartes.get(n)).map(|c| c.f) {
            self.fermer_fenetre(f);
        }
        Ok(())
    }
    /// Une fenêtre s'est ouverte ou fermée pendant qu'on choisit.
    pub fn suivre_bascule(&mut self) -> Result<()> {
        let Some(b) = &self.bascule else { return Ok(()) };
        let avant = b.cartes.len();
        let f: Vec<isize> = b.cartes.iter().map(|c| c.f).filter(|f| fenetres::compte(fenetres::h(*f))).collect();
        let ici = b.choisi.min(f.len().saturating_sub(1));
        match f.len() {
            0 => self.fermer_bascule(),
            n if n < avant => self.montrer_bascule(f, ici),
            _ => Ok(()),
        }
    }
    pub fn souris_bascule(&mut self, dehors: bool) -> Result<()> {
        let (souris, k) = (self.pointeur(), self.k);
        let Some(b) = &mut self.bascule else { return Ok(()) };
        let (x, y) = b.p.dedans(souris, k);
        let s = b.cartes.iter().position(|c| !dehors && c.r.contains(x, y)).map(|n| (n, b.cartes[n].croix.contains(x, y)));
        if s == b.survol {
            return Ok(());
        }
        b.survol = s;
        self.peindre_bascule()
    }
    pub fn cliquer_bascule(&mut self, milieu: bool) -> Result<()> {
        self.souris_bascule(false)?;
        let Some(b) = &mut self.bascule else { return Ok(()) };
        match b.survol {
            Some((n, croix)) if croix || milieu => self.fermer_carte(n),
            Some((n, _)) => {
                b.choisi = n;
                self.choisir_bascule()
            }
            None => Ok(()),
        }
    }
    /// Alt + Tab est-il à nous ? Seulement sans l'Explorateur : tant qu'il est là, Windows ne le donne à personne d'autre.
    pub fn veut_alt_tab(&self) -> bool {
        self.reglages.oui(Champ::AltTab) && crate::interface::tenue()
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn cartes(n: usize, large: f32) -> Vec<Carte> {
        let (v, _) = disposer_en(IMAGE, &vec![(1920.0, 1080.0); n], large, 900.0, 1.0);
        v.into_iter().map(|r| Carte { f: 0, titre: String::new(), r, image: r, croix: r }).collect()
    }
    #[test]
    fn fait_le_tour() {
        assert_eq!([suivant(0, 1, 3), suivant(2, 1, 3), suivant(0, -1, 3), suivant(0, 1, 1), suivant(0, 1, 0)], [1, 0, 2, 0, 0]);
    }
    #[test]
    fn haut_et_bas() {
        // Trois par rangée, puis deux au milieu.
        let c = cartes(5, 1080.0);
        assert!(c[2].r.y == c[0].r.y && c[3].r.y > c[0].r.y, "{c:?}");
        assert_eq!((a_la_verticale(&c, 0, true), a_la_verticale(&c, 2, true), a_la_verticale(&c, 4, false)), (3, 4, 1));
        assert_eq!((a_la_verticale(&c, 1, false), a_la_verticale(&c, 3, true)), (1, 3), "au bout, rien ne bouge");
    }
    #[test]
    fn la_derniere_utilisee_d_abord() {
        // La 9, toujours au-dessus des autres, n'est pas la première pour autant.
        assert_eq!(recentes(vec![9, 1, 2, 3], &[2, 1, 7]), [2, 1, 9, 3]);
    }
}
