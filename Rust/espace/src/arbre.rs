//! Tous les fichiers d'un disque, gardés en mémoire : environ 70 octets par fichier, son nom compris.
use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

/// Un fichier ou un dossier.
#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct Entree {
    /// La place prise sur le disque. Un dossier : tout ce qu'il contient.
    pub taille: u64,
    /// Où commence son nom, et sa longueur.
    pub nom: u32,
    /// Le dossier où il est : son numéro dans `dossiers`. `PARTI` : il n'est plus sur le disque.
    pub parent: u32,
    /// Sa dernière modification, en secondes depuis 1970.
    pub date: u32,
    /// Un dossier : son numéro dans `dossiers`. Un fichier : `FICHIER`.
    pub dossier: u32,
    pub long: u16,
    /// `LIEN`, `EN_LIGNE`, `DOUBLE`.
    pub marques: u8,
    /// Combien de fois son numéro a servi : un dossier effacé puis refait peut reprendre le même.
    pub fois: u8,
    /// Son numéro sur le disque. Zéro : inconnu.
    pub numero: u32,
}
pub const FICHIER: u32 = u32::MAX;
/// Au-delà, ce n'est plus un vrai disque : soixante-sept millions de noms.
pub(crate) const FICHES: u64 = 1 << 26;
/// Le nom le plus long de Windows, 255 lettres, une fois rangé ici.
const NOM: u64 = 255 * 3;
pub(crate) const PARTI: u32 = u32::MAX;
/// Ce qui désigne un fichier sur son disque, à partir du numéro que donne Windows. Un numéro trop grand (ReFS) ne se garde pas : inconnu.
fn designer(id: i64) -> (u32, u8) {
    match u32::try_from(id & 0xFFFF_FFFF_FFFF) {
        Ok(n) if id != -1 && n != 0 => (n, (id >> 48) as u8),
        _ => (0, 0),
    }
}
/// Un raccourci vers un autre endroit (jonction, lien) : rien n'est compté dessous.
pub(crate) const LIEN: u8 = 1;
/// Son contenu est sur Internet : il ne prend pas de place ici.
pub(crate) const EN_LIGNE: u8 = 2;
/// Un deuxième nom du même fichier : sa place est déjà comptée ailleurs.
pub(crate) const DOUBLE: u8 = 4;

#[derive(Clone, Copy, Debug, Default)]
#[repr(C)]
pub(crate) struct Dossier {
    pub entree: u32,
    /// Ce qu'il contient : ses entrées se suivent.
    pub premier: u32,
    pub nombre: u32,
    /// Tous les fichiers dessous.
    pub fichiers: u32,
    /// Windows ne l'a pas laissé lire.
    pub ferme: u32,
}
#[derive(Clone, Debug, Default)]
pub struct Arbre {
    /// « C:\ »
    pub racine: String,
    pub(crate) noms: Vec<u8>,
    pub(crate) entrees: Vec<Entree>,
    pub(crate) dossiers: Vec<Dossier>,
    /// Quand il a été lu. Rempli par celui qui s'en sert, à son heure.
    pub date: i64,
    /// Dans chaque dossier, le plus gros est le premier : faux tant que la lecture n'est pas finie.
    pub(crate) range: bool,
    /// Lu avec les droits, et rien n'y manque.
    pub complet: bool,
    /// Lu dans la table du disque, avec les droits : une lecture ordinaire en verrait moins.
    pub table: bool,
    /// Combien de fiches abîmées la table du disque avait : ce qu'elles décrivent n'est pas ici.
    pub abimes: u32,
}
/// Un fichier ou un dossier, prêt à montrer.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Objet {
    pub nom: String,
    pub chemin: String,
    pub taille: u64,
    /// En secondes depuis 1970.
    pub date: i64,
    /// Un dossier : son numéro, et combien de fichiers dessous.
    pub dossier: Option<(u32, u32)>,
    /// Windows ne l'a pas laissé lire.
    pub ferme: bool,
    /// Un raccourci vers un autre endroit.
    pub lien: bool,
    /// Son contenu est sur Internet.
    pub en_ligne: bool,
    /// Un deuxième nom du même fichier, compté ailleurs.
    pub double: bool,
}
/// Ce que la lecture d'un dossier donne pour chaque nom.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Vu {
    pub taille: u64,
    /// La longueur de son contenu, quand elle dépasse la place prise : compressé, à trous, en ligne.
    pub contenu: u64,
    /// Dans les noms lus avec lui.
    pub nom: u32,
    pub long: u16,
    pub marques: u8,
    pub date: u32,
    pub dossier: bool,
    /// Le numéro du fichier sur le disque : deux noms peuvent mener au même. Zéro : inconnu.
    pub id: i64,
}
/// Ce qu'une relecture a changé, pour refaire le compte des fichiers à plusieurs noms.
#[derive(Default)]
struct Relecture {
    /// La place de ceux qui ne sont plus là.
    partis: HashMap<(u32, u8), u64>,
    /// La place et le numéro entier de ceux qui viennent d'être lus.
    neufs: HashMap<(u32, u8), (u64, i64)>,
}

