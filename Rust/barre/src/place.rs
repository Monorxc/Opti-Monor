//! Où va chaque élément, et ce qui passe derrière « … » quand la place manque. Un calcul sans rien de Windows : il s'essaie sur toutes les largeurs.
use crate::reglages::{Cote, Genre};

/// Sous les programmes, une icône ne se serre pas davantage, en unités.
pub const PAS_MINI: f32 = 28.0;
/// Quand il ne reste plus rien de moins utile à replier, autant de programmes restent quand même sur la barre.
const AU_MOINS: usize = 6;

/// Un élément dans l'ordre de la barre, en pixels. Largeur zéro : il n'a rien à montrer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Element {
    pub genre: Genre,
    pub cote: Cote,
    pub colle: bool,
    pub large: f32,
    /// Sa largeur réduite ; la même s'il ne se réduit pas.
    pub petit: f32,
    /// Ce qui lui a été retiré de chaque côté pour le serrer contre ses voisins : rendu au bout de l'îlot.
    pub creux: f32,
}
/// La barre où tout doit tenir, en pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Regle {
    pub dim: f32,
    /// Aux deux bouts, entre deux îlots, et ce que gagnent deux éléments du même îlot.
    pub bord: f32,
    pub jour: f32,
    pub serre: f32,
    /// Un seul îlot de chaque côté.
    pub uni: bool,
    /// `Champ::Centre` : zéro, chaque groupe de son côté.
    pub centre: i32,
}
/// Un groupe d'îlots : ceux qu'il porte, où il commence, et le point qu'il garde quand sa largeur change.
pub type Groupe = (Vec<Vec<Genre>>, f32, f32);

