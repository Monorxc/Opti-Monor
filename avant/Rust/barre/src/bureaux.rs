//! Les bureaux virtuels, quand l'Explorateur n'est plus là : ceux de Windows partent avec lui. Les nôtres cachent les fenêtres des autres bureaux et les
//! remontrent (voir `cachette`, qui veille à n'en perdre aucune). Ici, les règles seulement : quelle fenêtre est où, et ce qu'il faut cacher ou
//! montrer. Elles passent par `Monde`, et s'essaient sans Windows ; `bureaux_ici` les relie aux vraies fenêtres.
//!
//! Ne sont jamais cachées : une fenêtre réduite (elle n'est plus à l'écran, il suffit de ne pas la montrer dans la barre), un plein écran, un
//! programme figé, un programme administrateur. Dans le doute, une fenêtre reste visible partout.
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Au-delà, les cases de la barre ne tiendraient plus.
pub const AU_PLUS: usize = 9;
/// Une demande à une fenêtre n'est pas toujours suivie tout de suite.
const SUIVIE: Duration = Duration::from_millis(1500);
/// Juste après un changement, la fenêtre d'avant est parfois encore devant.
const CALME: Duration = Duration::from_millis(400);
/// Le temps laissé à une fenêtre qui se remontre pour passer devant.
const GRACE: Duration = Duration::from_millis(400);

/// Une fenêtre comme Windows la décrit. La liste va de la plus haute à la plus basse, cachées comprises.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vue {
    pub f: isize,
    /// Celle à qui elle appartient au bout du compte ; elle-même si elle est seule. Elles vont ensemble d'un bureau à l'autre.
    pub chef: isize,
    pub fil: u32,
    pub visible: bool,
    pub reduite: bool,
    /// Alt + Tab la montrerait, si elle était visible.
    pub compte: bool,
    /// Elle occupe tout son écran.
    pub plein: bool,
    pub figee: bool,
}
pub trait Monde {
    fn fenetres(&mut self) -> Vec<Vue>;
    /// Écrit sur le disque ce qui est caché, ou va l'être. Faux : rien ne doit être caché.
    fn noter(&mut self, v: &[isize]) -> bool;
    fn cacher(&mut self, f: isize) -> bool;
    fn montrer(&mut self, f: isize) -> bool;
    /// Elle s'est remontrée d'elle-même.
    fn oublier(&mut self, f: isize);
    fn devant(&self) -> isize;
    /// Donne le clavier ; 0 : au bureau.
    fn donner(&mut self, f: isize);
    fn la(&self) -> Instant;
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ou {
    Sur(usize),
    Partout,
}
use Ou::*;
#[derive(Clone, Copy, Debug)]
struct Cachee {
    chef: isize,
    quand: Instant,
    /// Vue cachée au moins une fois depuis : si elle est visible, c'est qu'elle s'est remontrée.
    vue: bool,
}
/// Pourquoi rien n'a changé.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refus {
    /// Un plein écran est devant, ou il n'y a rien à faire.
    Rien,
    /// La liste n'a pas pu s'écrire.
    Disque,
    /// Un programme administrateur, figé ou en plein écran : sa fenêtre reste où elle est.
    Fenetre,
    /// Autant de bureaux que possible.
    Trop,
}
#[derive(Clone, Debug)]
pub struct Bureaux {
    nombre: usize,
    ici: usize,
    /// Le bureau de chaque groupe, et le fil de sa fenêtre : un numéro repris par une autre se voit.
    ou: HashMap<isize, (u32, Ou)>,
    cachees: HashMap<isize, Cachee>,
    /// Les groupes d'un autre bureau qui n'ont pas pu être cachés : visibles partout jusqu'au prochain changement.
    laissees: HashSet<isize>,
    /// Celles qui viennent de se remontrer, par chef : un programme se montre d'abord, et passe devant juste après.
    arrivees: HashMap<isize, Instant>,
    /// Les fenêtres d'un autre bureau, cachées ou réduites : ni la barre ni Alt + Tab ne les montrent.
    ailleurs: HashSet<isize>,
    /// Quand le bureau a changé, et la fenêtre qui était devant.
    change: Option<(Instant, isize)>,
    /// Quelque chose était trop récent pour être jugé : à relire un peu plus tard.
    pub a_revoir: bool,
}
impl Default for Bureaux {
    fn default() -> Self {
        Bureaux { nombre: 1, ici: 0, ou: HashMap::new(), cachees: HashMap::new(), laissees: HashSet::new(), arrivees: HashMap::new(), ailleurs: HashSet::new(), change: None, a_revoir: false }
    }
}