impl Arbre {
    pub(crate) fn vide(racine: &str) -> Arbre {
        let mut a = Arbre { racine: racine.into(), dossiers: vec![Dossier::default()], ..Default::default() };
        let nom = racine.trim_end_matches('\\');
        a.noms.extend_from_slice(nom.as_bytes());
        a.entrees.push(Entree { long: nom.len() as u16, ..Default::default() });
        a
    }
    /// Un disque qui n'existe pas, pour un essai ou une démonstration : le chemin de chaque fichier sans la racine, et sa place.
    pub fn inventer(racine: &str, v: &[(&str, u64)]) -> Arbre {
        let mut a = Arbre::vide(racine);
        let mut faits = vec![(String::new(), 0u32)];
        let mut i = 0;
        while i < faits.len() {
            let (ici, d) = faits[i].clone();
            let mut dedans: Vec<(&str, u64, bool)> = vec![];
            for (c, taille) in v {
                let Some(r) = c.strip_prefix(ici.as_str()) else { continue };
                let (nom, dossier) = r.split_once('\\').map_or((r, false), |x| (x.0, true));
                if !dedans.iter().any(|x| x.0 == nom) {
                    dedans.push((nom, if dossier { 0 } else { *taille }, dossier));
                }
            }
            let (mut o, mut w, mut neufs) = (vec![], vec![], vec![]);
            for (nom, taille, dossier) in &dedans {
                w.push(Vu { taille: *taille, nom: o.len() as u32, long: nom.len() as u16, dossier: *dossier, date: 1_798_000_000, ..Default::default() });
                o.extend_from_slice(nom.as_bytes());
            }
            a.remplir(d, &w, &o, &mut neufs);
            faits.extend(neufs.iter().map(|(n, k)| (format!("{ici}{}\\", dedans[*k as usize].0), *n)));
            i += 1;
        }
        a.finir();
        a
    }
    /// Range ce qui vient d'être lu dans ce dossier. `neufs` reçoit le numéro de chaque dossier à lire ensuite, avec son rang dans `v`. Rend ce que pèsent les fichiers, et leur nombre.
    pub(crate) fn remplir(&mut self, numero: u32, v: &[Vu], noms: &[u8], neufs: &mut Vec<(u32, u32)>) -> (u64, u32) {
        let (premier, base) = (self.entrees.len() as u32, self.noms.len() as u32);
        self.noms.extend_from_slice(noms);
        self.entrees.reserve(v.len());
        let (mut taille, mut fichiers) = (0, 0);
        for (i, x) in v.iter().enumerate() {
            let mut dossier = FICHIER;
            if x.dossier {
                dossier = self.dossiers.len() as u32;
                self.dossiers.push(Dossier { entree: premier + i as u32, ..Default::default() });
                neufs.push((dossier, i as u32));
            } else {
                (taille, fichiers) = (taille + x.taille, fichiers + 1);
            }
            let (n, fois) = designer(x.id);
            self.entrees.push(Entree { taille: x.taille, nom: base + x.nom, parent: numero, date: x.date, dossier, long: x.long, marques: x.marques, fois, numero: n });
        }
        let d = &mut self.dossiers[numero as usize];
        (d.premier, d.nombre) = (premier, v.len() as u32);
        (taille, fichiers)
    }
    /// Ajoute ce qui vient d'être lu à ce dossier et à tous ceux qui le contiennent : les totaux sont justes à tout moment de la lecture.
    pub(crate) fn monter(&mut self, numero: u32, taille: u64, fichiers: u32) {
        let mut d = numero;
        loop {
            let x = &mut self.dossiers[d as usize];
            x.fichiers += fichiers;
            let e = &mut self.entrees[x.entree as usize];
            e.taille += taille;
            if d == 0 {
                return;
            }
            d = e.parent;
        }
    }
    /// Refait tous les totaux. Un dossier est toujours rangé après celui qui le contient : en remontant, chacun est déjà complet.
    pub(crate) fn compter(&mut self) {
        for n in (0..self.dossiers.len()).rev() {
            let d = self.dossiers[n];
            let (mut taille, mut fichiers) = (0, 0);
            for e in &self.entrees[d.premier as usize..(d.premier + d.nombre) as usize] {
                taille = e.taille.saturating_add(taille);
                fichiers += if e.dossier == FICHIER { 1 } else { self.dossiers[e.dossier as usize].fichiers };
            }
            self.dossiers[n].fichiers = fichiers;
            self.entrees[d.entree as usize].taille = taille;
        }
    }
    /// Dans ce dossier, le plus gros d'abord.
    fn ranger_un(&mut self, d: u32) {
        let x = self.dossiers[d as usize];
        let ou = x.premier as usize..(x.premier + x.nombre) as usize;
        self.entrees[ou.clone()].sort_unstable_by_key(|e| (Reverse(e.taille), e.nom));
        for n in ou {
            let e = &self.entrees[n];
            if e.dossier != FICHIER {
                self.dossiers[e.dossier as usize].entree = n as u32;
            }
        }
    }
    /// La lecture est finie : les totaux, puis l'ordre. La carte n'a plus ensuite qu'à prendre les premiers de chaque dossier.
    pub(crate) fn finir(&mut self) {
        self.compter();
        for d in 0..self.dossiers.len() as u32 {
            if self.dossiers[d as usize].nombre > 1 {
                self.ranger_un(d);
            }
        }
        self.range = true;
        self.noms.shrink_to_fit();
        self.entrees.shrink_to_fit();
        self.dossiers.shrink_to_fit();
    }
    /// Un fichier peut avoir plusieurs noms : il ne prend sa place qu'une fois. Elle va au nom qu'une personne reconnaîtrait : hors du magasin de Windows, puis le moins profond, puis le premier dans l'alphabet. `ids` : le numéro de chaque entrée sur le disque, zéro si elle n'en a pas.
    pub(crate) fn dedoubler(&mut self, ids: &[i64], magasin: Option<u32>) {
        let mut v: Vec<(i64, u32)> = ids.iter().enumerate().filter(|(n, id)| **id != 0 && self.entrees[*n].dossier == FICHIER).map(|(n, id)| (*id, n as u32)).collect();
        v.sort_unstable();
        let ordre = self.ordre(magasin);
        let mut doubles = vec![];
        for g in v.chunk_by(|a, b| a.0 == b.0).filter(|g| g.len() > 1) {
            let g: Vec<u32> = g.iter().map(|x| x.1).collect();
            let garde = self.preferer(&g, &ordre);
            doubles.extend(g.into_iter().filter(|n| *n != garde));
        }
        for n in doubles {
            let e = &mut self.entrees[n as usize];
            (e.taille, e.marques) = (0, e.marques | DOUBLE);
        }
    }
    /// Pour chaque dossier : est-il dans le magasin de Windows, et à quelle profondeur ?
    fn ordre(&self, magasin: Option<u32>) -> Vec<(bool, u16)> {
        let magasin = magasin.map(|m| self.dessous(m));
        let mut v = vec![(false, 0u16); self.dossiers.len()];
        for d in 1..self.dossiers.len() {
            let p = self.entrees[self.dossiers[d].entree as usize].parent;
            if p != PARTI {
                v[d] = (magasin.as_ref().is_some_and(|m| m[d]), v[p as usize].1.saturating_add(1));
            }
        }
        v
    }
    /// Parmi plusieurs noms du même fichier, celui qui porte sa place.
    fn preferer(&self, g: &[u32], ordre: &[(bool, u16)]) -> u32 {
        let cle = |n: u32| ordre[self.entrees[n as usize].parent as usize];
        let mieux = g.iter().map(|n| cle(*n)).min().unwrap_or_default();
        // Les chemins ne se comparent qu'entre ceux qui restent : les retrouver tous prendrait du temps.
        let mut bons = g.iter().copied().filter(|n| cle(*n) == mieux);
        let premier = bons.next().unwrap_or(g[0]);
        bons.fold(premier, |a, b| if self.chemin_de(b) < self.chemin_de(a) { b } else { a })
    }

