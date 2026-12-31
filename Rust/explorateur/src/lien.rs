//! Le fil entre la fenêtre et son aide. L'aide est le même programme, lancé à part : c'est elle qui charge les modules de Windows et des autres logiciels (icônes, miniatures, menu du clic droit, copies).
//! Un module qui se fige ou qui plante n'emporte donc pas la fenêtre, et toute sa mémoire est rendue quand l'aide s'en va.
use crate::operations::{Bilan, Op, Trace};
use crate::toile::Image;
use std::ffi::{OsStr, OsString};
use std::io::{Read, Write};
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Sender};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Voulu {
    /// L'icône de ce genre de fichier, d'après son nom : le disque n'est pas touché.
    Genre = 0,
    /// L'icône de ce fichier-là : un programme, un raccourci, un dossier habillé, un disque.
    Icone = 1,
    Vignette = 2,
    /// Une image à regarder dans l'aperçu.
    Grande = 3,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Clic {
    /// La fenêtre qui demande : le menu se ferme avec elle.
    pub fenetre: isize,
    pub x: i32,
    pub y: i32,
    pub dossier: PathBuf,
    /// Vide : le menu du dossier lui-même.
    pub noms: Vec<OsString>,
    pub etendu: bool,
    /// Sans montrer de menu : fait tout de suite cette action, par exemple « properties ».
    pub verbe: String,
    /// Un seul dossier choisi : on peut l'ouvrir dans un onglet, ou l'épingler.
    pub un_dossier: bool,
    pub epingle: bool,
}
/// Quel menu lire : tout ce que Windows et les programmes proposent, ou seulement un sous-menu de Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quoi {
    Tout = 0,
    Nouveau = 1,
    Avec = 2,
    /// Ce que Windows veut bien épingler : au menu Démarrer, à la barre des tâches.
    Epingler = 3,
}
/// Une ligne d'un menu de Windows. Sans texte : un trait.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LigneWin {
    pub texte: String,
    pub touche: String,
    /// Ce que Windows appelle « copy », « delete »... Vide pour ce qui n'est pas à lui.
    pub verbe: String,
    /// 0 : elle ne lance rien.
    pub commande: u32,
    /// 0 : pas de sous-menu.
    pub sous: u32,
    pub gris: bool,
    pub coche: bool,
    /// Celle du double-clic.
    pub fort: bool,
    pub image: Option<Image>,
    /// Les lignes d'un même programme, réunies ici.
    pub dessous: Vec<LigneWin>,
}
impl LigneWin {
    pub fn trait_(&self) -> bool {
        self.texte.is_empty()
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Demande {
    Image { id: u32, voulu: Voulu, px: u32, attributs: u32, chemin: PathBuf },
    Menu { id: u32, clic: Clic },
    /// Lire un menu sans le montrer : la fenêtre le dessine. Il reste ouvert dans l'aide jusqu'à « Choisir » ou « FermerMenu ».
    Lister { id: u32, quoi: Quoi, clic: Clic },
    /// Le contenu d'un sous-menu de ce menu-là.
    Deplier { id: u32, sous: u32 },
    Choisir { id: u32, commande: u32 },
    /// La fenêtre est passée à autre chose : plus aucun menu ne doit rester à l'écran.
    FermerMenu,
    Operation { id: u32, op: Op },
    Ouvrir { id: u32, chemin: PathBuf },
}
#[derive(Clone, Debug, PartialEq)]
pub enum Reponse {
    /// `nom` : ce que Windows dit de ce genre de fichier. `vraie` : la taille de l'image d'origine.
    Image { id: u32, image: Option<Image>, nom: String, vraie: (u32, u32) },
    /// Le menu est fermé. Un verbe rendu ici est à faire par la fenêtre ; vide, il n'y a plus rien à faire.
    Menu { id: u32, verbe: String },
    Operation { id: u32, bilan: Bilan },
    /// `sous` : 0 pour le menu lui-même. `manque` : une ligne n'a pas pu être lue, seul Windows sait la montrer.
    Lignes { id: u32, sous: u32, lignes: Vec<LigneWin>, manque: bool },
    /// `dossier` : ce n'était pas un fichier, mais un raccourci vers ce dossier.
    Ouvrir { id: u32, dossier: Option<PathBuf>, souci: String },
}

#[derive(Default)]
struct Mots(Vec<u8>);
impl Mots {
    fn n(mut self, v: u32) -> Self {
        self.0.extend(v.to_le_bytes());
        self
    }
    fn s(mut self, v: impl AsRef<OsStr>) -> Self {
        let ici = self.0.len();
        self.0.extend([0; 4]);
        let mut n = 0u32;
        for c in v.as_ref().encode_wide() {
            self.0.extend(c.to_le_bytes());
            n += 1;
        }
        self.0[ici..ici + 4].copy_from_slice(&n.to_le_bytes());
        self
    }
    fn v<T: AsRef<OsStr>>(self, v: &[T]) -> Self {
        v.iter().fold(self.n(v.len() as u32), |m, x| m.s(x))
    }
}
struct Lit<'a>(&'a [u8]);
impl Lit<'_> {
    fn prendre(&mut self, n: usize) -> Option<&[u8]> {
        if n > self.0.len() {
            return None;
        }
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        Some(a)
    }
    fn n(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes(self.prendre(4)?.try_into().ok()?))
    }
    fn s(&mut self) -> Option<OsString> {
        let n = self.n()? as usize;
        let u: Vec<u16> = self.prendre(n.checked_mul(2)?)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(OsString::from_wide(&u))
    }
    fn t(&mut self) -> Option<String> {
        Some(self.s()?.to_string_lossy().into_owned())
    }
    fn p(&mut self) -> Option<PathBuf> {
        Some(self.s()?.into())
    }
    fn v<T: From<OsString>>(&mut self) -> Option<Vec<T>> {
        (0..self.n()?).map(|_| self.s().map(T::from)).collect()
    }
}
fn clic(m: Mots, c: &Clic) -> Mots {
    m.n(c.fenetre as u32).n((c.fenetre >> 32) as u32).n(c.x as u32).n(c.y as u32).s(&c.dossier).v(&c.noms).n(c.etendu as u32 | (c.un_dossier as u32) << 1 | (c.epingle as u32) << 2).s(&c.verbe)
}
fn lire_clic(l: &mut Lit) -> Option<Clic> {
    let fenetre = l.n()? as isize | (l.n()? as isize) << 32;
    let (x, y, dossier, noms, b, verbe) = (l.n()? as i32, l.n()? as i32, l.p()?, l.v()?, l.n()?, l.t()?);
    Some(Clic { fenetre, x, y, dossier, noms, etendu: b & 1 != 0, un_dossier: b & 2 != 0, epingle: b & 4 != 0, verbe })
}
fn image(m: Mots, i: &Option<Image>) -> Mots {
    let mut m = m.n(i.as_ref().map_or(0, |i| i.w)).n(i.as_ref().map_or(0, |i| i.h));
    m.0.extend(i.iter().flat_map(|i| i.px.iter()).flat_map(|p| p.to_le_bytes()));
    m
}
fn lire_image(l: &mut Lit) -> Option<Option<Image>> {
    let (w, h) = (l.n()?, l.n()?);
    let px: Vec<u32> = l.prendre((w as usize).checked_mul(h as usize)?.checked_mul(4)?)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect();
    Some((w > 0 && h > 0).then_some(Image { w, h, px }))
}
fn lignes(m: Mots, v: &[LigneWin]) -> Mots {
    v.iter().fold(m.n(v.len() as u32), |m, l| {
        let m = m.s(&l.texte).s(&l.touche).s(&l.verbe).n(l.commande).n(l.sous).n(l.gris as u32 | (l.coche as u32) << 1 | (l.fort as u32) << 2);
        lignes(image(m, &l.image), &l.dessous)
    })
}
fn lire_lignes(l: &mut Lit) -> Option<Vec<LigneWin>> {
    (0..l.n()?).map(|_| {
        let (texte, touche, verbe, commande, sous, b) = (l.t()?, l.t()?, l.t()?, l.n()?, l.n()?, l.n()?);
        Some(LigneWin { texte, touche, verbe, commande, sous, gris: b & 1 != 0, coche: b & 2 != 0, fort: b & 4 != 0, image: lire_image(l)?, dessous: lire_lignes(l)? })
    }).collect()
}
fn traces(m: Mots, v: &[Trace]) -> Mots {
    v.iter().fold(m.n(v.len() as u32), |m, t| match t {
        Trace::Cree(a) => m.n(0).s(a).s(""),
        Trace::Bouge(a, b) => m.n(1).s(a).s(b),
        Trace::Jete(a, b) => m.n(2).s(a).s(b),
    })
}
fn lire_traces(l: &mut Lit) -> Option<Vec<Trace>> {
    (0..l.n()?).map(|_| {
        let (n, a, b) = (l.n()?, l.p()?, l.p()?);
        Some(match n {
            0 => Trace::Cree(a),
            1 => Trace::Bouge(a, b),
            2 => Trace::Jete(a, b),
            _ => return None,
        })
    }).collect()
}
impl Demande {
    pub fn ecrire(&self) -> Vec<u8> {
        let m = Mots::default();
        match self {
            Demande::Image { id, voulu, px, attributs, chemin } => m.n(1).n(*id).n(*voulu as u32).n(*px).n(*attributs).s(chemin),
            Demande::Menu { id, clic: c } => clic(m.n(2).n(*id), c),
            Demande::Lister { id, quoi, clic: c } => clic(m.n(6).n(*id).n(*quoi as u32), c),
            Demande::Deplier { id, sous } => m.n(7).n(*id).n(*sous),
            Demande::Choisir { id, commande } => m.n(8).n(*id).n(*commande),
            Demande::Operation { id, op } => {
                let m = m.n(3).n(*id);
                match op {
                    Op::Copier { v, vers } => m.n(0).v(v).s(vers),
                    Op::Deplacer { v, vers } => m.n(1).v(v).s(vers),
                    Op::Renommer { chemin, nom } => m.n(2).s(chemin).s(nom),
                    Op::NouveauDossier { dans, nom } => m.n(3).s(dans).s(nom),
                    Op::Jeter { v, sur } => m.n(4).v(v).n(*sur as u32),
                    Op::Effacer { v, sur } => m.n(5).v(v).n(*sur as u32),
                    Op::Restaurer { v, cote } => m.n(7).v(v).n(*cote as u32),
                    Op::Vider { v } => m.n(8).v(v),
                    Op::Annuler { v, quand, sur } => traces(m.n(6), v).n(*quand as u32).n((*quand >> 32) as u32).n(*sur as u32),
                }
            }
            Demande::Ouvrir { id, chemin } => m.n(4).n(*id).s(chemin),
            Demande::FermerMenu => m.n(5).n(0),
        }.0
    }
    pub fn lire(o: &[u8]) -> Option<Demande> {
        let mut l = Lit(o);
        let (quoi, id) = (l.n()?, l.n()?);
        Some(match quoi {
            1 => {
                let voulu = [Voulu::Genre, Voulu::Icone, Voulu::Vignette, Voulu::Grande][(l.n()? as usize).min(3)];
                Demande::Image { id, voulu, px: l.n()?, attributs: l.n()?, chemin: l.p()? }
            }
            2 => Demande::Menu { id, clic: lire_clic(&mut l)? },
            3 => Demande::Operation {
                id,
                op: match l.n()? {
                    0 => Op::Copier { v: l.v()?, vers: l.p()? },
                    1 => Op::Deplacer { v: l.v()?, vers: l.p()? },
                    2 => Op::Renommer { chemin: l.p()?, nom: l.t()? },
                    3 => Op::NouveauDossier { dans: l.p()?, nom: l.t()? },
                    4 => Op::Jeter { v: l.v()?, sur: l.n()? != 0 },
                    5 => Op::Effacer { v: l.v()?, sur: l.n()? != 0 },
                    6 => Op::Annuler { v: lire_traces(&mut l)?, quand: l.n()? as i64 | (l.n()? as i64) << 32, sur: l.n()? != 0 },
                    7 => Op::Restaurer { v: l.v()?, cote: l.n()? != 0 },
                    8 => Op::Vider { v: l.v()? },
                    _ => return None,
                },
            },
            4 => Demande::Ouvrir { id, chemin: l.p()? },
            5 => Demande::FermerMenu,
            6 => Demande::Lister { id, quoi: [Quoi::Tout, Quoi::Nouveau, Quoi::Avec, Quoi::Epingler][(l.n()? as usize).min(3)], clic: lire_clic(&mut l)? },
            7 => Demande::Deplier { id, sous: l.n()? },
            8 => Demande::Choisir { id, commande: l.n()? },
            _ => return None,
        })
    }
}
impl Reponse {
    pub fn ecrire(&self) -> Vec<u8> {
        let m = Mots::default();
        match self {
            Reponse::Image { id, image: i, nom, vraie } => image(m.n(1).n(*id).s(nom).n(vraie.0).n(vraie.1), i),
            Reponse::Lignes { id, sous, lignes: v, manque } => lignes(m.n(5).n(*id).n(*sous).n(*manque as u32), v),
            Reponse::Menu { id, verbe } => m.n(2).n(*id).s(verbe),
            Reponse::Operation { id, bilan: b } => traces(traces(m.n(3).n(*id), &b.traces), &b.reste).v(&b.neufs).v(&b.definitifs).v(&b.pris).n(b.arrete as u32).s(&b.question).s(&b.souci),
            Reponse::Ouvrir { id, dossier, souci } => m.n(4).n(*id).s(dossier.as_deref().unwrap_or(Path::new(""))).s(souci),
        }.0
    }
    pub fn lire(o: &[u8]) -> Option<Reponse> {
        let mut l = Lit(o);
        let (quoi, id) = (l.n()?, l.n()?);
        Some(match quoi {
            1 => {
                let (nom, vraie) = (l.t()?, (l.n()?, l.n()?));
                Reponse::Image { id, image: lire_image(&mut l)?, nom, vraie }
            }
            2 => Reponse::Menu { id, verbe: l.t()? },
            3 => {
                let (traces, reste, neufs, definitifs, pris, arrete) = (lire_traces(&mut l)?, lire_traces(&mut l)?, l.v()?, l.v()?, l.v()?, l.n()? != 0);
                Reponse::Operation { id, bilan: Bilan { traces, reste, neufs, definitifs, pris, arrete, question: l.t()?, souci: l.t()? } }
            }
            4 => Reponse::Ouvrir { id, dossier: Some(l.p()?).filter(|p| !p.as_os_str().is_empty()), souci: l.t()? },
            5 => {
                let (sous, manque) = (l.n()?, l.n()? != 0);
                Reponse::Lignes { id, sous, lignes: lire_lignes(&mut l)?, manque }
            }
            _ => return None,
        })
    }
}
/// Un message : sa longueur, puis lui.
pub fn envoyer(f: &mut impl Write, o: &[u8]) -> std::io::Result<()> {
    f.write_all(&(o.len() as u32).to_le_bytes())?;
    f.write_all(o)?;
    f.flush()
}
pub fn recevoir(f: &mut impl Read) -> Option<Vec<u8>> {
    let mut n = [0; 4];
    f.read_exact(&mut n).ok()?;
    let n = u32::from_le_bytes(n) as usize;
    if n > 256 << 20 {
        return None;
    }
    let mut o = vec![0; n];
    f.read_exact(&mut o).ok()?;
    Some(o)
}