impl Bureaux {
    pub fn nombre(&self) -> usize {
        self.nombre
    }
    pub fn ici(&self) -> usize {
        self.ici
    }
    pub fn ailleurs(&self) -> &HashSet<isize> {
        &self.ailleurs
    }
    pub fn cachees(&self) -> usize {
        self.cachees.len()
    }
    pub fn de(&self, chef: isize) -> Ou {
        self.ou.get(&chef).map_or(Sur(self.ici), |o| o.1)
    }
    fn autre(&self, x: &Vue) -> bool {
        matches!(self.ou.get(&x.chef), Some((_, Sur(n))) if *n != self.ici)
    }

    // ---------------------------------------------------------------- Suivre ------

    /// Relit les fenêtres : les neuves sont de ce bureau, celles qui reviennent d'elles-mêmes aussi ; une qui passe devant nous emmène au sien.
    /// Vrai si ce que montre la barre a changé. Avec un seul bureau, il n'y a rien à savoir.
    pub fn regarder(&mut self, m: &mut dyn Monde) -> bool {
        self.a_revoir = false;
        if self.nombre < 2 && self.cachees.is_empty() {
            return false;
        }
        let v = m.fenetres();
        let avant = (self.ici, self.ailleurs.clone());
        if let Some(n) = self.suivre(m, &v) {
            let ancien = std::mem::replace(&mut self.ici, n);
            if self.ranger(m, &v, None, true).is_err() {
                self.ici = ancien;
            }
        }
        self.recompter(&v);
        avant != (self.ici, self.ailleurs.clone())
    }
    /// Les fenêtres neuves sont de ce bureau, celles qui ont disparu sont oubliées.
    fn accueillir(&mut self, v: &[Vue]) {
        let par: HashMap<isize, &Vue> = v.iter().map(|x| (x.f, x)).collect();
        self.ou.retain(|chef, o| par.get(chef).is_some_and(|x| x.fil == o.0));
        self.cachees.retain(|f, c| par.get(f).is_some_and(|x| x.chef == c.chef));
        for x in v.iter().filter(|x| x.visible && x.compte) {
            let fil = par.get(&x.chef).map_or(x.fil, |c| c.fil);
            self.ou.entry(x.chef).or_insert((fil, Sur(self.ici)));
        }
    }
    /// Met la carte à jour. Rend le bureau où aller, si une fenêtre d'un autre est passée devant.
    fn suivre(&mut self, m: &mut dyn Monde, v: &[Vue]) -> Option<usize> {
        self.accueillir(v);
        let (la, devant) = (m.la(), m.devant());
        // Ce qui était devant au moment du changement l'est peut-être encore un instant.
        let calme = self.change.is_none_or(|(t, f)| la - t > if f == devant { SUIVIE } else { CALME });
        let chef_devant = v.iter().find(|x| x.f == devant).map(|x| x.chef);
        let mut revenues = vec![];
        for x in v {
            let Some(c) = self.cachees.get_mut(&x.f) else { continue };
            if !x.visible {
                c.vue = true;
            } else if x.figee {
                // Elle n'a pas encore entendu. Elle le fera en se réveillant, et Windows le dira.
            } else if c.vue || la - c.quand > SUIVIE {
                revenues.push(x.f);
            } else {
                self.a_revoir = true;
            }
        }
        for f in &revenues {
            self.cachees.remove(f);
            m.oublier(*f);
        }
        let mut suivent = vec![];
        let mut arrivees = HashMap::new();
        for x in v.iter().filter(|x| x.visible && !x.reduite && !self.laissees.contains(&x.chef) && !self.cachees.contains_key(&x.f)) {
            let Some((_, Sur(n))) = self.ou.get(&x.chef).copied().filter(|_| self.autre(x)) else { continue };
            if x.f != x.chef && !revenues.contains(&x.f) && chef_devant != Some(x.chef) && self.cachees.values().any(|c| c.chef == x.chef) {
                // Une boîte ouverte par une fenêtre cachée : elle va avec elle.
                suivent.push(x.f);
            } else if !calme {
                self.a_revoir = true;
            } else if chef_devant == Some(x.chef) {
                return Some(n);
            } else if la - self.arrivees.get(&x.chef).copied().unwrap_or(la) < GRACE {
                arrivees.insert(x.chef, self.arrivees.get(&x.chef).copied().unwrap_or(la));
                self.a_revoir = true;
            } else {
                // Remontrée par son programme, sans passer devant : elle est maintenant ici, avec toute sa famille.
                self.ou.entry(x.chef).and_modify(|o| o.1 = Sur(self.ici));
            }
        }
        self.arrivees = arrivees;
        // Cachée, et pourtant devant : son programme a pris le clavier sans la montrer. Une figée encore à l'écran ne ramène personne.
        if v.iter().any(|x| x.f == devant && x.visible) {
        } else if let Some(Sur(n)) = self.cachees.get(&devant).map(|c| self.de(c.chef)) {
            if calme && n != self.ici {
                return Some(n);
            }
            self.a_revoir |= !calme;
        }
        let _ = self.ranger(m, v, Some(&suivent), false);
        // Celles qui ont disparu, ou qui sont revenues seules, quittent la liste.
        let restent: Vec<isize> = self.cachees.keys().copied().collect();
        m.noter(&restent);
        None
    }
    fn recompter(&mut self, v: &[Vue]) {
        self.ailleurs = v.iter().filter(|x| self.autre(x) && !self.laissees.contains(&x.chef)).map(|x| x.f).collect();
    }