    pub(crate) fn nom(&self, e: &Entree) -> &str {
        std::str::from_utf8(&self.noms[e.nom as usize..e.nom as usize + e.long as usize]).unwrap_or_default()
    }
    /// Le nom de cette entrée.
    pub fn nom_de(&self, n: u32) -> &str {
        self.nom(&self.entrees[n as usize])
    }
    /// Son numéro de dossier, si c'en est un.
    pub fn dossier_de(&self, n: u32) -> Option<u32> {
        Some(self.entrees[n as usize].dossier).filter(|d| *d != FICHIER)
    }
    /// L'entrée d'un dossier.
    pub fn entree(&self, d: u32) -> u32 {
        self.dossiers[d as usize].entree
    }
    pub fn taille(&self, n: u32) -> u64 {
        self.entrees[n as usize].taille
    }
    /// « C:\ », « C:\Users ».
    pub fn chemin(&self, dossier: u32) -> String {
        let (mut v, mut d) = (vec![], dossier);
        while d != 0 {
            let e = &self.entrees[self.dossiers[d as usize].entree as usize];
            v.push(self.nom(e));
            d = e.parent;
        }
        v.push(self.racine.trim_end_matches('\\'));
        v.reverse();
        if v.len() == 1 { self.racine.clone() } else { v.join("\\") }
    }
    /// Le chemin d'une entrée, dossier ou fichier.
    pub fn chemin_de(&self, n: u32) -> String {
        let e = &self.entrees[n as usize];
        if e.dossier == FICHIER { format!("{}\\{}", self.chemin(e.parent).trim_end_matches('\\'), self.nom(e)) } else { self.chemin(e.dossier) }
    }
    pub fn objet(&self, n: u32) -> Objet {
        let e = &self.entrees[n as usize];
        let d = (e.dossier != FICHIER).then(|| self.dossiers[e.dossier as usize]);
        Objet { nom: self.nom(e).into(), chemin: self.chemin_de(n), taille: e.taille, date: e.date as i64, dossier: d.map(|d| (e.dossier, d.fichiers)), ferme: d.is_some_and(|d| d.ferme != 0), lien: e.marques & LIEN != 0, en_ligne: e.marques & EN_LIGNE != 0, double: e.marques & DOUBLE != 0 }
    }
    /// Le dossier lui-même.
    pub fn dossier(&self, d: u32) -> Objet {
        self.objet(self.dossiers[d as usize].entree)
    }
    pub fn parent(&self, d: u32) -> u32 {
        self.entrees[self.dossiers[d as usize].entree as usize].parent
    }
    /// Du disque à ce dossier : le numéro et le nom de chacun.
    pub fn fil(&self, d: u32) -> Vec<(u32, String)> {
        let (mut v, mut d) = (vec![], d);
        loop {
            v.push((d, self.nom_de(self.entree(d)).to_string()));
            if d == 0 {
                break;
            }
            d = self.parent(d);
        }
        v.reverse();
        v
    }
    /// Combien de dossiers Windows n'a pas laissé lire.
    pub fn fermes(&self) -> usize {
        self.dossiers.iter().filter(|d| d.ferme != 0).count()
    }
    /// Ce que contient ce dossier, le plus gros d'abord : `combien` au plus, puis le nombre et la taille de ce qui n'est pas montré. Passé les dix premiers, ce qui ne compte pas dans le total n'est pas montré non plus.
    pub fn dedans(&self, d: u32, combien: usize) -> (Vec<Objet>, usize, u64) {
        let d = self.dossiers[d as usize];
        let taille = |n: &u32| self.entrees[*n as usize].taille;
        let seuil = self.entrees[d.entree as usize].taille / 10_000;
        let mut v: Vec<u32> = (d.premier..d.premier + d.nombre).collect();
        if !self.range {
            v.sort_by_key(|n| Reverse(taille(n)));
        }
        let visibles = v.iter().enumerate().take_while(|(i, n)| *i < combien && (*i < 10 || taille(n) > seuil)).count();
        let reste = v.split_off(visibles);
        (v.into_iter().map(|n| self.objet(n)).collect(), reste.len(), reste.iter().map(taille).sum())
    }
    /// Pour chaque dossier : est-il celui-ci, ou dessous ?
    fn dessous(&self, d: u32) -> Vec<bool> {
        let mut v = vec![false; self.dossiers.len()];
        for n in d as usize..self.dossiers.len() {
            v[n] = n == d as usize || self.entrees[self.dossiers[n].entree as usize].parent != PARTI && v[self.entrees[self.dossiers[n].entree as usize].parent as usize];
        }
        v
    }
    /// Les plus gros fichiers de ce dossier, et de tout ce qu'il contient.
    pub fn plus_gros(&self, d: u32, combien: usize) -> Vec<Objet> {
        let dessous = self.dessous(d);
        let mut v: Vec<u32> = (0..self.entrees.len() as u32).filter(|n| {
            let e = &self.entrees[*n as usize];
            e.dossier == FICHIER && e.taille > 0 && e.parent != PARTI && dessous[e.parent as usize]
        }).collect();
        let grand = |n: &u32| Reverse(self.entrees[*n as usize].taille);
        if v.len() > combien {
            v.select_nth_unstable_by_key(combien, grand);
            v.truncate(combien);
        }
        v.sort_by_key(grand);
        v.into_iter().map(|n| self.objet(n)).collect()
    }
    /// Le dossier de ce chemin, ou le plus proche qui existe encore : après une nouvelle lecture, on reste où on était.
    pub fn trouver(&self, chemin: &str) -> u32 {
        self.suivre(chemin).0
    }
    /// Pareil, mais seulement si c'est lui.
    pub fn exact(&self, chemin: &str) -> Option<u32> {
        let (d, tout) = self.suivre(chemin);
        tout.then_some(d)
    }
    fn suivre(&self, chemin: &str) -> (u32, bool) {
        let mut d = 0;
        let long = self.racine.trim_end_matches('\\').len();
        let Some(reste) = chemin.get(long..).filter(|_| chemin.is_char_boundary(long) && chemin[..long].eq_ignore_ascii_case(self.racine.trim_end_matches('\\'))) else { return (0, false) };
        for m in reste.split('\\').filter(|m| !m.is_empty()) {
            let x = self.dossiers[d as usize];
            let dedans = || self.entrees[x.premier as usize..(x.premier + x.nombre) as usize].iter().filter(|e| e.dossier != FICHIER);
            // Le nom exact d'abord : un dossier de Linux peut contenir « A » et « a ».
            let presque = |e: &&Entree| self.nom(e).to_lowercase() == m.to_lowercase();
            let Some(e) = dedans().find(|e| self.nom(e) == m).or_else(|| dedans().find(presque)) else { return (d, false) };
            d = e.dossier;
        }
        (d, true)
    }
    /// La place prise par ce qui a été lu, et le nombre de fichiers.
    pub fn compte(&self) -> (u64, u32) {
        (self.entrees[0].taille, self.dossiers[0].fichiers)
    }
    /// Combien de noms, ici et dessous, ont leur contenu sur Internet.
    pub fn en_ligne(&self) -> usize {
        self.entrees.iter().filter(|e| e.marques & EN_LIGNE != 0).count()
    }
    /// Combien de fichiers et de dossiers il connaît.
    pub fn nombre(&self) -> usize {
        self.entrees.len() - 1
    }
    /// Combien de dossiers : leurs numéros vont de zéro à celui-ci.
    pub fn combien(&self) -> u32 {
        self.dossiers.len() as u32
    }
    /// Ce qu'il occupe en mémoire.
    pub fn poids(&self) -> usize {
        self.noms.capacity() + self.entrees.capacity() * size_of::<Entree>() + self.dossiers.capacity() * size_of::<Dossier>()
    }

