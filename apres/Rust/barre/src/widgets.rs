//! Ce que la pilule montre, fermée et ouverte : une seule liste d'éléments, choisis, rangés et retirés partout de la même façon.
use smooth_shapes::{rect, Rect};
use Widget::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Widget {
    /// Les deux modes d'Opti Monor, d'un clic.
    Modes,
    Volume,
    Micro,
    Sortie,
    Eveil,
    Nuit,
    Deranger,
    Musique,
    Batteries,
    Processeur,
    Graphique,
    Memoire,
    Chaleur,
    Heure,
    Reseau,
    Capture,
}
impl Widget {
    pub const TOUS: [Widget; 16] = [Modes, Volume, Micro, Sortie, Eveil, Nuit, Deranger, Musique, Batteries, Processeur, Graphique, Memoire, Chaleur, Heure, Reseau, Capture];
    pub fn nom(self) -> &'static str {
        match self {
            Modes => "Bureau et jeu",
            Volume => "Volume",
            Micro => "Micro",
            Sortie => "Sortie audio",
            Eveil => "Garder allumé",
            Nuit => "Lumière nocturne",
            Deranger => "Ne pas déranger",
            Musique => "Musique",
            Batteries => "Batteries",
            Processeur => "Processeur",
            Graphique => "Carte graphique",
            Memoire => "Mémoire",
            Chaleur => "Température",
            Heure => "Heure",
            Reseau => "Réseau",
            Capture => "Capture d'écran",
        }
    }
    pub fn icone(self) -> char {
        match self {
            Modes => '\u{E7FC}',
            Volume => '\u{E995}',
            Micro => '\u{E720}',
            Sortie => '\u{E7F6}',
            Eveil => '\u{E7B3}',
            Nuit => '\u{E708}',
            Deranger => '\u{E7ED}',
            Musique => '\u{EC4F}',
            Batteries => '\u{E83F}',
            Processeur => '\u{E950}',
            Graphique => '\u{E7F4}',
            Memoire => '\u{E964}',
            Chaleur => '\u{E9CA}',
            Heure => '\u{E823}',
            Reseau => '\u{E701}',
            Capture => '\u{E722}',
        }
    }
    /// Fermée, la pilule n'a la place que d'un état : pas d'un bouton.
    pub fn se_ferme(self) -> bool {
        !matches!(self, Sortie | Nuit | Deranger | Capture)
    }
    fn lire(t: &str) -> Option<Widget> {
        Widget::TOUS.into_iter().find(|w| format!("{w:?}") == t.trim())
    }
}