    // -------------------------------------------------------- Cacher et montrer ------

    /// Met à l'écran ce que dit la carte. `seulement` : ne cacher que celles-là ; rien : toutes celles d'un autre bureau.
    /// `emmener` : le bureau vient de changer, la fenêtre la plus haute du nouveau reçoit le clavier.
    fn ranger(&mut self, m: &mut dyn Monde, v: &[Vue], seulement: Option<&[isize]>, emmener: bool) -> Result<(), Refus> {
        let laissees: HashSet<isize> = match seulement {
            Some(_) => self.laissees.clone(),
            None => v.iter().filter(|x| x.visible && !x.reduite && (x.plein || x.figee) && self.autre(x) && !self.cachees.contains_key(&x.f)).map(|x| x.chef).collect(),
        };
        // De la plus basse à la plus haute : elles se retrouvent dans le même ordre.
        let a_montrer: Vec<isize> = v.iter().rev().filter(|x| self.cachees.contains_key(&x.f) && !self.autre(x)).map(|x| x.f).collect();
        let a_cacher: Vec<&Vue> = v
            .iter()
            .filter(|x| x.visible && !x.reduite && self.autre(x) && !laissees.contains(&x.chef) && !self.cachees.contains_key(&x.f))
            .filter(|x| seulement.is_none_or(|s| s.contains(&x.f)))
            .collect();
        if a_montrer.is_empty() && a_cacher.is_empty() && !emmener {
            self.laissees = laissees;
            return Ok(());
        }
        // Écrit avant de cacher quoi que ce soit : si tout s'arrête là, tout sera remontré.
        let toutes: Vec<isize> = self.cachees.keys().copied().chain(a_cacher.iter().map(|x| x.f)).collect();
        if !a_cacher.is_empty() && !m.noter(&toutes) {
            return Err(Refus::Disque);
        }
        self.laissees = laissees;
        for f in &a_montrer {
            if m.montrer(*f) {
                self.cachees.remove(f);
            }
        }
        // Le clavier avant de cacher : sinon Windows le donnerait à n'importe laquelle.
        let devant = m.devant();
        let part = a_cacher.iter().any(|x| x.f == devant);
        let reste = v.iter().any(|x| x.f == devant && x.compte && !part && (x.visible || a_montrer.contains(&devant)));
        if part || emmener && !reste {
            let cachee = |x: &Vue| a_cacher.iter().any(|c| c.f == x.f) || self.cachees.contains_key(&x.f);
            let suivante = v.iter().find(|x| x.compte && !x.reduite && !x.figee && !cachee(x) && (x.visible || a_montrer.contains(&x.f)));
            m.donner(suivante.map_or(0, |x| x.f));
        }
        if emmener {
            self.change = Some((m.la(), devant));
        }
        for x in a_cacher {
            if self.laissees.contains(&x.chef) {
                continue; // une autre de la famille a refusé
            }
            if m.cacher(x.f) {
                self.cachees.insert(x.f, Cachee { chef: x.chef, quand: m.la(), vue: false });
            } else {
                // Administrateur : toute la famille reste visible.
                self.laissees.insert(x.chef);
                let famille: Vec<isize> = self.cachees.iter().filter(|c| c.1.chef == x.chef).map(|c| *c.0).collect();
                for f in famille {
                    if m.montrer(f) {
                        self.cachees.remove(&f);
                    }
                }
            }
        }
        let restent: Vec<isize> = self.cachees.keys().copied().collect();
        m.noter(&restent);
        Ok(())
    }
    /// Fait ce changement, ou rien du tout.
    fn tenter(&mut self, m: &mut dyn Monde, emmener: bool, faire: impl FnOnce(&mut Self, &[Vue]) -> Result<(), Refus>) -> Result<(), Refus> {
        let v = m.fenetres();
        let avant = self.clone();
        self.accueillir(&v);
        let r = faire(self, &v).and_then(|_| self.ranger(m, &v, None, emmener));
        if r.is_err() {
            *self = avant;
        }
        self.recompter(&v);
        r
    }