    // ------------------------------------------------------------ Après un changement ------

    /// Relit ce dossier, sans relire ceux qu'il contenait déjà : ce qui est parti disparaît, ce qui est neuf est lu en entier. C'est le disque qui fait foi, jamais ce qu'on croit y avoir changé.
    /// Les numéros des dossiers changent : seul un chemin reste vrai d'un arbre à l'autre. Faux : arrêté en route, cet arbre n'est plus bon à rien.
    pub fn rafraichir(&mut self, d: u32, arret: &AtomicBool) -> bool {
        let (mut x, debut) = (Relecture::default(), self.entrees.len());
        if !self.relire(d, &mut x, arret) {
            return false;
        }
        self.conclure(x, debut);
        true
    }
    /// Après une mise à la Corbeille : les dossiers d'où ça part, et la Corbeille où ça arrive. La place n'est pas libérée, elle a changé d'endroit.
    pub fn apres_corbeille(&mut self, dossiers: &[String], arret: &AtomicBool) -> bool {
        let (mut x, debut) = (Relecture::default(), self.entrees.len());
        for c in dossiers {
            // Cherché à chaque fois : le premier relu a pu emporter le deuxième.
            if !self.relire(self.trouver(c), &mut x, arret) {
                return false;
            }
        }
        if let Some(c) = self.exact(&format!("{}\\$Recycle.Bin", self.racine.trim_end_matches('\\'))) {
            let c = self.dossiers[c as usize];
            let v: Vec<u32> = self.entrees[c.premier as usize..(c.premier + c.nombre) as usize].iter().map(|e| e.dossier).filter(|n| *n != FICHIER && self.dossiers[*n as usize].ferme == 0).collect();
            for n in v {
                if !self.relire(n, &mut x, arret) {
                    return false;
                }
            }
        }
        self.conclure(x, debut);
        true
    }
    /// Un seul dossier. Ce qui est parti reste en place, marqué, jusqu'à `conclure` : les numéros ne bougent pas avant.
    fn relire(&mut self, mut d: u32, x: &mut Relecture, arret: &AtomicBool) -> bool {
        // Lui-même n'est plus là : c'est celui qui le contenait qui a changé.
        while d != 0 && crate::lire::disparu(&self.chemin(d)) {
            d = self.parent(d);
        }
        let numeros = crate::lire::plusieurs_noms(&self.racine);
        let (mut v, mut noms, mut neufs) = (vec![], vec![], vec![]);
        let mut tampon = crate::lire::Tampon::default();
        let mut lire = |c: &str, v: &mut Vec<Vu>, noms: &mut Vec<u8>| {
            let ouvert = crate::lire::lire(&crate::lire::large(c), &mut tampon, v, noms);
            if !numeros {
                v.iter_mut().for_each(|x| x.id = 0);
            }
            ouvert
        };
        // Fermé, ou pas lu jusqu'au bout : ce qui en était connu, par la table du disque, reste plus vrai.
        if !lire(&self.chemin(d), &mut v, &mut noms) {
            return true;
        }
        let avant = self.dossiers[d as usize];
        let ou = avant.premier as usize..(avant.premier + avant.nombre) as usize;
        let mut anciens: HashMap<String, Entree> = self.entrees[ou.clone()].iter().map(|e| (self.nom(e).to_string(), *e)).collect();
        for n in ou {
            self.partir(n, x);
        }
        let premier = self.entrees.len();
        self.remplir(d, &v, &noms, &mut neufs);
        self.dossiers[d as usize].ferme = 0;
        x.noter(&v);
        for n in premier..self.entrees.len() {
            let e = self.entrees[n];
            if e.dossier == FICHIER {
                continue;
            }
            // Le même nom ne suffit pas : effacé puis refait, il n'a plus rien de ce qu'il contenait.
            let meme = |y: &Entree| y.dossier != FICHIER && if y.numero != 0 && e.numero != 0 { (y.numero, y.fois) == (e.numero, e.fois) } else { y.date == e.date };
            let nom = self.nom(&e).to_string();
            let Some(y) = anciens.get(&nom).copied().filter(meme) else { continue };
            anciens.remove(&nom);
            // Il garde son numéro, et tout ce qui a été lu dessous.
            self.entrees[n].dossier = y.dossier;
            self.dossiers[y.dossier as usize].entree = n as u32;
            neufs.retain(|z| z.0 != e.dossier);
            // Le numéro fait pour lui ne sert plus à rien.
            self.dossiers[e.dossier as usize] = Dossier::default();
        }
        // Les dossiers partis, et tout ce qu'ils contenaient.
        let mut pile: Vec<u32> = anciens.into_values().map(|e| e.dossier).filter(|n| *n != FICHIER).collect();
        while let Some(n) = pile.pop() {
            let y = std::mem::take(&mut self.dossiers[n as usize]);
            for i in y.premier as usize..(y.premier + y.nombre) as usize {
                pile.extend(Some(self.entrees[i].dossier).filter(|n| *n != FICHIER));
                self.partir(i, x);
            }
        }
        // Ce qui est neuf se lit jusqu'au fond.
        let mut pile: Vec<u32> = neufs.iter().map(|x| x.0).collect();
        while let Some(n) = pile.pop() {
            if arret.load(Ordering::Relaxed) {
                return false;
            }
            (v.clear(), noms.clear(), neufs.clear());
            let ouvert = lire(&self.chemin(n), &mut v, &mut noms);
            self.remplir(n, &v, &noms, &mut neufs);
            x.noter(&v);
            self.dossiers[n as usize].ferme = !ouvert as u32;
            pile.extend(neufs.iter().map(|x| x.0));
        }
        true
    }
    /// Cette entrée n'est plus sur le disque, ou vient d'être relue ailleurs.
    fn partir(&mut self, n: usize, x: &mut Relecture) {
        let e = &mut self.entrees[n];
        if e.dossier == FICHIER && e.numero != 0 {
            let y = x.partis.entry((e.numero, e.fois)).or_default();
            *y = e.taille.max(*y);
        }
        (e.parent, e.taille) = (PARTI, 0);
    }
    /// Refait le compte des fichiers à plusieurs noms que la relecture a touchés, retire ce qui est parti, puis remet les totaux et l'ordre.
    fn conclure(&mut self, x: Relecture, debut: usize) {
        let mut groupes: HashMap<(u32, u8), Vec<u32>> = HashMap::new();
        for (n, e) in self.entrees.iter().enumerate() {
            let cle = (e.numero, e.fois);
            if e.dossier == FICHIER && e.parent != PARTI && e.numero != 0 && (x.partis.contains_key(&cle) || x.neufs.contains_key(&cle)) {
                groupes.entry(cle).or_default().push(n as u32);
            }
        }
        groupes.retain(|_, g| g.len() > 1 || self.entrees[g[0] as usize].marques & DOUBLE != 0);
        if !groupes.is_empty() {
            let magasin = std::env::var("SystemRoot").ok().and_then(|w| self.exact(&format!("{w}\\WinSxS"))).filter(|m| *m != 0);
            let ordre = self.ordre(magasin);
            for (cle, mut g) in groupes {
                let neuf = x.neufs.get(&cle).copied();
                // Un numéro sert de nouveau après un effacement : un nom qui n'a pas été relu est redemandé au disque.
                if let Some((_, id)) = neuf {
                    g.retain(|n| *n as usize >= debut || crate::lire::numero(&self.chemin_de(*n)).map_or_else(|parti| !parti, |i| i == id));
                }
                if g.is_empty() {
                    continue;
                }
                let place = neuf.map(|y| y.0).unwrap_or_else(|| g.iter().map(|n| self.entrees[*n as usize].taille).chain(x.partis.get(&cle).copied()).max().unwrap_or(0));
                let garde = self.preferer(&g, &ordre);
                for n in g {
                    let e = &mut self.entrees[n as usize];
                    (e.taille, e.marques) = if n == garde { (place, e.marques & !DOUBLE) } else { (0, e.marques | DOUBLE) };
                }
            }
        }
        self.tasser();
        self.complet &= self.fermes() == 0;
        self.finir();
    }
    /// Retire pour de bon ce qui est parti : sans cela, l'arbre grossirait à chaque relecture. Un dossier reste rangé après celui qui le contient.
    fn tasser(&mut self) {
        let vieux = std::mem::take(self);
        let mut neuf = vec![0u32; vieux.dossiers.len()];
        let mut n = 0;
        // La première entrée est le disque : aucun autre dossier ne peut y mener.
        let vivants: Vec<usize> = (0..vieux.dossiers.len()).filter(|d| *d == 0 || vieux.dossiers[*d].entree != 0).collect();
        for d in &vivants {
            neuf[*d] = n;
            n += 1;
        }
        let combien = 1 + vivants.iter().map(|d| vieux.dossiers[*d].nombre as usize).sum::<usize>();
        *self = Arbre { racine: vieux.racine.clone(), noms: Vec::with_capacity(vieux.noms.len()), entrees: Vec::with_capacity(combien), dossiers: vec![Dossier::default(); vivants.len()], date: vieux.date, range: false, complet: vieux.complet, table: vieux.table, abimes: vieux.abimes };
        let poser = |a: &mut Arbre, e: &Entree, parent: u32| {
            let nom = a.noms.len() as u32;
            a.noms.extend_from_slice(&vieux.noms[e.nom as usize..e.nom as usize + e.long as usize]);
            let dossier = if e.dossier == FICHIER { FICHIER } else { neuf[e.dossier as usize] };
            if dossier != FICHIER {
                a.dossiers[dossier as usize].entree = a.entrees.len() as u32;
            }
            a.entrees.push(Entree { nom, parent, dossier, ..*e });
        };
        poser(self, &vieux.entrees[0], 0);
        for d in &vivants {
            let (x, i) = (vieux.dossiers[*d], neuf[*d]);
            let premier = self.entrees.len() as u32;
            for e in &vieux.entrees[x.premier as usize..(x.premier + x.nombre) as usize] {
                poser(self, e, i);
            }
            let y = &mut self.dossiers[i as usize];
            (y.premier, y.nombre, y.ferme) = (premier, x.nombre, x.ferme);
        }
    }