/// Les deux listes, dans l'ordre à l'écran.
#[derive(Clone, Debug, PartialEq)]
pub struct Pilule {
    pub fermee: Vec<Widget>,
    /// Vrai : une tuile large.
    pub ouverte: Vec<(Widget, bool)>,
}
impl Default for Pilule {
    fn default() -> Pilule {
        Pilule { fermee: vec![Chaleur, Volume, Micro, Eveil], ouverte: vec![(Volume, false), (Micro, false), (Sortie, false), (Eveil, false), (Modes, false), (Deranger, false), (Musique, true)] }
    }
}
/// La pilule ouverte tient au-dessus de la barre, même sur un petit écran.
pub const RANGEES: usize = 6;
/// Une case de l'éditeur, écart compris.
const PAS: f32 = 27.0;
const JOUR: f32 = 5.0;
impl Pilule {
    /// `avant` : les interrupteurs d'une version plus ancienne.
    pub fn depuis(v: &dyn Fn(&str) -> Option<String>) -> Pilule {
        let depart = Pilule::default();
        let lire = |c: &str| v(c).map(|l| {
            let mut r: Vec<(Widget, bool)> = vec![];
            for (w, large) in l.split(',').filter_map(|m| Some((Widget::lire(m.trim_end_matches('+'))?, m.ends_with('+')))) {
                if !r.iter().any(|x| x.0 == w) {
                    r.push((w, large));
                }
            }
            r
        });
        let fermee = lire("PiluleFermee").map(|l| l.into_iter().map(|w| w.0).filter(|w| w.se_ferme()).collect());
        let avant = || {
            let oui = |cles: &[&str], d: bool| cles.iter().find_map(|c| v(c)).map_or(d, |v| v != "0");
            let l = [(Musique, oui(&["PMusique"], false)), (Heure, oui(&["PHeure"], false)), (Chaleur, oui(&["PChaleur"], true)), (Memoire, oui(&["PMemoire"], false)), (Batteries, oui(&["PBatteries", "PCasque"], false)), (Volume, oui(&["PVolume"], true)), (Micro, true), (Eveil, true)];
            l.into_iter().filter(|x| x.1).map(|x| x.0).collect()
        };
        let mut p = Pilule { fermee: fermee.unwrap_or_else(avant), ouverte: lire("PiluleOuverte").unwrap_or(depart.ouverte) };
        while p.rangees() > RANGEES {
            p.ouverte.pop();
        }
        p
    }
    pub fn texte(&self) -> String {
        let f: Vec<String> = self.fermee.iter().map(|w| format!("{w:?}")).collect();
        let o: Vec<String> = self.ouverte.iter().map(|(w, l)| format!("{w:?}{}", if *l { "+" } else { "" })).collect();
        format!("PiluleFermee={}\nPiluleOuverte={}\n", f.join(","), o.join(","))
    }
    pub fn liste(&self, ouverte: bool) -> Vec<Widget> {
        if ouverte { self.ouverte.iter().map(|x| x.0).collect() } else { self.fermee.clone() }
    }
    pub fn a(&self, ouverte: bool, w: Widget) -> bool {
        self.liste(ouverte).contains(&w)
    }
    /// Le montre au bout, ou le retire. Faux : il n'y a plus de place.
    pub fn basculer(&mut self, ouverte: bool, w: Widget) -> bool {
        let avant = self.clone();
        match (ouverte, self.liste(ouverte).iter().position(|x| *x == w)) {
            (true, Some(n)) => drop(self.ouverte.remove(n)),
            (false, Some(n)) => drop(self.fermee.remove(n)),
            (true, None) => self.ouverte.push((w, w == Musique)),
            (false, None) => self.fermee.push(w),
        }
        self.tenir(avant)
    }
    pub fn elargir(&mut self, w: Widget) -> bool {
        let avant = self.clone();
        self.ouverte.iter_mut().filter(|x| x.0 == w).for_each(|x| x.1 = !x.1);
        self.tenir(avant)
    }
    /// Le met à la place numéro `n` de sa liste ; les autres se poussent.
    pub fn deplacer(&mut self, ouverte: bool, w: Widget, n: usize) {
        let avant = self.clone();
        if ouverte {
            if let Some(i) = self.ouverte.iter().position(|x| x.0 == w) {
                let x = self.ouverte.remove(i);
                self.ouverte.insert(n.min(self.ouverte.len()), x);
            }
        } else if let Some(i) = self.fermee.iter().position(|x| *x == w) {
            self.fermee.remove(i);
            self.fermee.insert(n.min(self.fermee.len()), w);
        }
        self.tenir(avant);
    }
    fn tenir(&mut self, avant: Pilule) -> bool {
        let tient = self.rangees() <= RANGEES;
        if !tient {
            *self = avant;
        }
        tient
    }
    /// Ses cases dans l'éditeur, sur cette largeur : ce qui est montré d'abord, comme à l'écran, puis ce qui peut s'ajouter.
    pub fn cases(&self, ouverte: bool, l: f32) -> Vec<(Widget, bool, Rect)> {
        let case = |colonnes: usize, c: usize, r: usize, large: bool| {
            let q = (l - JOUR * (colonnes - 1) as f32) / colonnes as f32;
            rect(c as f32 * (q + JOUR), r as f32 * PAS, if large { l } else { q }, PAS - JOUR + 1.0)
        };
        let montres = self.liste(ouverte);
        let mut v: Vec<(Widget, bool, Rect)> = if ouverte { ranger(&self.ouverte).into_iter().zip(&self.ouverte).map(|((c, r, large), x)| (x.0, true, case(2, c, r, large))).collect() } else { montres.iter().enumerate().map(|(n, w)| (*w, true, case(3, n % 3, n / 3, false))).collect() };
        // Une rangée libre au moins : il y a toujours où lâcher le premier.
        let bas = if ouverte { self.rangees().max(1) } else { montres.len().div_ceil(3).max(1) };
        let reste = Widget::TOUS.into_iter().filter(|w| (ouverte || w.se_ferme()) && !montres.contains(w));
        v.extend(reste.enumerate().map(|(n, w)| (w, false, case(3, n % 3, bas + n / 3, false))));
        v
    }
    pub fn haut(&self, ouverte: bool) -> f32 {
        self.cases(ouverte, 300.0).iter().map(|c| c.2.bottom()).fold(PAS, f32::max) + 8.0
    }
    /// À quelle place tomberait un élément lâché ici, sans le compter, lui. Rien : hors de ce qui est montré.
    pub fn viser(&self, ouverte: bool, sauf: Widget, l: f32, x: f32, y: f32) -> Option<usize> {
        let mut sans = self.clone();
        sans.fermee.retain(|w| *w != sauf);
        sans.ouverte.retain(|w| w.0 != sauf);
        let cases: Vec<Rect> = sans.cases(ouverte, l).into_iter().filter(|c| c.1).map(|c| c.2).collect();
        // Une rangée de plus : on peut le poser après le dernier.
        let bas = cases.iter().map(|c| c.bottom()).fold(0.0, f32::max) + PAS;
        if !(-14.0..=l + 14.0).contains(&x) || !(-14.0..=bas).contains(&y) {
            return None;
        }
        let loin = |c: &Rect| (c.x - x).max(x - c.right()).max(0.0) + 2.0 * (c.y - y).max(y - c.bottom()).max(0.0);
        let Some((n, c)) = cases.iter().enumerate().min_by(|a, b| loin(a.1).total_cmp(&loin(b.1))) else { return Some(0) };
        Some(n + if c.w > l * 0.6 { y > c.cy() } else { x > c.cx() } as usize)
    }
    fn rangees(&self) -> usize {
        ranger(&self.ouverte).last().map_or(0, |x| x.1 + 1)
    }
}
/// Où va chaque tuile : colonne (0 ou 1), rangée, et si elle prend toute la largeur. Une tuile seule sur sa rangée s'élargit : jamais de trou.
pub fn ranger(v: &[(Widget, bool)]) -> Vec<(usize, usize, bool)> {
    let mut r: Vec<(usize, usize, bool)> = vec![];
    let (mut colonne, mut rangee) = (0, 0);
    for (n, (_, large)) in v.iter().enumerate() {
        let seule = colonne == 0 && v.get(n + 1).is_none_or(|x| x.1);
        let large = *large || seule;
        r.push((colonne, rangee, large));
        if large || colonne == 1 {
            (colonne, rangee) = (0, rangee + 1);
        } else {
            colonne = 1;
        }
    }
    r
}