    // ------------------------------------------------------------ Ce qu'on demande ------

    /// Rien ne bouge par-dessus un plein écran.
    fn libre(m: &mut dyn Monde) -> Result<(), Refus> {
        let (v, d) = (m.fenetres(), m.devant());
        if v.iter().any(|x| x.f == d && x.plein && x.visible) { Err(Refus::Rien) } else { Ok(()) }
    }
    pub fn changer(&mut self, m: &mut dyn Monde, n: usize) -> Result<(), Refus> {
        if n >= self.nombre || n == self.ici {
            return Err(Refus::Rien);
        }
        Self::libre(m)?;
        self.tenter(m, true, |b, _| {
            b.ici = n;
            Ok(())
        })
    }
    /// Un bureau de plus, à la fin, et on y va.
    pub fn creer(&mut self, m: &mut dyn Monde) -> Result<(), Refus> {
        if self.nombre >= AU_PLUS {
            return Err(Refus::Trop);
        }
        Self::libre(m)?;
        self.tenter(m, true, |b, _| {
            b.nombre += 1;
            b.ici = b.nombre - 1;
            Ok(())
        })
    }
    /// Ferme un bureau : ses fenêtres passent sur celui d'avant, ou d'après s'il est le premier.
    pub fn fermer(&mut self, m: &mut dyn Monde, n: usize) -> Result<(), Refus> {
        if self.nombre < 2 || n >= self.nombre {
            return Err(Refus::Rien);
        }
        Self::libre(m)?;
        let ici = n == self.ici;
        self.tenter(m, ici, |b, _| {
            let voisin = if n > 0 { n - 1 } else { 0 };
            // Les numéros d'après descendent d'un ; le premier fermé, celui d'après prend sa place.
            let neuf = |x: usize| if x == n { voisin } else if x > n { x - 1 } else { x };
            b.ou.values_mut().for_each(|o| if let Sur(x) = o.1 { o.1 = Sur(neuf(x)) });
            b.ici = neuf(b.ici);
            b.nombre -= 1;
            Ok(())
        })
    }
    /// Envoie une fenêtre, et celles qui vont avec, sur un bureau ou sur tous. Le bureau juste après le dernier est créé.
    pub fn envoyer(&mut self, m: &mut dyn Monde, f: isize, vers: Ou) -> Result<(), Refus> {
        let n = if let Sur(n) = vers { n } else { 0 };
        if n > self.nombre {
            return Err(Refus::Rien);
        }
        if n >= AU_PLUS {
            return Err(Refus::Trop);
        }
        let mut chef = 0;
        self.tenter(m, false, |b, v| {
            let x = v.iter().find(|x| x.f == f).ok_or(Refus::Rien)?;
            chef = x.chef;
            if v.iter().any(|x| x.chef == chef && x.visible && (x.plein || x.figee)) {
                return Err(Refus::Fenetre);
            }
            b.nombre = b.nombre.max(n + 1);
            let fil = v.iter().find(|x| x.f == chef).map_or(x.fil, |c| c.fil);
            b.ou.insert(chef, (fil, vers));
            Ok(())
        })?;
        if self.laissees.contains(&chef) {
            // Administrateur : visible partout, et on le dit.
            self.ou.entry(chef).and_modify(|o| o.1 = Partout);
            return Err(Refus::Fenetre);
        }
        Ok(())
    }
    /// Emmène la fenêtre de devant sur un autre bureau, et y va avec elle : elle ne quitte pas l'écran.
    pub fn emporter(&mut self, m: &mut dyn Monde, n: usize) -> Result<(), Refus> {
        if n >= self.nombre || n == self.ici {
            return Err(Refus::Rien);
        }
        Self::libre(m)?;
        let devant = m.devant();
        self.tenter(m, true, |b, v| {
            let x = v.iter().find(|x| x.f == devant && x.visible).ok_or(Refus::Rien)?;
            let fil = v.iter().find(|c| c.f == x.chef).map_or(x.fil, |c| c.fil);
            b.ou.insert(x.chef, (fil, Sur(n)));
            b.ici = n;
            Ok(())
        })
    }
    /// Les bureaux que Windows avait, au moment où l'Explorateur part.
    pub fn reprendre(&mut self, m: &mut dyn Monde, nombre: usize, ici: usize, ou: &[(isize, usize)]) -> Result<(), Refus> {
        if self.nombre > 1 || nombre < 2 {
            return Err(Refus::Rien);
        }
        self.tenter(m, true, |b, v| {
            b.nombre = nombre.min(AU_PLUS);
            b.ici = ici.min(b.nombre - 1);
            // Rangées au départ sur le bureau d'ici : seules celles que Windows plaçait ailleurs changent.
            b.ou.values_mut().for_each(|o| o.1 = Sur(b.ici));
            for (f, n) in ou {
                if let Some(x) = v.iter().find(|x| x.f == *f && x.f == x.chef) {
                    b.ou.insert(x.f, (x.fil, Sur((*n).min(b.nombre - 1))));
                }
            }
            Ok(())
        })
    }
    /// Un seul bureau de nouveau, avec toutes les fenêtres.
    pub fn oublier(&mut self) {
        *self = Bureaux::default();
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Un faux Windows : des fenêtres, de la plus haute à la plus basse, qui obéissent tout de suite, plus tard ou pas du tout.
    struct Faux {
        v: Vec<Vue>,
        notees: Vec<isize>,
        disque: bool,
        refusent: Vec<isize>,
        /// Ce qui attend le réveil d'une fenêtre figée.
        attente: Vec<(isize, bool)>,
        devant: isize,
        la: Instant,
        /// Cachées par leur propre programme : les montrer serait une faute.
        siennes: Vec<isize>,
        ecritures: u32,
    }
    impl Faux {
        fn nouveau(n: isize) -> Faux {
            let v = (1..=n).map(|f| Vue { f, chef: f, fil: f as u32, visible: true, compte: true, ..Default::default() }).collect();
            Faux { v, notees: vec![], disque: true, refusent: vec![], attente: vec![], devant: 1, la: Instant::now(), siennes: vec![], ecritures: 0 }
        }
        fn w(&mut self, f: isize) -> &mut Vue {
            self.v.iter_mut().find(|x| x.f == f).unwrap()
        }
        fn visibles(&self) -> Vec<isize> {
            self.v.iter().filter(|x| x.visible).map(|x| x.f).collect()
        }
        fn passer(&mut self, ms: u64) {
            self.la += Duration::from_millis(ms);
        }
        /// Un programme qui se met devant : sa fenêtre monte et devient visible.
        fn surgir(&mut self, f: isize) {
            let n = self.v.iter().position(|x| x.f == f).unwrap();
            let mut x = self.v.remove(n);
            (x.visible, x.reduite) = (true, false);
            self.v.insert(0, x);
            self.devant = f;
        }
        fn reveiller(&mut self, f: isize) {
            self.w(f).figee = false;
            for (g, oui) in std::mem::take(&mut self.attente) {
                self.w(g).visible = oui;
            }
        }
    }
    impl Monde for Faux {
        fn fenetres(&mut self) -> Vec<Vue> {
            self.v.clone()
        }
        fn noter(&mut self, v: &[isize]) -> bool {
            if self.disque {
                (self.notees, self.ecritures) = (v.to_vec(), self.ecritures + 1);
            }
            self.disque
        }
        fn cacher(&mut self, f: isize) -> bool {
            assert!(self.notees.contains(&f), "{f} cachée sans être notée");
            assert!(self.w(f).visible && !self.w(f).reduite && !self.w(f).plein, "{f} n'est pas à cacher");
            if self.refusent.contains(&f) {
                return false;
            }
            if self.w(f).figee { self.attente.push((f, false)) } else { self.w(f).visible = false }
            true
        }
        fn montrer(&mut self, f: isize) -> bool {
            assert!(!self.siennes.contains(&f), "{f} avait été cachée par son programme");
            if self.w(f).figee { self.attente.push((f, true)) } else { self.w(f).visible = true }
            true
        }
        fn oublier(&mut self, _: isize) {}
        fn devant(&self) -> isize {
            self.devant
        }
        fn donner(&mut self, f: isize) {
            assert!(f == 0 || self.w(f).visible, "le clavier à une fenêtre cachée");
            self.devant = f;
        }
        fn la(&self) -> Instant {
            self.la
        }
    }
    /// Deux bureaux : 1 à `n` sur le premier, rien sur le second, où l'on est.
    fn deux(n: isize) -> (Bureaux, Faux) {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(n));
        assert_eq!(b.creer(&mut m), Ok(()));
        (b, m)
    }