/// L'aide, vue de la fenêtre. Elle est lancée à la première demande.
#[cfg_attr(test, allow(dead_code))]
pub struct Aide {
    arguments: Vec<OsString>,
    vers: Option<(Sender<Vec<u8>>, Child)>,
    /// Change à chaque lancement : ce que dit une aide déjà partie ne compte plus.
    pub tour: u32,
}
impl Aide {
    pub fn nouvelle(arguments: Vec<OsString>) -> Aide {
        Aide { arguments, vers: None, tour: 0 }
    }
    pub fn ouverte(&self) -> bool {
        self.vers.is_some()
    }
    pub fn numero(&self) -> Option<u32> {
        self.vers.as_ref().map(|v| v.1.id())
    }
    /// `dire` est appelé d'un autre fil : une réponse, ou `None` quand l'aide est partie.
    #[cfg_attr(test, allow(dead_code))]
    pub fn demander(&mut self, d: &Demande, dire: impl Fn(u32, Option<Reponse>) + Send + 'static) -> std::io::Result<()> {
        if self.vers.is_none() {
            self.tour += 1;
            let tour = self.tour;
            let mut p = Command::new(std::env::current_exe()?).arg("--aide").args(&self.arguments).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
            let (mut entree, mut sortie) = (p.stdin.take().ok_or(std::io::ErrorKind::BrokenPipe)?, p.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?);
            let (v, r) = channel::<Vec<u8>>();
            let petit = || std::thread::Builder::new().stack_size(64 << 10);
            // Écrire à part : une aide figée ne retient pas la fenêtre.
            petit().spawn(move || {
                while let Ok(o) = r.recv() {
                    if envoyer(&mut entree, &o).is_err() {
                        break;
                    }
                }
            })?;
            petit().spawn(move || {
                while let Some(r) = recevoir(&mut sortie).and_then(|o| Reponse::lire(&o)) {
                    dire(tour, Some(r));
                }
                dire(tour, None);
            })?;
            self.vers = Some((v, p));
        }
        self.vers.as_ref().map(|v| v.0.send(d.ecrire())).ok_or(std::io::ErrorKind::BrokenPipe)?.map_err(|_| std::io::ErrorKind::BrokenPipe.into())
    }
    /// Plus rien à lui demander : elle s'en va dès que ce qu'elle a commencé est fini.
    pub fn quitter(&mut self) {
        self.vers = None;
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour() {
        let p = PathBuf::from;
        let bizarre = PathBuf::from(OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xD800, 0x61]));
        let clic = Clic { fenetre: -7, x: -1200, y: 40, dossier: p("C:\\é"), noms: vec!["a".into(), "b c".into()], etendu: true, verbe: "properties".into(), un_dossier: true, epingle: false };
        let ops = vec![
            Op::Copier { v: vec![p("a"), bizarre.clone()], vers: p("b") },
            Op::Deplacer { v: vec![], vers: p("b") },
            Op::Renommer { chemin: p("a"), nom: "n".into() },
            Op::NouveauDossier { dans: p("a"), nom: "n".into() },
            Op::Jeter { v: vec![p("a")], sur: true },
            Op::Effacer { v: vec![p("a")], sur: true },
            Op::Restaurer { v: vec![p("a")], cote: true },
            Op::Vider { v: vec![bizarre.clone()] },
            Op::Annuler { v: vec![Trace::Cree(p("a")), Trace::Bouge(p("a"), p("b")), Trace::Jete(p("a"), p("c"))], quand: 133_800_000_000_000_001, sur: true },
        ];
        let mut v = vec![Demande::Image { id: 7, voulu: Voulu::Vignette, px: 96, attributs: 32, chemin: bizarre.clone() }, Demande::Menu { id: 8, clic: clic.clone() }, Demande::Lister { id: 9, quoi: Quoi::Avec, clic }, Demande::Deplier { id: 9, sous: 3 }, Demande::Choisir { id: 9, commande: 40 }, Demande::FermerMenu, Demande::Ouvrir { id: 1, chemin: bizarre.clone() }];
        v.extend(ops.into_iter().map(|op| Demande::Operation { id: 9, op }));
        for d in v {
            let o = d.ecrire();
            assert_eq!(Demande::lire(&o), Some(d));
            for n in 0..o.len() {
                assert!(Demande::lire(&o[..n]).is_none(), "un message coupé est refusé");
            }
        }
        for r in [
            Reponse::Image { id: 1, image: Some(Image { w: 2, h: 1, px: vec![1, 0xff00_0002] }), nom: "Image".into(), vraie: (4000, 3000) },
            Reponse::Image { id: 1, image: None, nom: String::new(), vraie: (0, 0) },
            Reponse::Lignes { id: 5, sous: 2, manque: true, lignes: vec![LigneWin { texte: "Git".into(), image: Some(Image { w: 1, h: 1, px: vec![9] }), dessous: vec![LigneWin { texte: "é".into(), touche: "Ctrl+C".into(), verbe: "copy".into(), commande: 3, sous: 4, gris: true, coche: true, fort: true, ..Default::default() }], ..Default::default() }, LigneWin::default()] },
            Reponse::Menu { id: 2, verbe: "rename".into() },
            Reponse::Operation { id: 3, bilan: Bilan { traces: vec![Trace::Bouge(p("a"), p("b"))], neufs: vec![p("b")], arrete: true, definitifs: vec![p("d")], pris: vec![p("f")], reste: vec![Trace::Cree(p("e"))], question: "q".into(), souci: "s".into() } },
            Reponse::Ouvrir { id: 4, dossier: Some(bizarre), souci: String::new() },
        ] {
            assert_eq!(Reponse::lire(&r.ecrire()), Some(r));
        }
        let mut o = vec![];
        envoyer(&mut o, b"abc").unwrap();
        assert_eq!(recevoir(&mut &o[..]).as_deref(), Some(&b"abc"[..]));
        assert_eq!(recevoir(&mut &o[..5]), None);
    }
}