#[cfg(test)]
mod essais {
    use super::*;
    fn de(t: &str) -> Pilule {
        Pilule::depuis(&|k| t.lines().find_map(|l| l.split_once('=').filter(|x| x.0 == k).map(|x| x.1.to_string())))
    }
    #[test]
    fn aller_et_retour() {
        let p = Pilule::default();
        assert_eq!(de(&p.texte()), p);
        assert_eq!(de("PiluleFermee=\nPiluleOuverte=Rien,Volume+,Volume,Heure\n"), Pilule { fermee: vec![], ouverte: vec![(Volume, true), (Heure, false)] });
    }
    #[test]
    fn reprend_les_choix_d_avant() {
        assert_eq!(de("PMusique=1\nPChaleur=0\nPCasque=1\nPVolume=1\n").fermee, [Musique, Batteries, Volume, Micro, Eveil]);
    }
    #[test]
    fn jamais_de_trou() {
        assert_eq!(ranger(&[(Volume, false), (Micro, false), (Heure, false), (Musique, true), (Eveil, false)]), [(0, 0, false), (1, 0, false), (0, 1, true), (0, 2, true), (0, 3, true)]);
    }
    #[test]
    fn viser_une_place() {
        let p = Pilule { fermee: vec![Volume, Heure], ouverte: vec![(Volume, false), (Micro, false), (Musique, true)] };
        let l = 404.0;
        assert_eq!([p.viser(true, Heure, l, 10.0, 10.0), p.viser(true, Heure, l, 190.0, 10.0), p.viser(true, Heure, l, 390.0, 10.0), p.viser(true, Heure, l, 10.0, 30.0), p.viser(true, Heure, l, 10.0, 48.0)], [Some(0), Some(1), Some(2), Some(2), Some(3)]);
        assert_eq!((p.viser(true, Heure, l, 10.0, 200.0), p.viser(true, Heure, l, -40.0, 10.0)), (None, None), "dehors");
        assert_eq!(p.viser(false, Volume, l, 5.0, 5.0), Some(0));
        // Rien ne se chevauche dans l'éditeur, et tout y est une fois.
        for o in [true, false] {
            let c = Pilule::default().cases(o, l);
            assert_eq!(c.len(), Widget::TOUS.into_iter().filter(|w| o || w.se_ferme()).count());
            assert!(c.iter().enumerate().all(|(i, a)| c[i + 1..].iter().all(|b| a.2.right() <= b.2.x || b.2.right() <= a.2.x || a.2.bottom() <= b.2.y || b.2.bottom() <= a.2.y)));
        }
    }
    #[test]
    fn ranger_retirer_remettre() {
        let mut p = Pilule::default();
        p.deplacer(true, Musique, 0);
        assert_eq!(p.ouverte[0], (Musique, true));
        assert!(p.basculer(true, Musique) && !p.a(true, Musique));
        // Tout en large ne tient pas : la dernière demande est refusée.
        let mut refus = 0;
        for w in Widget::TOUS {
            if !p.a(true, w) {
                refus += !p.basculer(true, w) as usize;
            }
        }
        assert!(ranger(&p.ouverte).iter().all(|x| x.1 < RANGEES), "{:?} {refus}", p.ouverte);
        assert!(Widget::TOUS.into_iter().filter(|w| p.a(true, *w)).all(|w| p.clone().elargir(w) || p.rangees() == RANGEES));
    }
}