    // ------------------------------------------------------------ D'un programme à l'autre ------

    /// L'écrit tel qu'il est en mémoire : pour le passer d'un programme qui a les droits à celui qui les a demandés.
    pub fn ecrire(&self, f: &mut impl std::io::Write) -> std::io::Result<()> {
        let nombres = [SIGNE, self.racine.len() as u64, self.noms.len() as u64, self.entrees.len() as u64, self.dossiers.len() as u64, self.complet as u64, self.abimes as u64];
        f.write_all(octets(&nombres))?;
        f.write_all(self.racine.as_bytes())?;
        f.write_all(&self.noms)?;
        f.write_all(octets(&self.entrees))?;
        f.write_all(octets(&self.dossiers))
    }
    /// L'inverse. Seule la table d'un disque passe par là. Rien n'est cru : ce qui est abîmé, coupé ou fabriqué est refusé, comme un compte qu'aucun disque n'a. La mémoire n'est prise qu'à mesure que les octets arrivent.
    pub fn reprendre(f: &mut impl std::io::Read) -> std::io::Result<Arbre> {
        let faux = || std::io::Error::from(std::io::ErrorKind::InvalidData);
        let mut n = [0u64; 7];
        f.read_exact(octets_mut(&mut n))?;
        let [signe, r, noms, e, d, complet, abimes] = n;
        if signe != SIGNE || r != 3 || e == 0 || d == 0 || d > e || e > FICHES || noms > (e * NOM).min(u32::MAX as u64) || complet > 1 || abimes > u32::MAX as u64 {
            return Err(faux());
        }
        let racine = String::from_utf8(recevoir(f, r as usize)?).map_err(|_| faux())?;
        let a = Arbre { racine, noms: recevoir(f, noms as usize)?, entrees: recevoir(f, e as usize)?, dossiers: recevoir(f, d as usize)?, range: true, complet: complet != 0, table: true, abimes: abimes as u32, ..Default::default() };
        if a.juste() { Ok(a) } else { Err(faux()) }
    }
    /// Tout se tient : chaque entrée est dans un seul dossier, chaque total est la somme de ce qu'il couvre, et aucun nom ne peut mener ailleurs.
    fn juste(&self) -> bool {
        let (e, d) = (self.entrees.len(), self.dossiers.len());
        if !matches!(self.racine.as_bytes(), [l, b':', b'\\'] if l.is_ascii_alphabetic()) {
            return false;
        }
        let nom = |x: &Entree| self.noms.get(x.nom as usize..x.nom as usize + x.long as usize).and_then(|m| std::str::from_utf8(m).ok());
        let r = &self.entrees[0];
        if nom(r) != Some(&self.racine[..2]) || (r.dossier, r.parent, self.dossiers[0].entree) != (0, 0, 0) {
            return false;
        }
        let bon = |n: &str| !n.is_empty() && n != "." && n != ".." && !n.contains(['\\', '/', '\0']);
        // Un dossier vient toujours après celui qui le contient : sans cela, remonter jusqu'au disque tournerait en rond.
        let entrees = self.entrees.iter().enumerate().skip(1).all(|(n, x)| nom(x).is_some_and(bon) && (x.parent as usize) < d && (x.dossier == FICHIER || (x.dossier as usize) < d && x.dossier > x.parent && self.dossiers[x.dossier as usize].entree as usize == n));
        let dossiers = self.dossiers.iter().enumerate().all(|(n, x)| (x.entree as usize) < e && self.entrees[x.entree as usize].dossier as usize == n && x.premier as u64 + x.nombre as u64 <= e as u64);
        // Autant de places que d'entrées, et chacune chez elle : aucune n'est comptée deux fois, aucune n'est perdue.
        if !entrees || !dossiers || self.dossiers.iter().map(|x| x.nombre as u64).sum::<u64>() != e as u64 - 1 {
            return false;
        }
        self.dossiers.iter().enumerate().rev().all(|(n, x)| {
            let (mut taille, mut fichiers, mut avant) = (0u64, 0u32, u64::MAX);
            for y in &self.entrees[x.premier as usize..(x.premier + x.nombre) as usize] {
                let t = taille.checked_add(y.taille);
                if y.parent as usize != n || y.taille > avant || t.is_none() {
                    return false;
                }
                (taille, avant) = (t.unwrap_or(0), y.taille);
                fichiers = fichiers.saturating_add(if y.dossier == FICHIER { 1 } else { self.dossiers[y.dossier as usize].fichiers });
            }
            taille == self.entrees[x.entree as usize].taille && fichiers == x.fichiers
        })
    }
}
impl Relecture {
    fn noter(&mut self, v: &[Vu]) {
        self.neufs.extend(v.iter().filter(|x| !x.dossier).map(|x| (designer(x.id), (x.taille, x.id))).filter(|x| x.0 .0 != 0));
    }
}
/// `n` valeurs, morceau par morceau : un nombre faux ne fait pas prendre toute la mémoire.
fn recevoir<T: Copy + Default>(f: &mut impl std::io::Read, n: usize) -> std::io::Result<Vec<T>> {
    let (mut v, pas) = (vec![], (1 << 20) / size_of::<T>());
    while v.len() < n {
        let ici = v.len();
        v.resize(n.min(ici + pas), T::default());
        f.read_exact(octets_mut(&mut v[ici..]))?;
    }
    Ok(v)
}
const SIGNE: u64 = u64::from_le_bytes(*b"OMespac2");
fn octets<T: Copy>(v: &[T]) -> &[u8] {
    // Seulement des nombres, sans trou entre eux.
    unsafe { std::slice::from_raw_parts(v.as_ptr().cast(), size_of_val(v)) }
}
fn octets_mut<T: Copy>(v: &mut [T]) -> &mut [u8] {
    unsafe { std::slice::from_raw_parts_mut(v.as_mut_ptr().cast(), size_of_val(v)) }
}
const _: () = assert!(size_of::<Entree>() == 32 && size_of::<Dossier>() == 20);