impl Regle {
    /// Les îlots d'un côté : ce qui est collé à celui d'avant va dans le même.
    fn iles(&self, e: &[Element], c: Option<Cote>) -> Vec<Vec<Genre>> {
        let mut v: Vec<Vec<Genre>> = vec![];
        let mut coupe = true;
        for p in e.iter().filter(|p| c.is_none_or(|c| p.cote == c)) {
            coupe |= !p.colle;
            if p.large == 0.0 {
                continue;
            }
            match v.last_mut() {
                Some(i) if self.uni || !coupe => i.push(p.genre),
                _ => v.push(vec![p.genre]),
            }
            coupe = false;
        }
        v
    }
    fn large(&self, e: &[Element], ile: &[Genre]) -> f32 {
        let creux = |g: Option<&Genre>| g.and_then(|g| e.iter().find(|e| e.genre == *g)).map_or(0.0, |e| e.creux);
        e.iter().filter(|e| ile.contains(&e.genre)).map(|e| e.large).sum::<f32>() + self.serre * ile.len().saturating_sub(1) as f32 + creux(ile.first()) + creux(ile.last())
    }
    fn somme(&self, e: &[Element], iles: &[Vec<Genre>]) -> f32 {
        iles.iter().map(|i| self.large(e, i)).sum::<f32>() + self.jour * iles.len().saturating_sub(1) as f32
    }
    /// La place que tout prend, côte à côte.
    fn en_tout(&self, e: &[Element]) -> f32 {
        if self.centre != 0 {
            return self.somme(e, &self.iles(e, None));
        }
        let l: Vec<f32> = [Cote::Gauche, Cote::Milieu, Cote::Droite].iter().map(|c| self.somme(e, &self.iles(e, Some(*c)))).filter(|l| *l > 0.0).collect();
        l.iter().sum::<f32>() + self.jour * l.len().saturating_sub(1) as f32
    }
    /// Où va chaque groupe. Tout ce que `replier` a gardé tient : aucun n'en touche un autre.
    pub fn groupes(&self, e: &[Element]) -> Vec<Groupe> {
        if self.centre != 0 {
            let tous = self.iles(e, None);
            let libre = self.dim - self.somme(e, &tous);
            let (x, ancre) = [(libre / 2.0, 0.5), (self.bord, 0.0), (libre - self.bord, 1.0)][(self.centre as usize - 1).min(2)];
            return vec![(tous, x.max(self.bord), ancre)];
        }
        let [g, m, d] = [Cote::Gauche, Cote::Milieu, Cote::Droite].map(|c| self.iles(e, Some(c)));
        let droite = self.dim - self.bord - self.somme(e, &d);
        let (debut, fin) = (if g.is_empty() { self.bord } else { self.bord + self.somme(e, &g) + self.jour }, if d.is_empty() { droite } else { droite - self.jour });
        // Le groupe du milieu est au milieu de l'écran, sauf si un autre y arrive déjà.
        // L'îlot des programmes, lui, est juste au milieu : la musique qui arrive à côté ne le pousse pas.
        let mut centre = self.somme(e, &m) / 2.0;
        let mut x = 0.0;
        for i in &m {
            let l = self.large(e, i);
            if i.contains(&Genre::Programmes) {
                centre = x + l / 2.0;
            }
            x += l + self.jour;
        }
        let milieu = (self.dim / 2.0 - centre).min(fin - self.somme(e, &m)).max(debut);
        vec![(g, self.bord, 0.0), (m, milieu, 0.5), (d, droite, 1.0)]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Effort {
    Reduire(Genre),
    Replier(Genre),
}
use Effort::*;
/// Ce qu'on cède, dans l'ordre : d'abord les textes et les chiffres, puis les boutons qui ont un raccourci.
/// L'heure et le logo de Windows n'y sont pas : ils restent toujours.
const EFFORTS: [Effort; 19] = [
    Replier(Genre::Fenetre),
    Reduire(Genre::Musique),
    Reduire(Genre::Batteries),
    Replier(Genre::Systeme),
    Replier(Genre::Langue),
    Replier(Genre::Cles),
    Replier(Genre::Bureau),
    Replier(Genre::Taches),
    Replier(Genre::Mode),
    Replier(Genre::Batteries),
    Replier(Genre::Musique),
    Replier(Genre::Avis),
    Replier(Genre::Bureaux),
    Replier(Genre::Micro),
    Replier(Genre::Reseau),
    Replier(Genre::Son),
    Replier(Genre::Pilule),
    Replier(Genre::Recherche),
    // Rien à céder de plus : les programmes sont les derniers à perdre leur place.
    Reduire(Genre::Programmes),
];
/// Les autres comptent autant que les derniers programmes d'une longue liste.
const SOUPLES: usize = 9;

/// Ce qui ne tient pas, et la place qui reste.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Tenue {
    /// Derrière « … ».
    pub replies: Vec<Genre>,
    /// Sur la barre, en plus court.
    pub reduits: Vec<Genre>,
    /// Pour l'îlot des programmes, en pixels.
    pub libre: f32,
}
/// « … » se met au début du côté droit : c'est là que Windows range aussi ce qui déborde.
pub fn avec_le_reste(mut e: Vec<Element>, large: f32) -> Vec<Element> {
    let n = e.iter().position(|e| e.cote == Cote::Droite).unwrap_or(e.len());
    e.insert(n, Element { genre: Genre::Reste, cote: Cote::Droite, colle: false, large, petit: large, creux: 0.0 });
    e
}
/// Choisit ce qui reste à l'écran. `programmes` : combien, et la largeur de leur îlot pour `n` d'entre eux, au plus serré.
/// `reste` : la largeur du bouton « … ».
pub fn replier(e: &[Element], programmes: usize, serres: &dyn Fn(usize) -> f32, reste: f32, r: &Regle) -> Tenue {
    let place = r.dim - 2.0 * r.bord;
    // Ce qu'il reste aux programmes avec ces efforts, si `n` d'entre eux tiennent.
    let essayer = |efforts: &[Effort], n: usize| -> Option<f32> {
        let mut plie = n < programmes;
        let mut v: Vec<Element> = e
            .iter()
            .map(|e| {
                let mut x = *e;
                if e.genre == Genre::Programmes {
                    x.large = if n > 0 { serres(n) } else { 0.0 };
                } else if efforts.contains(&Replier(e.genre)) {
                    plie |= e.large > 0.0;
                    x.large = 0.0;
                } else if efforts.contains(&Reduire(e.genre)) {
                    x.large = e.petit;
                }
                x
            })
            .collect();
        if plie {
            v = avec_le_reste(v, reste);
        }
        let tout = r.en_tout(&v);
        (tout <= place).then(|| place - tout + if n > 0 { serres(n) } else { 0.0 })
    };
    let rendre = |efforts: &[Effort], libre: f32| Tenue {
        replies: e.iter().filter(|e| e.large > 0.0 && efforts.contains(&Replier(e.genre))).map(|e| e.genre).collect(),
        reduits: e.iter().filter(|e| e.large > e.petit && efforts.contains(&Reduire(e.genre)) && !efforts.contains(&Replier(e.genre))).map(|e| e.genre).collect(),
        libre,
    };
    for combien in 0..=EFFORTS.len() {
        let vises = if combien < SOUPLES { programmes } else if combien < EFFORTS.len() { programmes.min(AU_MOINS) } else { programmes.min(1) };
        let mut efforts = EFFORTS[..combien].to_vec();
        if essayer(&efforts, vises).is_none() {
            continue;
        }
        // Autant de programmes que la place le permet.
        let n = (vises..=programmes).rev().find(|n| essayer(&efforts, *n).is_some()).unwrap_or(vises);
        // Un gros élément replié en libère parfois assez pour un plus petit : ce qui compte le plus revient d'abord.
        for x in EFFORTS[..combien].iter().rev() {
            let sans: Vec<Effort> = efforts.iter().copied().filter(|y| y != x).collect();
            if essayer(&sans, n).is_some() {
                efforts = sans;
            }
        }
        return rendre(&efforts, essayer(&efforts, n).unwrap_or(0.0));
    }
    // Même le minimum ne tient pas : un écran plus étroit qu'un téléphone.
    rendre(&EFFORTS, 0.0)
}

/// Où s'ouvre un panneau : son bord gauche à l'écran, puis le milieu et la largeur de la forme dont il part, à l'écran aussi.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ouverture {
    pub x: f32,
    pub depuis: (f32, f32),
}
/// `bouton` : son bord gauche et sa largeur ; `ecran` : pareil. `au_milieu` : le bouton est dans le groupe du milieu de la barre, le panneau se met
/// alors juste au milieu de l'écran. Sinon, au milieu de son bouton. `bord` : ce qu'il laisse aux deux bouts de l'écran.
pub fn ouvrir_au_dessus(bouton: (f32, f32), large: f32, ecran: (f32, f32), au_milieu: bool, bord: f32) -> Ouverture {
    let vise = bouton.0 + bouton.1 / 2.0;
    let milieu = ecran.0 + ecran.1 / 2.0;
    let voulu = if au_milieu { milieu } else { vise } - large / 2.0;
    let x = crate::panneau::entre(voulu, ecran.0 + bord, ecran.0 + ecran.1 - bord - large).round();
    let depuis = if au_milieu {
        // Il s'ouvre autant d'un côté que de l'autre : la forme de départ est centrée sur lui, assez large pour couvrir le bouton.
        let c = x + large / 2.0;
        (c, (2.0 * (vise - c).abs() + bouton.1).min(large))
    } else {
        let l = bouton.1.min(large);
        (crate::panneau::entre(vise, x + l / 2.0, x + large - l / 2.0), l)
    };
    Ouverture { x, depuis }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::barre::planifier;
    use crate::reglages::Reglages;
    use std::collections::HashSet;
    use std::path::PathBuf;

    /// Les largeurs d'une barre bien remplie, en unités, mesurées sur les captures : normale, puis réduite.
    fn largeurs(g: Genre, piles: usize) -> (f32, f32) {
        let batteries = |n: usize| n as f32 * 31.0 + n.saturating_sub(1) as f32 * 7.0 + 22.0;
        match g {
            Genre::Musique => (198.0, 122.0),
            Genre::Systeme => (104.0, 104.0),
            Genre::Batteries if piles == 0 => (0.0, 0.0),
            Genre::Batteries => (batteries(piles), batteries(1)),
            Genre::Pilule => (139.0, 139.0),
            Genre::Avis => (118.0, 118.0),
            Genre::Langue => (46.0, 46.0),
            Genre::Heure => (81.0, 81.0),
            Genre::Fenetre => (260.0, 260.0),
            Genre::Mode => (44.0, 44.0),
            _ => (40.0, 40.0),
        }
    }
    struct Ecran {
        /// En pixels.
        l: f32,
        k: f32,
    }
    /// Range tout comme la barre le fait, et vérifie. Rend ce qui est replié et combien de programmes sont montrés.
    fn verifier(e: &Ecran, r: &Reglages, programmes: usize, piles: usize, cote: f32, serre: f32) -> (Tenue, usize) {
        use crate::reglages::Champ;
        let k = e.k;
        let collee = r.oui(Champ::Colle);
        let (jour, bord) = if collee { (4.0, 6.0) } else { (r.de(Champ::Jour) as f32, 12.0) };
        let regle = Regle { dim: e.l, bord: bord * k, jour: jour * k, serre: if collee { 0.0 } else { (-7.0 * k).round() }, uni: r.oui(Champ::Reunis), centre: r.de(Champ::Centre) };
        let px = |u: f32| (u * k).round();
        let elements: Vec<Element> = r
            .ilots
            .iter()
            .map(|p| {
                let (a, b) = if p.montre && p.genre != Genre::Programmes { largeurs(p.genre, piles) } else { (0.0, 0.0) };
                // Une fois sur deux, les petites icônes sont serrées.
                let creux = if a > 0.0 && programmes % 2 == 1 && matches!(p.genre, Genre::Son | Genre::Reseau | Genre::Avis) { px(8.0) } else { 0.0 };
                Element { genre: p.genre, cote: p.cote, colle: p.colle, large: px(a) - 2.0 * creux, petit: px(b) - 2.0 * creux, creux }
            })
            .collect();
        let programmes = if r.pose(Genre::Programmes).montre { programmes } else { 0 };
        let pas = PAS_MINI.min(cote + serre);
        let t = replier(&elements, programmes, &|n| ((20.0 + pas * n as f32) * k).ceil() + 1.0, px(66.0), &regle);
        let plan = planifier(&vec![0.0; programmes], cote, serre, 150.0, t.libre / k);
        let vus = plan.cases.len();
        let qui = format!("{} px à {} %, {programmes} programmes, {piles} batteries, {}", e.l, k * 100.0, r.texte().lines().find(|l| l.starts_with("Ilots=")).unwrap_or(""));
        assert!(vus == programmes || vus < programmes && vus > 0, "{qui}");
        assert!(plan.pas >= pas - 0.01, "{qui} : icônes trop serrées, {}", plan.pas);
        let mut v: Vec<Element> = elements
            .iter()
            .map(|e| {
                let large = if e.genre == Genre::Programmes { px(plan.largeur) } else if t.replies.contains(&e.genre) { 0.0 } else if t.reduits.contains(&e.genre) { e.petit } else { e.large };
                Element { large, ..*e }
            })
            .collect();
        let deborde = !t.replies.is_empty() || vus < programmes;
        if deborde {
            v = avec_le_reste(v, px(66.0));
        }
        // Le vrai placement : rien ne se touche, rien ne sort.
        let mut places: Vec<(f32, f32, Vec<Genre>)> = vec![];
        for (iles, mut x, _) in regle.groupes(&v) {
            for i in iles {
                let l = regle.large(&v, &i);
                places.push((x, x + l, i));
                x += l + regle.jour;
            }
        }
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        for p in places.windows(2) {
            assert!(p[1].0 - p[0].1 >= regle.jour - 1.5, "{qui} : {:?} touche {:?}", p[0], p[1]);
        }
        if let (Some(a), Some(b)) = (places.first(), places.last()) {
            assert!(a.0 >= regle.bord - 1.5 && b.1 <= e.l - regle.bord + 1.5, "{qui} : {places:?}");
        }
        // Tout est quelque part, une seule fois.
        let vus_ici: HashSet<Genre> = places.iter().flat_map(|p| p.2.iter().copied()).collect();
        for e in elements.iter().filter(|e| e.large > 0.0) {
            assert!(vus_ici.contains(&e.genre) != t.replies.contains(&e.genre), "{qui} : {:?} perdu ou en double", e.genre);
            assert!(!matches!(e.genre, Genre::Heure | Genre::Demarrer) || vus_ici.contains(&e.genre), "{qui} : {:?} doit rester", e.genre);
        }
        assert!(deborde == vus_ici.contains(&Genre::Reste), "{qui}");
        (t, vus)
    }
    fn de(t: &str) -> Reglages {
        Reglages::depuis(&format!("Version=8\n{t}"), PathBuf::new())
    }
    /// Les réglages de l'écran où les programmes passaient sous les chiffres et les batteries.
    const SIENS: &str = "Jour=10\nCentre=0\nTous=1\nIlots=-g:Recherche,-+g:Taches,-+g:Bureau,-+g:Mode,g:Musique,-g:Fenetre,m:Demarrer,+m:Programmes,d:Systeme,+d:Batteries,d:Pilule,d:Avis,d:Cles,+d:Micro,+d:Langue,+d:Reseau,+d:Son,d:Heure\n";
    const LARGEURS: [f32; 12] = [1080.0, 1200.0, 1280.0, 1366.0, 1440.0, 1600.0, 1680.0, 1920.0, 2160.0, 2560.0, 3440.0, 3840.0];

    #[test]
    fn son_cas() {
        for r in [de(SIENS), de(&SIENS.replace("-g:Recherche,-+g:Taches,-+g:Bureau,-+g:Mode", "g:Recherche,+g:Taches,-+g:Bureau,+g:Mode"))] {
            for l in [2560.0, 1920.0, 1440.0, 1080.0] {
                for n in 5..=20 {
                    let (t, vus) = verifier(&Ecran { l, k: 1.0 }, &r, n, 3, 20.0, 10.0);
                    if l == 2560.0 || l == 1920.0 && n <= 14 {
                        assert!(t.replies.is_empty() && t.reduits.is_empty() && vus == n, "il y a la place, elle sert : {l} {n} {t:?}");
                    }
                    assert!(vus >= n.min(AU_MOINS), "{l} {n} : {vus} programmes montrés");
                }
            }
        }
    }
    #[test]
    fn toutes_les_largeurs() {
        let mut r = vec![de(""), de(SIENS), de("Centre=1\n"), de("Centre=2\nJour=24\n"), de("Centre=3\n"), de("Reunis=1\n"), de("Colle=1\n"), de("Colle=1\nReunis=1\nJour=2\n")];
        r.extend(crate::dispositions::PRETES.iter().map(|p| de(p.1)));
        for r in &r {
            for l in LARGEURS {
                for k in [1.0, 1.25, 1.5, 1.75, 2.0] {
                    for n in [0, 1, 3, 8, 13, 20, 34, 60] {
                        for (piles, cote, serre) in [(0, 24.0, 12.0), (3, 20.0, 10.0), (6, 44.0, 30.0), (3, 14.0, 2.0)] {
                            verifier(&Ecran { l, k }, r, n, piles, cote, serre);
                        }
                    }
                }
            }
        }
    }
    /// Des ordres, des côtés et des éléments montrés au hasard, toujours les mêmes d'un essai à l'autre.
    #[test]
    fn tous_les_ordres() {
        let mut graine = 7u32;
        let mut hasard = |n: usize| {
            graine = graine.wrapping_mul(1664525).wrapping_add(1013904223);
            (graine >> 16) as usize % n
        };
        for _ in 0..4000 {
            let mut g = Genre::TOUS.to_vec();
            (0..g.len()).for_each(|i| g.swap(i, hasard(Genre::TOUS.len())));
            let mut cotes: Vec<&str> = g.iter().map(|_| ["g", "m", "d"][hasard(3)]).collect();
            cotes.sort_by_key(|c| ["g", "m", "d"].iter().position(|x| x == c));
            let l: Vec<String> = g.iter().zip(cotes).map(|(g, c)| format!("{}{}{c}:{g:?}", if hasard(5) == 0 { "-" } else { "" }, if hasard(2) == 0 { "+" } else { "" })).collect();
            let r = de(&format!("Centre={}\nReunis={}\nColle={}\nJour={}\nIlots={}\n", if hasard(3) == 0 { hasard(4) } else { 0 }, (hasard(5) == 0) as i32, (hasard(4) == 0) as i32, 2 + hasard(22), l.join(",")));
            let e = Ecran { l: 800.0 + hasard(3100) as f32, k: [1.0, 1.25, 1.5, 1.75, 2.0][hasard(5)] };
            verifier(&e, &r, hasard(45), hasard(6), 14.0 + hasard(31) as f32, 2.0 + hasard(29) as f32);
        }
    }
    /// L'écran passe de couché à debout, puis revient : rien ne reste replié pour rien.
    #[test]
    fn couche_puis_debout() {
        let r = de(SIENS);
        let voir = |l: f32| verifier(&Ecran { l, k: 1.0 }, &r, 12, 3, 20.0, 10.0);
        let avant = voir(1920.0);
        let debout = voir(1080.0);
        assert!(avant.0.replies.is_empty() && !debout.0.replies.is_empty() && debout.1 >= AU_MOINS, "{debout:?}");
        assert_eq!(voir(1920.0), avant);
    }
    /// Autant de chaque côté : du bouton, ou de l'écran quand le bouton est dans le groupe du milieu.
    #[test]
    fn un_panneau_s_ouvre_au_milieu() {
        for (gauche, l) in [(0.0, 2560.0), (-1920.0, 1920.0), (-1080.0, 1080.0), (2560.0, 1366.0)] {
            for k in [1.0f32, 1.25, 1.5] {
                let large = (560.0 * k).round();
                for part in 0..=40 {
                    let b = (gauche + (l - 44.0 * k) * part as f32 / 40.0, 44.0 * k);
                    for au_milieu in [true, false] {
                        let o = ouvrir_au_dessus(b, large, (gauche, l), au_milieu, 12.0 * k);
                        let (g, d) = (o.x - gauche, gauche + l - o.x - large);
                        let (dg, dd) = (o.depuis.0 - o.depuis.1 / 2.0 - o.x, o.x + large - o.depuis.0 - o.depuis.1 / 2.0);
                        assert!(g >= 12.0 * k - 1.0 && d >= 12.0 * k - 1.0 && dg >= -0.6 && dd >= -0.6, "{b:?} {o:?}");
                        if au_milieu {
                            assert!((g - d).abs() <= 1.0 && (dg - dd).abs() <= 1.0, "écart de {} à l'écran, de {} au départ", g - d, dg - dd);
                        } else if g > 12.0 * k + 1.0 && d > 12.0 * k + 1.0 {
                            let (bg, bd) = (b.0 - o.x, o.x + large - b.0 - b.1);
                            assert!((bg - bd).abs() <= 1.0 && (dg - dd).abs() <= 1.0, "écart de {} autour du bouton", bg - bd);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn au_milieu_quand_il_y_a_la_place() {
        let r = Regle { dim: 1000.0, bord: 12.0, jour: 10.0, serre: -7.0, uni: false, centre: 0 };
        let e = |genre, cote, large| Element { genre, cote, colle: false, large, petit: large, creux: 0.0 };
        let v = [e(Genre::Recherche, Cote::Gauche, 100.0), e(Genre::Programmes, Cote::Milieu, 200.0), e(Genre::Heure, Cote::Droite, 80.0)];
        assert_eq!(r.groupes(&v).iter().map(|g| g.1).collect::<Vec<_>>(), [12.0, 400.0, 908.0]);
        // Un groupe vide ne garde pas de place.
        let v = [e(Genre::Programmes, Cote::Milieu, 976.0)];
        assert_eq!(r.groupes(&v)[1].1, 12.0);
    }
}