    #[test]
    fn un_seul_bureau_ne_coute_rien() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(3));
        assert!(!b.regarder(&mut m) && !b.a_revoir && m.ecritures == 0);
        assert_eq!(b.changer(&mut m, 1), Err(Refus::Rien));
        assert_eq!(b.fermer(&mut m, 0), Err(Refus::Rien));
    }
    #[test]
    fn aller_et_revenir() {
        let (mut b, mut m) = deux(3);
        assert_eq!((b.nombre(), b.ici(), m.visibles(), m.devant), (2, 1, vec![], 0));
        assert_eq!(b.ailleurs().len(), 3);
        m.v.insert(0, Vue { f: 4, chef: 4, fil: 4, visible: true, compte: true, ..Default::default() });
        m.devant = 4;
        m.passer(500);
        b.regarder(&mut m);
        assert_eq!(b.changer(&mut m, 0), Ok(()));
        assert_eq!((m.visibles(), m.devant), (vec![1, 2, 3], 1), "la plus haute reçoit le clavier");
        assert_eq!(m.notees, [4]);
        assert_eq!(b.changer(&mut m, 1), Ok(()));
        assert_eq!((m.visibles(), m.devant), (vec![4], 4));
    }
    #[test]
    fn sans_disque_rien_ne_se_cache() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(3));
        m.disque = false;
        assert_eq!(b.creer(&mut m), Err(Refus::Disque));
        assert_eq!((b.nombre(), b.ici(), m.visibles().len()), (1, 0, 3));
    }
    #[test]
    fn cachee_par_son_programme() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(3));
        m.w(2).visible = false;
        m.siennes = vec![2];
        b.creer(&mut m).unwrap();
        b.changer(&mut m, 0).unwrap();
        assert_eq!(m.visibles(), [1, 3]);
    }
    #[test]
    fn reduite_plein_ecran_figee_administrateur() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(5));
        m.w(2).reduite = true;
        m.w(3).plein = true;
        m.w(4).figee = true;
        m.refusent = vec![5];
        b.creer(&mut m).unwrap();
        assert_eq!(m.visibles(), [2, 3, 4, 5], "seule la première est cachée");
        assert_eq!(m.notees, [1]);
        let mut a: Vec<_> = b.ailleurs().iter().copied().collect();
        a.sort();
        assert_eq!(a, [1, 2], "la barre montre encore celles qui se voient, pas la réduite d'un autre bureau");
        // Elles se voient encore : la barre ne change pas de bureau pour elles, même devant.
        m.passer(2000);
        m.devant = 3;
        b.regarder(&mut m);
        assert_eq!(b.ici(), 1);
        assert_eq!(b.changer(&mut m, 0), Err(Refus::Rien), "un plein écran est devant");
        m.devant = 0;
        b.changer(&mut m, 0).unwrap();
        assert_eq!(m.visibles().len(), 5);
        assert!(b.ailleurs().is_empty() && m.notees.is_empty());
    }
    #[test]
    fn toute_la_famille_ou_personne() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(4));
        // 1 est une boîte de 2 ; 3 est à 4, qui refuse.
        for (f, chef) in [(1, 2), (3, 4)] {
            (m.w(f).chef, m.w(f).compte) = (chef, false);
        }
        m.refusent = vec![4];
        b.creer(&mut m).unwrap();
        assert_eq!(m.visibles(), [3, 4]);
        b.changer(&mut m, 0).unwrap();
        assert_eq!(m.visibles(), [1, 2, 3, 4]);
    }
    #[test]
    fn devant_depuis_un_autre_bureau() {
        // Elle se remontre et passe devant.
        let (mut b, mut m) = deux(3);
        b.regarder(&mut m);
        m.passer(2000);
        m.surgir(2);
        assert!(b.regarder(&mut m));
        assert_eq!((b.ici(), m.visibles(), m.devant), (0, vec![2, 1, 3], 2));
        // Elle prend le clavier sans se montrer.
        b.changer(&mut m, 1).unwrap();
        m.passer(2000);
        m.devant = 3;
        b.regarder(&mut m);
        assert_eq!((b.ici(), m.w(3).visible), (0, true));
        // Une réduite qu'on rouvre, elle aussi.
        m.w(1).reduite = true;
        b.changer(&mut m, 1).unwrap();
        m.passer(2000);
        m.surgir(1);
        b.regarder(&mut m);
        assert_eq!((b.ici(), m.visibles().len()), (0, 3));
    }
    #[test]
    fn juste_apres_un_changement_rien_ne_ramene() {
        let (mut b, mut m) = deux(2);
        m.devant = 1; // pas encore partie
        b.regarder(&mut m);
        assert!(b.ici() == 1 && b.a_revoir, "à relire un peu plus tard");
    }
    #[test]
    fn remontree_sans_passer_devant() {
        let (mut b, mut m) = deux(3);
        b.regarder(&mut m);
        m.passer(600);
        m.w(3).visible = true;
        b.regarder(&mut m);
        assert!(b.a_revoir && b.de(3) == Sur(0), "elle va peut-être passer devant");
        m.passer(450);
        b.regarder(&mut m);
        assert_eq!((b.ici(), m.visibles()), (1, vec![3]), "elle est maintenant de ce bureau");
        assert!(!m.notees.contains(&3) && !b.ailleurs().contains(&3));
        b.changer(&mut m, 0).unwrap();
        assert_eq!(m.visibles(), [1, 2]);
    }
    #[test]
    fn se_montre_puis_passe_devant() {
        let (mut b, mut m) = deux(3);
        b.regarder(&mut m);
        m.passer(600);
        m.w(3).visible = true;
        b.regarder(&mut m);
        m.passer(30);
        m.surgir(3);
        b.regarder(&mut m);
        assert_eq!((b.ici(), m.visibles().len(), m.devant), (0, 3, 3), "on va à son bureau");
    }
    #[test]
    fn boite_ouverte_par_une_cachee() {
        let (mut b, mut m) = deux(2);
        b.regarder(&mut m);
        m.passer(600);
        m.v.insert(0, Vue { f: 9, chef: 1, fil: 1, visible: true, ..Default::default() });
        b.regarder(&mut m);
        assert_eq!((b.ici(), m.w(9).visible), (1, false), "elle attend avec sa fenêtre");
        b.changer(&mut m, 0).unwrap();
        assert!(m.w(9).visible);
    }
    #[test]
    fn figee_apres_la_demande() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(2));
        b.creer(&mut m).unwrap();
        b.changer(&mut m, 0).unwrap();
        // Elle se fige à l'instant où l'on change : sa demande attend.
        m.v[0].figee = true;
        b.nombre = 2;
        b.ou.get_mut(&1).unwrap().1 = Sur(1);
        b.cachees.insert(1, Cachee { chef: 1, quand: m.la, vue: false });
        m.attente.push((1, false));
        m.passer(60_000);
        b.regarder(&mut m);
        assert!(b.ailleurs().contains(&1) && !b.a_revoir, "sans rien regarder en boucle");
        b.changer(&mut m, 1).unwrap();
        m.reveiller(1);
        assert!(m.w(1).visible, "les demandes arrivent dans l'ordre : elle finit visible");
    }
    #[test]
    fn numero_repris() {
        let (mut b, mut m) = deux(2);
        // 1 se ferme, son numéro va à un autre programme, qui cache sa fenêtre.
        m.v[0] = Vue { f: 1, chef: 1, fil: 77, visible: false, compte: true, ..Default::default() };
        b.cachees.remove(&1); // la marque est partie avec l'ancienne : voir `cachette`
        m.siennes = vec![1];
        b.regarder(&mut m);
        b.changer(&mut m, 0).unwrap();
        assert_eq!(m.visibles(), [2]);
    }
    #[test]
    fn envoyer_partout_et_fermer() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(4));
        assert_eq!(b.envoyer(&mut m, 1, Sur(1)), Ok(()), "vers un nouveau bureau");
        assert_eq!((b.nombre(), b.ici(), m.visibles(), m.devant), (2, 0, vec![2, 3, 4], 2));
        b.envoyer(&mut m, 3, Partout).unwrap();
        b.envoyer(&mut m, 4, Sur(2)).unwrap();
        b.changer(&mut m, 1).unwrap();
        assert_eq!(m.visibles(), [1, 3]);
        b.changer(&mut m, 2).unwrap();
        assert_eq!(m.visibles(), [3, 4]);
        // Le deuxième fermé : ses fenêtres vont sur le premier, le troisième devient le deuxième.
        b.fermer(&mut m, 1).unwrap();
        assert_eq!((b.nombre(), b.ici(), m.visibles()), (2, 1, vec![3, 4]));
        b.fermer(&mut m, 1).unwrap();
        assert_eq!((b.nombre(), b.ici(), m.visibles()), (1, 0, vec![1, 2, 3, 4]));
        assert!(m.notees.is_empty());
        m.refusent = vec![2];
        assert_eq!(b.envoyer(&mut m, 2, Sur(1)), Err(Refus::Fenetre));
        assert!(b.de(2) == Partout && m.w(2).visible);
        for _ in b.nombre()..AU_PLUS {
            b.creer(&mut m).unwrap();
        }
        assert_eq!(b.creer(&mut m), Err(Refus::Trop));
        assert_eq!(b.envoyer(&mut m, 1, Sur(AU_PLUS)), Err(Refus::Trop));
    }
    #[test]
    fn emporter_celle_de_devant() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(3));
        b.envoyer(&mut m, 3, Sur(1)).unwrap();
        m.devant = 2;
        b.emporter(&mut m, 1).unwrap();
        assert_eq!((b.ici(), m.visibles(), m.devant), (1, vec![2, 3], 2));
        assert_eq!(b.emporter(&mut m, 2), Err(Refus::Rien));
    }
    #[test]
    fn fermer_le_premier() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(3));
        b.envoyer(&mut m, 2, Sur(1)).unwrap();
        b.envoyer(&mut m, 3, Sur(2)).unwrap();
        b.fermer(&mut m, 0).unwrap();
        assert_eq!((b.nombre(), b.ici(), m.visibles()), (2, 0, vec![1, 2]), "réunies avec celles d'après");
    }
    #[test]
    fn ceux_de_windows() {
        let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(4));
        b.reprendre(&mut m, 3, 1, &[(1, 0), (2, 1), (3, 2), (99, 0)]).unwrap();
        assert_eq!((b.nombre(), b.ici(), m.visibles()), (3, 1, vec![2, 4]), "une inconnue de Windows reste devant la personne");
        assert_eq!(b.reprendre(&mut m, 2, 0, &[]), Err(Refus::Rien));
    }
    /// Dix mille gestes au hasard : à la fin de chacun, une fenêtre qui n'est pas à l'écran est notée, réduite, ou cachée par son programme.
    #[test]
    fn rien_ne_se_perd() {
        let mut graine = 20261231u64;
        let mut hasard = |n: usize| {
            graine = graine.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (graine >> 33) as usize % n
        };
        for _ in 0..200 {
            let (mut b, mut m) = (Bureaux::default(), Faux::nouveau(12));
            for f in [3, 7] {
                (m.w(f).chef, m.w(f).compte) = (f + 1, false);
            }
            m.refusent = vec![11];
            for pas in 0..50 {
                let f = hasard(12) as isize + 1;
                match hasard(12) {
                    0 => drop(b.creer(&mut m)),
                    1 => drop(b.fermer(&mut m, hasard(4))),
                    2..=5 => drop(b.changer(&mut m, hasard(4))),
                    6 => drop(b.envoyer(&mut m, f, if hasard(4) == 0 { Partout } else { Sur(hasard(4)) })),
                    7 => m.surgir(f),
                    8 if m.w(f).visible => m.w(f).reduite ^= true,
                    9 if m.w(f).visible => {
                        m.w(f).visible = false;
                        m.siennes.push(f);
                    }
                    10 => m.w(f).plein ^= true,
                    _ => m.disque = hasard(5) > 0,
                }
                let visibles = m.visibles();
                m.siennes.retain(|f| !visibles.contains(f));
                // Une fenêtre qui n'est plus là pour personne ne devient pas plein écran cachée.
                if !m.w(f).visible {
                    m.w(f).plein = false;
                }
                m.passer(hasard(3) as u64 * 900);
                b.regarder(&mut m);
                for x in &m.v {
                    assert!(x.visible || m.siennes.contains(&x.f) || m.notees.contains(&x.f), "pas {pas} : {} perdue", x.f);
                    assert!(x.visible || m.siennes.contains(&x.f) || b.cachees.contains_key(&x.f), "pas {pas} : {} oubliée", x.f);
                }
            }
            // Tout fermer remet tout à l'écran.
            m.disque = true;
            m.v.iter_mut().for_each(|x| x.plein = false);
            while b.nombre() > 1 {
                b.fermer(&mut m, 0).unwrap();
            }
            assert!(m.v.iter().all(|x| x.visible || m.siennes.contains(&x.f)));
            assert!(b.cachees.is_empty() && b.ailleurs().is_empty());
        }
    }
}
