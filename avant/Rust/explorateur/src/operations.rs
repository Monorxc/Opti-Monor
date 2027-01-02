//! Copier, déplacer, renommer, jeter : c'est Windows qui le fait (IFileOperation), avec ses questions, sa barre d'avancement et sa demande de droits. Ici, ce qui est permis, et ce qu'il faut retenir pour annuler.
//!
//! - Supprimer met à la Corbeille. Avant : les gardes de `espace`. Pendant : si Windows s'apprête à effacer pour de bon, tout s'arrête et la question est posée.
//! - Effacer pour de bon n'arrive que par `Op::Effacer`, que la fenêtre n'envoie qu'après avoir demandé.
//! - Dans les essais (`cargo test`, ou la version « scenario »), tout est enfermé dans un dossier et la Corbeille est fausse : la vraie n'y est même pas appelable.
use crate::chemins;
use crate::langue::{t, tf};
use espace::corbeille::{Garde, Refus};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    Copier { v: Vec<PathBuf>, vers: PathBuf },
    Deplacer { v: Vec<PathBuf>, vers: PathBuf },
    Renommer { chemin: PathBuf, nom: String },
    /// Le nom reçoit un numéro s'il est déjà pris.
    NouveauDossier { dans: PathBuf, nom: String },
    /// `sur` : la personne a répondu oui à la question.
    Jeter { v: Vec<PathBuf>, sur: bool },
    /// Sans `sur`, rien n'est effacé : la question revient, avec ce qu'il faut savoir.
    Effacer { v: Vec<PathBuf>, sur: bool },
    /// Des éléments de la Corbeille (`$R…`), chacun d'où il vient. `cote` : la place est prise, et la personne veut bien d'un autre nom.
    Restaurer { v: Vec<PathBuf>, cote: bool },
    /// Des éléments de la Corbeille, effacés pour de bon. La fenêtre a déjà demandé, en disant combien et de quelle taille.
    Vider { v: Vec<PathBuf> },
    /// `quand` : la fin de l'opération à défaire. Ce qui a changé depuis n'est pas jeté sans demander.
    Annuler { v: Vec<Trace>, quand: i64, sur: bool },
}
impl Op {
    /// Si elle tombe en route : ce qui restera à défaire.
    pub fn a_defaire(&self) -> Vec<Trace> {
        if let Op::Annuler { v, .. } = self { v.clone() } else { vec![] }
    }
}
/// Ce qui a été fait, pour pouvoir le défaire.
#[derive(Clone, Debug, PartialEq)]
pub enum Trace {
    Cree(PathBuf),
    /// De, vers.
    Bouge(PathBuf, PathBuf),
    /// Sa place d'avant, sa place dans la Corbeille.
    Jete(PathBuf, PathBuf),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bilan {
    pub traces: Vec<Trace>,
    /// À choisir dans la liste.
    pub neufs: Vec<PathBuf>,
    /// La personne, ou un refus, a tout arrêté.
    pub arrete: bool,
    /// Une question à poser avant d'aller plus loin. Rien de ce qui reste n'a été touché.
    pub question: String,
    /// Répondre oui effacera ceux-là pour de bon, et seulement eux. Vide : la question porte sur la même opération.
    pub definitifs: Vec<PathBuf>,
    /// Des éléments de la Corbeille dont la place d'origine est prise. Répondre oui les remet à côté, sans rien remplacer.
    pub pris: Vec<PathBuf>,
    /// Ce qui n'a pas pu être défait : pour réessayer.
    pub reste: Vec<Trace>,
    pub souci: String,
}

/// Le seul dossier où les essais peuvent agir.
#[cfg(any(test, feature = "scenario"))]
pub static ESSAI: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
#[cfg(any(test, feature = "scenario"))]
fn hors_essai(op: &Op) -> bool {
    let v: Vec<&PathBuf> = match op {
        Op::Copier { v, vers } | Op::Deplacer { v, vers } => v.iter().chain([vers]).collect(),
        Op::Renommer { chemin, .. } => vec![chemin],
        Op::NouveauDossier { dans, .. } => vec![dans],
        Op::Jeter { v, .. } | Op::Effacer { v, .. } | Op::Restaurer { v, .. } | Op::Vider { v } => v.iter().collect(),
        Op::Annuler { v, .. } => v.iter().flat_map(|t| match t {
            Trace::Cree(a) => vec![a],
            Trace::Bouge(a, b) | Trace::Jete(a, b) => vec![a, b],
        }).collect(),
    };
    !ESSAI.get().is_some_and(|r| v.iter().all(|p| chemins::dedans(p, r) && !chemins::meme(p, r) || matches!(op, Op::NouveauDossier { .. } | Op::Copier { .. } | Op::Deplacer { .. }) && chemins::dedans(p, r)))
}

fn chemin_de(i: &IShellItem) -> Option<PathBuf> {
    unsafe {
        let p = i.GetDisplayName(SIGDN_FILESYSPATH).or_else(|_| i.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)).ok()?;
        let s: std::ffi::OsString = std::os::windows::ffi::OsStringExt::from_wide(p.as_wide());
        CoTaskMemFree(Some(p.0.cast()));
        Some(s.into())
    }
}
pub fn existe(p: &Path) -> bool {
    let c = chemins::long(p);
    unsafe { GetFileAttributesW(PCWSTR(c.as_ptr())) != INVALID_FILE_ATTRIBUTES }
}
/// « a. » ou « a  » : Windows lirait « a », le voisin. Rien n'est tenté sur un tel nom.
pub fn trompeur(p: &Path) -> bool {
    p.components().any(|c| matches!(c, std::path::Component::Normal(n) if n.to_string_lossy().ends_with(['.', ' '])))
}
/// L'objet de Windows pour ce chemin. Trop long pour lui, il est pris morceau par morceau.
pub fn objet(p: &Path) -> Result<IShellItem> {
    if trompeur(p) {
        return Err(ERROR_INVALID_NAME.to_hresult().into());
    }
    let c = chemins::large(p);
    unsafe {
        SHCreateItemFromParsingName(PCWSTR(c.as_ptr()), None).or_else(|e: Error| match (p.parent(), p.file_name()) {
            (Some(d), Some(n)) if c.len() > 260 => SHCreateItemFromRelativeName(&objet(d)?, PCWSTR(chemins::large(n).as_ptr()), None),
            _ => Err(e),
        })
    }
}

/// Le dernier dossier ouvert : prendre ses éléments un par un par leur seul nom va cent fois plus vite que par leur chemin entier.
#[derive(Default)]
pub struct Voisins(RefCell<Option<(PathBuf, IShellFolder, IShellItem)>>);
impl Voisins {
    fn dossier(&self, d: &Path) -> Result<IShellItem> {
        if !self.0.borrow().as_ref().is_some_and(|x| x.0 == d) {
            let i = objet(d)?;
            let f = unsafe { i.BindToHandler(None, &BHID_SFObject)? };
            *self.0.borrow_mut() = Some((d.into(), f, i));
        }
        self.0.borrow().as_ref().map(|x| x.2.clone()).ok_or(E_FAIL.into())
    }
    pub fn de(&self, p: &Path) -> Result<IShellItem> {
        let (Some(d), Some(n), false) = (p.parent(), p.file_name(), trompeur(p)) else { return objet(p) };
        // Certains dossiers ne s'ouvrent pas comme les autres, celui de la Corbeille par exemple.
        let ouvert = self.dossier(d).is_ok();
        let r = self.0.borrow().as_ref().filter(|_| ouvert).map(|(_, f, _)| unsafe {
            let mut x = std::ptr::null_mut();
            f.ParseDisplayName(HWND::default(), None, PCWSTR(chemins::large(n).as_ptr()), None, &mut x, std::ptr::null_mut())?;
            let i = SHCreateItemWithParent(None, f, x);
            CoTaskMemFree(Some(x.cast()));
            i
        });
        // Refusé ainsi : son chemin entier dira pourquoi.
        r.and_then(Result::ok).map_or_else(|| objet(p), Ok)
    }
}

#[derive(Default)]
struct Notes {
    traces: Vec<Trace>,
    neufs: Vec<PathBuf>,
    /// Déjà là avant : un dossier où l'on ajoute, un fichier remplacé. Annuler n'y touchera pas.
    avant: HashSet<String>,
    /// Windows voulait les effacer pour de bon : refusés.
    refuses: Vec<PathBuf>,
    /// Il l'a fait quand même, malgré ses propres règles.
    perdus: Vec<PathBuf>,
}
/// Écoute ce que Windows fait, et note de quoi le défaire.
#[implement(IFileOperationProgressSink)]
struct Oreille {
    n: Rc<RefCell<Notes>>,
    /// Refuse tout effacement qui ne passe pas par la Corbeille.
    corbeille: bool,
}
fn bas(p: &Path) -> String {
    p.to_string_lossy().to_lowercase()
}
impl Oreille_Impl {
    /// Avant une copie ou un déplacement : y a-t-il déjà quelque chose à ce nom ?
    fn regarder(&self, i: Ref<IShellItem>, d: Ref<IShellItem>, nom: &PCWSTR) {
        let Some(d) = d.as_ref().and_then(chemin_de) else { return };
        let nom = if nom.is_null() { None } else { unsafe { nom.to_string().ok() }.filter(|n| !n.is_empty()) };
        let Some(p) = nom.map(|n| d.join(n)).or_else(|| Some(d.join(chemin_de(i.as_ref()?)?.file_name()?))) else { return };
        if existe(&p) {
            self.n.borrow_mut().avant.insert(bas(&p));
        }
    }
    fn neuf(&self, hr: HRESULT, neuf: Ref<IShellItem>) -> Option<PathBuf> {
        let p = chemin_de(hr.is_ok().then(|| neuf.as_ref()).flatten()?)?;
        self.n.borrow_mut().neufs.push(p.clone());
        (!self.n.borrow().avant.contains(&bas(&p))).then_some(p)
    }
    fn bouge(&self, i: Ref<IShellItem>, hr: HRESULT, neuf: Ref<IShellItem>) {
        if let (Some(b), Some(a)) = (self.neuf(hr, neuf), i.as_ref().and_then(chemin_de)) {
            self.n.borrow_mut().traces.push(Trace::Bouge(a, b));
        }
    }
}
impl IFileOperationProgressSink_Impl for Oreille_Impl {
    fn PreCopyItem(&self, _: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, nom: &PCWSTR) -> Result<()> {
        self.regarder(i, d, nom);
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        if let Some(p) = self.neuf(hr, neuf) {
            self.n.borrow_mut().traces.push(Trace::Cree(p));
        }
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, i: Ref<IShellItem>, d: Ref<IShellItem>, nom: &PCWSTR) -> Result<()> {
        self.regarder(i, d, nom);
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, i: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        self.bouge(i, hr, neuf);
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, i: Ref<IShellItem>, nom: &PCWSTR) -> Result<()> {
        // Un dossier peut fusionner avec celui qui a déjà ce nom : annuler n'emportera pas l'autre.
        if let (Some(a), Ok(n)) = (i.as_ref().and_then(chemin_de), unsafe { nom.to_string() }) {
            let p = a.with_file_name(n);
            if bas(&p) != bas(&a) && existe(&p) {
                self.n.borrow_mut().avant.insert(bas(&p));
            }
        }
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, i: Ref<IShellItem>, _: &PCWSTR, hr: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        self.bouge(i, hr, neuf);
        Ok(())
    }
    fn PreDeleteItem(&self, dwflags: u32, i: Ref<IShellItem>) -> Result<()> {
        if self.corbeille && dwflags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.n.borrow_mut().refuses.push(i.as_ref().and_then(chemin_de).unwrap_or_default());
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, i: Ref<IShellItem>, hr: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        if let (true, Some(a)) = (hr.is_ok(), i.as_ref().and_then(chemin_de)) {
            let mut n = self.n.borrow_mut();
            match neuf.as_ref().and_then(chemin_de) {
                Some(b) => n.traces.push(Trace::Jete(a, b)),
                None if self.corbeille => n.perdus.push(a),
                None => {}
            }
        }
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, hr: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        if let Some(p) = self.neuf(hr, neuf) {
            self.n.borrow_mut().traces.push(Trace::Cree(p));
        }
        Ok(())
    }
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

/// Une opération de Windows, préparée par `quoi`, puis lancée d'un coup.
pub fn passer(drapeaux: FILEOPERATION_FLAGS, corbeille: bool, quoi: impl FnOnce(&IFileOperation, &Voisins) -> Result<()>) -> Bilan {
    let n = Rc::new(RefCell::new(Notes::default()));
    let r = (|| -> Result<bool> {
        unsafe {
            let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            // Un essai automatique ne doit jamais attendre une réponse.
            let muet = if cfg!(test) { FOF_NO_UI } else { FILEOPERATION_FLAGS(0) };
            o.SetOperationFlags(drapeaux | FOFX_SHOWELEVATIONPROMPT | muet)?;
            let oreille: IFileOperationProgressSink = Oreille { n: n.clone(), corbeille }.into();
            let c = o.Advise(&oreille)?;
            quoi(&o, &Voisins::default())?;
            let r = o.PerformOperations();
            let arrete = o.GetAnyOperationsAborted()?.as_bool();
            let _ = o.Unadvise(c);
            match r {
                Err(e) if !arrete => Err(e),
                _ => Ok(arrete),
            }
        }
    })();
    let n = n.take();
    let mut b = Bilan { traces: elaguer(n.traces), neufs: n.neufs, definitifs: n.refuses, ..Default::default() };
    match r {
        Ok(a) => b.arrete = a,
        // Annulé par la personne dans une fenêtre de Windows.
        Err(e) if e.code() == ERROR_CANCELLED.to_hresult() || e.code() == COPYENGINE_E_USER_CANCELLED => b.arrete = true,
        Err(e) => (b.arrete, b.souci) = (true, dire(&e)),
    }
    if !n.perdus.is_empty() {
        b.souci = tf("Windows n'est pas passé par la Corbeille et a effacé pour de bon : %1.", &[&noms(&n.perdus)]);
    }
    b
}
pub fn dire(e: &Error) -> String {
    match e.code() {
        c if c == ERROR_FILE_NOT_FOUND.to_hresult() || c == ERROR_PATH_NOT_FOUND.to_hresult() => t("Il n'est plus là.").into(),
        E_ACCESSDENIED => t("Windows ne le permet pas.").into(),
        c if c == ERROR_INVALID_NAME.to_hresult() => t("Un nom finit par un point ou une espace : Windows le confondrait avec un autre, rien n'a été fait.").into(),
        c => {
            let m = e.message().trim().trim_end_matches('.').to_string();
            tf("Windows a refusé : %1", &[&if m.is_empty() { format!("0x{:08X}", c.0) } else { m }])
        }
    }
}
/// Ce qui est dans un dossier déjà noté bouge ou s'en va avec lui.
fn elaguer(v: Vec<Trace>) -> Vec<Trace> {
    let cle = |t: &Trace| match t {
        Trace::Cree(a) => bas(a),
        Trace::Bouge(a, _) | Trace::Jete(a, _) => bas(a),
    };
    let tous: HashSet<String> = v.iter().map(cle).collect();
    v.into_iter().filter(|t| !Path::new(&cle(t)).ancestors().skip(1).any(|p| tous.contains(p.to_string_lossy().as_ref()))).collect()
}
pub fn deplacer_un(o: &IFileOperation, sources: &Voisins, dossiers: &Voisins, de: &Path, vers: &Path) -> Result<()> {
    let (d, n) = vers.parent().zip(vers.file_name()).ok_or(E_INVALIDARG)?;
    unsafe { o.MoveItem(&sources.de(de)?, &dossiers.dossier(d)?, PCWSTR(chemins::large(n).as_ptr()), None) }
}

/// « a », « b », « c » et 4 autres.
pub fn noms(v: &[PathBuf]) -> String {
    let mut s = v.iter().take(3).map(|p| tf("« %1 »", &[&chemins::nom(p)])).collect::<Vec<_>>().join(", ");
    match v.len() {
        0..=3 => {}
        4 => s += t(" et un autre"),
        n => s += &tf(" et %1 autres", &[&(n - 3)]),
    }
    s
}
/// Met à la Corbeille. Ce que Windows voudrait effacer pour de bon est laissé en place et rendu dans `definitifs` ; les autres y vont.
fn corbeille(v: &[PathBuf]) -> Bilan {
    corbeille_avec(v, &une_fois)
}
fn corbeille_avec(v: &[PathBuf], operation: &dyn Fn(&[PathBuf]) -> Bilan) -> Bilan {
    let (mut tout, mut a_faire) = (Bilan::default(), v.to_vec());
    while !a_faire.is_empty() {
        let b = operation(&a_faire);
        tout.traces.extend(b.traces);
        // Gardé, même si la suite se passe bien : il peut dire que quelque chose est perdu.
        let avant = std::mem::take(&mut tout.souci);
        tout.souci = [avant, b.souci].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(" ");
        let combien = a_faire.len();
        // Un refus arrête toute l'opération de Windows : on recommence sans celui-là.
        let refuses: Vec<PathBuf> = a_faire.iter().filter(|p| b.definitifs.iter().any(|r| chemins::dedans(r, p))).cloned().collect();
        a_faire.retain(|p| !refuses.contains(p) && existe(p));
        tout.definitifs.extend(refuses);
        if b.definitifs.is_empty() || a_faire.len() == combien {
            tout.arrete = b.arrete || !b.definitifs.is_empty();
            if tout.souci.is_empty() && !b.definitifs.is_empty() {
                tout.souci = t("Windows ne peut pas le mettre à la Corbeille : rien de plus n'a été touché.").into();
            }
            break;
        }
    }
    tout
}
/// La vraie Corbeille.
#[cfg(not(any(test, feature = "scenario")))]
fn une_fois(v: &[PathBuf]) -> Bilan {
    // « WANTNUKEWARNING » : si nos deux barrières se trompaient, Windows demanderait encore.
    passer(FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING, true, |o, x| {
        v.iter().try_for_each(|p| unsafe { o.DeleteItem(&x.de(p)?, None) })
    })
}
/// Une fausse Corbeille : un dossier de l'essai.
#[cfg(any(test, feature = "scenario"))]
fn une_fois(v: &[PathBuf]) -> Bilan {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let Some(d) = ESSAI.get().map(|r| r.join("fausse-corbeille")) else { return Bilan::default() };
    let _ = std::fs::create_dir_all(&d);
    let paires: Vec<(PathBuf, PathBuf)> = v.iter().map(|p| {
        let e = p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
        let vers = d.join(format!("$R{}-{}{e}", std::process::id(), N.fetch_add(1, Ordering::Relaxed)));
        // Comme Windows : la fiche d'abord, l'élément ensuite.
        let taille = if p.is_dir() { crate::corbeille::peser(p) } else { std::fs::metadata(p).map_or(0, |m| m.len()) };
        let _ = std::fs::write(crate::corbeille::fiche_de(&vers), crate::corbeille::ecrire_fiche(&crate::corbeille::Fiche { origine: p.clone(), taille, quand: crate::appli::maintenant() }));
        (p.clone(), vers)
    }).collect();
    let mut b = passer(FOF_NOCONFIRMATION, true, |o, x| {
        let ou = Voisins::default();
        paires.iter().try_for_each(|(a, b)| deplacer_un(o, x, &ou, a, b))
    });
    b.traces = b.traces.into_iter().map(|t| if let Trace::Bouge(a, b) = t { Trace::Jete(a, b) } else { t }).collect();
    b.neufs.clear();
    paires.iter().for_each(|x| crate::corbeille::oublier(&x.1));
    b
}

/// Ce qu'il faut savoir avant de supprimer.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Motif {
    Systeme,
    Programmes,
    EnLigne,
    Cache,
    Pleine,
    SansCorbeille,
    TropGros,
    TropLong,
}
#[derive(Default)]
struct Motifs(Vec<(Motif, Vec<PathBuf>)>);
impl Motifs {
    fn noter(&mut self, m: Motif, p: &Path) {
        match self.0.iter_mut().find(|x| x.0 == m) {
            Some(x) if x.1.last().is_some_and(|d| d == p) => {}
            Some(x) => x.1.push(p.into()),
            None => self.0.push((m, vec![p.into()])),
        }
    }
    /// Tous, un par ligne : un « oui » porte sur tout ce qui est écrit, et rien d'autre.
    fn dire(&self) -> String {
        self.0.iter().map(|(m, v)| {
            let n = noms(v);
            match m {
                Motif::Systeme => tf("Sert à Windows : %1.", &[&n]),
                Motif::Programmes => tf("Fait partie d'un jeu ou d'un logiciel installé, mieux vaut le désinstaller : %1.", &[&n]),
                Motif::EnLigne => tf("Aussi sur Internet (OneDrive ou autre), le supprimer ici le retire de tes autres appareils : %1.", &[&n]),
                Motif::Cache => tf("Windows ne laisse pas voir tout ce que contient : %1.", &[&n]),
                Motif::Pleine => t("La Corbeille n'a plus assez de place : Windows effacera pour de bon ce qu'elle contient de plus ancien.").into(),
                Motif::SansCorbeille => tf("Ce disque n'a pas de Corbeille : %1.", &[&n]),
                Motif::TropGros => tf("Trop gros pour la Corbeille : %1.", &[&n]),
                Motif::TropLong => tf("Chemin trop long pour la Corbeille : %1.", &[&n]),
            }
        }).collect::<Vec<_>>().join("\n")
    }
}
/// Ceux-là ne se suppriment, ne se déplacent et ne se renomment jamais d'ici.
fn defendu(p: &Path, r: Option<&Refus>) -> Option<String> {
    let nom = chemins::nom(p);
    let au_bord = p.parent().is_some_and(chemins::est_racine);
    // Un ancien « Windows » sur un autre disque ne sert plus à celui-ci : une question suffit.
    let de_windows = std::env::var_os("SystemRoot").is_some_and(|w| chemins::meme(&chemins::racine(Path::new(&w)), &chemins::racine(p)));
    match r? {
        Refus::Racine => Some(t("Un disque entier ne se supprime pas et ne se déplace pas.").into()),
        Refus::Profil => Some(tf("« %1 » est un dossier du compte Windows : il ne se supprime pas et ne se déplace pas d'ici.", &[&nom])),
        // « C:\\Users », « C:\\ProgramData »...
        Refus::Systeme if au_bord && de_windows => Some(tf("« %1 » sert à Windows : il ne se supprime pas et ne se déplace pas d'ici.", &[&nom])),
        _ => None,
    }
}
#[derive(Default)]
struct Pesee {
    non: Option<String>,
    motifs: Motifs,
    /// Pourquoi ceux de `definitifs` ne peuvent pas aller à la Corbeille.
    pourquoi: Motifs,
    jetables: Vec<PathBuf>,
    definitifs: Vec<PathBuf>,
}
/// Regarde chacun, puis tous ensemble : dix fois 5 Go peuvent faire déborder une Corbeille où chacun tiendrait.
fn peser(v: &[PathBuf], garde: &Garde) -> Pesee {
    let mut r = Pesee::default();
    let arret = Arc::new(AtomicBool::new(false));
    // Les éléments d'un même dossier vont dans la même Corbeille : elle n'est regardée qu'une fois.
    let mut places: Vec<(PathBuf, std::result::Result<espace::corbeille::Reste, Refus>)> = vec![];
    let mut sommes: Vec<(espace::corbeille::Reste, u64)> = vec![];
    for p in v {
        let c = p.to_string_lossy();
        let refus = garde.refuse(&c);
        r.non = defendu(p, refus.as_ref()).or_else(|| matches!(refus, Some(Refus::Introuvable | Refus::Parti)).then(|| tf("« %1 » n'est plus là, ou Windows ne laisse pas y toucher.", &[&chemins::nom(p)])));
        if r.non.is_some() {
            return r;
        }
        match refus {
            Some(Refus::Systeme | Refus::Protege) => r.motifs.noter(Motif::Systeme, p),
            Some(Refus::Programmes) => r.motifs.noter(Motif::Programmes, p),
            Some(Refus::EnLigne | Refus::ContientEnLigne | Refus::Synchronise) => r.motifs.noter(Motif::EnLigne, p),
            _ => {}
        }
        if garde.partage(&c) {
            r.motifs.noter(Motif::EnLigne, p);
        }
        let definitif = |r: &mut Pesee, m: Motif| {
            r.pourquoi.noter(m, p);
            r.definitifs.push(p.clone());
        };
        let dossier = p.parent().unwrap_or(p).to_path_buf();
        let place = match places.iter().find(|x| x.0 == dossier) {
            Some(x) => x.1.clone(),
            None => {
                let x = espace::corbeille::reste(&c);
                places.push((dossier, x.clone()));
                x
            }
        };
        let place = match place {
            Err(Refus::SansCorbeille) => {
                definitif(&mut r, Motif::SansCorbeille);
                continue;
            }
            x => x.ok(),
        };
        if c.encode_utf16().count() >= 259 {
            definitif(&mut r, Motif::TropLong);
            continue;
        }
        let taille = match std::fs::symlink_metadata(p) {
            // Une jonction : seul le lien part.
            _ if refus == Some(Refus::Lien) => 0,
            Ok(m) if m.is_dir() => {
                let l = espace::Lecture::avec(&c, arret.clone());
                match l.faire() {
                    Some(a) => {
                        if a.en_ligne() > 0 {
                            r.motifs.noter(Motif::EnLigne, p);
                        }
                        if a.fermes() > 0 {
                            r.motifs.noter(Motif::Cache, p);
                        }
                        l.contenu().max(a.compte().0)
                    }
                    None => {
                        r.motifs.noter(Motif::Cache, p);
                        0
                    }
                }
            }
            Ok(m) => m.len(),
            Err(_) => 0,
        };
        if place.as_ref().and_then(|x| x.limite).is_some_and(|l| taille > l) {
            definitif(&mut r, Motif::TropGros);
            continue;
        }
        if let Some(x) = place {
            match sommes.iter_mut().find(|s| s.0.disque == x.disque) {
                Some(s) => s.1 = s.1.saturating_add(taille),
                None => sommes.push((x, taille)),
            }
        }
        r.jetables.push(p.clone());
    }
    if sommes.iter().any(|(x, s)| matches!((x.limite, x.dedans), (Some(l), Some(d)) if s.saturating_add(d) > l)) {
        r.motifs.noter(Motif::Pleine, Path::new(""));
    }
    r
}
/// « 3 éléments seront effacés pour de bon. » Et lesquels.
fn pour_de_bon(v: &[PathBuf]) -> String {
    if v.len() == 1 { tf("« %1 » sera effacé pour de bon.", &[&chemins::nom(&v[0])]) } else { tf("%1 éléments seront effacés pour de bon : %2.", &[&v.len(), &noms(v)]) }
}
fn jeter(v: &[PathBuf], sur: bool, garde: &Garde) -> Bilan {
    let p = peser(v, garde);
    if let Some(souci) = p.non {
        return Bilan { arrete: true, souci, ..Default::default() };
    }
    if !sur && !p.motifs.0.is_empty() {
        return Bilan { arrete: true, question: p.motifs.dire(), ..Default::default() };
    }
    // Ceux qui peuvent aller à la Corbeille y vont, comme demandé. Les autres attendent la réponse.
    let mut b = corbeille(&p.jetables);
    if b.arrete {
        b.definitifs.clear();
        if b.souci.is_empty() {
            // Arrêté par la personne : plus rien à lui demander.
            return b;
        }
    }
    let mut pourquoi = p.pourquoi.dire();
    if !b.definitifs.is_empty() {
        let s = tf("Windows ne peut pas mettre à la Corbeille : %1.", &[&noms(&b.definitifs)]);
        pourquoi = if pourquoi.is_empty() { s } else { format!("{pourquoi}\n{s}") };
    }
    b.definitifs.splice(0..0, p.definitifs);
    if !b.definitifs.is_empty() {
        b.question = format!("{}\n{pourquoi}", pour_de_bon(&b.definitifs));
    }
    b
}
fn effacer(v: &[PathBuf], sur: bool, garde: &Garde) -> Bilan {
    let mut motifs = Motifs::default();
    for p in v {
        let c = p.to_string_lossy();
        let r = garde.refuse(&c);
        let souci = defendu(p, r.as_ref()).or_else(|| match r {
            Some(Refus::Systeme | Refus::Protege) => Some(tf("« %1 » sert à Windows : il ne s'efface pas d'ici.", &[&chemins::nom(p)])),
            Some(Refus::Introuvable | Refus::Parti) => Some(tf("« %1 » n'est plus là, ou Windows ne laisse pas y toucher.", &[&chemins::nom(p)])),
            _ => None,
        });
        if let Some(souci) = souci {
            return Bilan { arrete: true, souci, ..Default::default() };
        }
        if r == Some(Refus::Programmes) {
            motifs.noter(Motif::Programmes, p);
        }
        if garde.partage(&c) || matches!(r, Some(Refus::EnLigne | Refus::ContientEnLigne | Refus::Synchronise)) {
            motifs.noter(Motif::EnLigne, p);
        }
    }
    if !sur {
        let question = format!("{}\n{}", pour_de_bon(v), motifs.dire()).trim_end().to_string();
        return Bilan { arrete: true, question, definitifs: v.to_vec(), ..Default::default() };
    }
    let mut b = passer(FOF_NOCONFIRMATION, false, |o, x| v.iter().try_for_each(|p| unsafe { o.DeleteItem(&x.de(p)?, None) }));
    // Rien à annuler : c'est parti pour de bon.
    b.traces.clear();
    b
}
/// Un nom libre dans ce dossier : « Nouveau dossier », « Nouveau dossier (2) »...
pub fn nom_libre(dans: &Path, nom: &str) -> String {
    (1..).map(|n| if n == 1 { nom.to_string() } else { format!("{nom} ({n})") }).find(|n| !existe(&dans.join(n))).unwrap_or_default()
}
/// Fait ce qui est demandé. À appeler depuis un fil à soi, où COM est ouvert en mode « appartement ».
pub fn faire(op: &Op, garde: &dyn Fn() -> Garde) -> Bilan {
    #[cfg(any(test, feature = "scenario"))]
    if hors_essai(op) {
        return Bilan { arrete: true, souci: "hors du dossier d'essai".into(), ..Default::default() };
    }
    if let Op::Deplacer { v, .. } | Op::Effacer { v, .. } | Op::Jeter { v, .. } = op {
        if v.is_empty() {
            return Bilan::default();
        }
    }
    // Ni Documents ni C:\\Users ne changent de place ou de nom d'un geste malheureux.
    let non = match op {
        Op::Deplacer { v, .. } => v.iter().map(|p| &**p).collect::<Vec<&Path>>(),
        Op::Renommer { chemin, .. } => vec![&**chemin],
        _ => vec![],
    };
    if !non.is_empty() {
        let g = garde();
        if let Some(souci) = non.iter().find_map(|p| defendu(p, g.refuse(&p.to_string_lossy()).as_ref())) {
            return Bilan { arrete: true, souci, ..Default::default() };
        }
    }
    match op {
        Op::Copier { v, vers } => {
            // Copié là où il est déjà : Windows ajoute « - Copie ».
            let ici = v.iter().any(|p| p.parent().is_some_and(|d| chemins::meme(d, vers)));
            passer(FOF_NOCONFIRMMKDIR | if ici { FOF_RENAMEONCOLLISION } else { FILEOPERATION_FLAGS(0) }, false, |o, x| {
                let d = objet(vers)?;
                v.iter().try_for_each(|p| unsafe { o.CopyItem(&x.de(p)?, &d, None, None) })
            })
        }
        Op::Deplacer { v, vers } => {
            let v: Vec<&PathBuf> = v.iter().filter(|p| !p.parent().is_some_and(|d| chemins::meme(d, vers))).collect();
            if v.is_empty() {
                return Bilan::default();
            }
            passer(FOF_NOCONFIRMMKDIR, false, |o, x| {
                let d = objet(vers)?;
                v.iter().try_for_each(|p| unsafe { o.MoveItem(&x.de(p)?, &d, None, None) })
            })
        }
        Op::Renommer { chemin, nom } => passer(FILEOPERATION_FLAGS(0), false, |o, _| unsafe { o.RenameItem(&objet(chemin)?, &HSTRING::from(nom), None) }),
        Op::NouveauDossier { dans, nom } => {
            let nom = nom_libre(dans, nom);
            passer(FILEOPERATION_FLAGS(0), false, |o, _| unsafe { o.NewItem(&objet(dans)?, FILE_ATTRIBUTE_DIRECTORY.0, &HSTRING::from(nom), None, None) })
        }
        Op::Jeter { v, sur } => jeter(v, *sur, &garde()),
        Op::Effacer { v, sur } => effacer(v, *sur, &garde()),
        Op::Restaurer { v, cote } => crate::corbeille::restaurer(v, *cote),
        Op::Vider { v } => crate::corbeille::effacer(v),
        Op::Annuler { v, quand, sur } => annuler(v, *quand, *sur),
    }
}
/// Quelque chose y a-t-il été écrit ou ajouté depuis ? Trop gros pour le dire : oui.
fn change_depuis(p: &Path, quand: i64) -> bool {
    use std::os::windows::fs::MetadataExt;
    let mut a_voir = vec![chemins::pour_ouvrir(p)];
    let mut vus = 0;
    while let Some(p) = a_voir.pop() {
        let Ok(m) = std::fs::symlink_metadata(&p) else { continue };
        vus += 1;
        // Un vieux fichier déplacé ici garde ses dates : c'est celle du dossier qui le dit.
        if m.creation_time() as i64 > quand || m.last_write_time() as i64 > quand || vus > 50_000 {
            return true;
        }
        if m.is_dir() && m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 == 0 {
            a_voir.extend(std::fs::read_dir(&p).into_iter().flatten().flatten().map(|e| e.path()));
        }
    }
    false
}
/// Où est maintenant ce qu'il faut défaire.
fn ou(t: &Trace) -> &Path {
    match t {
        Trace::Cree(p) | Trace::Bouge(_, p) | Trace::Jete(_, p) => p,
    }
}
/// Défait, en commençant par la fin. Ce qu'il rend permet de refaire, et `reste` de réessayer.
fn annuler(toutes: &[Trace], quand: i64, sur: bool) -> Bilan {
    let mut tout = Bilan::default();
    let changes: Vec<PathBuf> = if sur { vec![] } else { toutes.iter().filter_map(|t| if let Trace::Cree(p) = t { Some(p.clone()) } else { None }).filter(|p| change_depuis(p, quand)).collect() };
    if !changes.is_empty() {
        return Bilan { arrete: true, question: tf("Modifié depuis : %1. Ce qui a été ajouté ou changé ira aussi à la Corbeille.", &[&noms(&changes)]), reste: toutes.to_vec(), ..tout };
    }
    // Un élément parti ailleurs n'empêche pas de défaire les autres.
    let (la, partis): (Vec<&Trace>, Vec<&Trace>) = toutes.iter().rev().partition(|t| existe(ou(t)));
    // Son dossier d'avant n'existe plus : il reste où il est.
    let (la, sans_retour): (Vec<&Trace>, Vec<&Trace>) = la.into_iter().partition(|t| match t {
        Trace::Bouge(de, _) | Trace::Jete(de, _) => de.parent().is_none_or(existe),
        Trace::Cree(_) => true,
    });
    let sans_retour: Vec<PathBuf> = sans_retour.into_iter().map(|t| if let Trace::Bouge(a, _) | Trace::Jete(a, _) = t { a.clone() } else { ou(t).into() }).collect();
    let partis: Vec<PathBuf> = partis.into_iter().filter(|t| !matches!(t, Trace::Cree(_))).map(|t| match t {
        Trace::Jete(a, _) => a.clone(),
        t => ou(t).into(),
    }).collect();
    let mut v = la.clone();
    while let Some(premier) = v.first() {
        let genre = std::mem::discriminant(*premier);
        let n = v.iter().take_while(|t| std::mem::discriminant(**t) == genre).count();
        let groupe: Vec<&Trace> = v.drain(..n).collect();
        let b = if matches!(groupe[0], Trace::Cree(_)) {
            corbeille(&groupe.iter().map(|t| ou(t).to_path_buf()).filter(|p| existe(p)).collect::<Vec<_>>())
        } else {
            let ou = Voisins::default();
            let mut b = passer(FILEOPERATION_FLAGS(0), false, |o, x| groupe.iter().try_for_each(|t| match t {
                Trace::Bouge(de, vers) | Trace::Jete(de, vers) => deplacer_un(o, x, &ou, vers, de),
                Trace::Cree(_) => Ok(()),
            }));
            if matches!(groupe[0], Trace::Jete(..)) {
                // Repris dans la Corbeille : refaire l'y remettra, à une autre place.
                b.traces = b.traces.into_iter().map(|t| if let Trace::Bouge(_, p) = t { Trace::Cree(p) } else { t }).collect();
                groupe.iter().for_each(|t| if let Trace::Jete(_, p) = t { crate::corbeille::oublier(p) });
            }
            b
        };
        tout.traces.extend(b.traces);
        tout.neufs.extend(b.neufs);
        tout.definitifs.extend(b.definitifs);
        if b.arrete || !b.souci.is_empty() {
            (tout.arrete, tout.souci) = (true, b.souci);
            break;
        }
    }
    if tout.arrete {
        tout.reste = toutes.iter().filter(|t| existe(ou(t)) && !tout.definitifs.iter().any(|p| p == ou(t))).cloned().collect();
    } else {
        let mut v = vec![];
        if !partis.is_empty() {
            v.push(tf("N'est plus à sa place, et n'a pas été repris : %1.", &[&noms(&partis)]));
        }
        if !sans_retour.is_empty() {
            v.push(tf("Son dossier d'avant n'existe plus, il reste où il est : %1.", &[&noms(&sans_retour)]));
        }
        tout.souci = v.join(" ");
    }
    if !tout.definitifs.is_empty() {
        // Une copie faite sur un disque sans Corbeille : la défaire, c'est l'effacer. Dire non la laisse.
        tout.question = format!("{}\n{}", pour_de_bon(&tout.definitifs), tf("Windows ne peut pas mettre à la Corbeille : %1.", &[&noms(&tout.definitifs)]));
    }
    tout
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::liste::essais::Bac;
    pub fn bac(nom: &str) -> Bac {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        // Un seul pour tout le programme d'essai : ces essais se partagent le même dossier parent.
        ESSAI.get_or_init(std::env::temp_dir);
        Bac::new(nom)
    }
    pub fn rien() -> Garde {
        Garde::default()
    }
    fn faire(op: Op) -> Bilan {
        super::faire(&op, &rien)
    }
    fn noms(d: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(d).map(|r| r.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        v.sort();
        v
    }
    #[test]
    fn copier_annuler_refaire() {
        let b = bac("copier");
        let (a, c) = (b.fichier("de/a.txt", b"un"), b.fichier("de/sous/c.txt", b"trois"));
        let vers = b.0.join("vers");
        std::fs::create_dir_all(vers.join("sous")).unwrap();
        std::fs::write(vers.join("sous/deja.txt"), b"avant").unwrap();
        let r = faire(Op::Copier { v: vec![a.clone(), b.0.join("de\\sous")], vers: vers.clone() });
        assert!(!r.arrete && r.souci.is_empty(), "{r:?}");
        assert_eq!((noms(&vers), noms(&vers.join("sous"))), (vec!["a.txt".to_string(), "sous".into()], vec!["c.txt".to_string(), "deja.txt".into()]));
        assert!(!r.traces.contains(&Trace::Cree(vers.join("sous"))), "le dossier qui était déjà là n'est pas à nous : {:?}", r.traces);
        let r = faire(Op::Annuler { v: r.traces, quand: i64::MAX, sur: false });
        assert!(!r.arrete, "{r:?}");
        assert_eq!(noms(&vers), ["sous"]);
        assert!(vers.join("sous/deja.txt").is_file() && a.is_file() && c.is_file(), "ce qui était là reste");
        let r = faire(Op::Annuler { v: r.traces, quand: i64::MAX, sur: false });
        assert!(vers.join("a.txt").is_file(), "refait : {r:?}");
        // Copié sur place : un deuxième, sans question.
        let r = faire(Op::Copier { v: vec![a.clone()], vers: a.parent().unwrap().into() });
        assert_eq!((noms(a.parent().unwrap()).len(), r.neufs.len()), (3, 1), "{r:?}");
    }
    #[test]
    fn deplacer_renommer_creer() {
        let b = bac("deplacer");
        let a = b.fichier("de/a.txt", b"un");
        b.fichier("de/gros/x/y.txt", b"y");
        let vers = b.0.join("vers");
        std::fs::create_dir_all(&vers).unwrap();
        let r = faire(Op::Deplacer { v: vec![a.clone(), b.0.join("de\\gros")], vers: vers.clone() });
        assert_eq!((noms(&vers), noms(&b.0.join("de")).len(), r.traces.len()), (vec!["a.txt".to_string(), "gros".into()], 0, 2), "{r:?}");
        let r = faire(Op::Annuler { v: r.traces, quand: i64::MAX, sur: false });
        assert_eq!((noms(&vers).len(), noms(&b.0.join("de"))), (0, vec!["a.txt".to_string(), "gros".into()]), "{r:?}");
        assert_eq!(faire(Op::Deplacer { v: vec![a.clone()], vers: a.parent().unwrap().into() }), Bilan::default(), "déjà là : rien");
        let r = faire(Op::Renommer { chemin: a.clone(), nom: "É 2.txt".into() });
        assert_eq!((r.traces.clone(), r.neufs.clone()), (vec![Trace::Bouge(a.clone(), b.0.join("de").join("É 2.txt"))], vec![b.0.join("de").join("É 2.txt")]));
        faire(Op::Annuler { v: r.traces, quand: i64::MAX, sur: false });
        assert!(a.is_file());
        for n in ["Nouveau dossier", "Nouveau dossier (2)"] {
            let r = faire(Op::NouveauDossier { dans: vers.clone(), nom: "Nouveau dossier".into() });
            assert_eq!(r.neufs, [vers.join(n)], "{r:?}");
        }
    }
    #[test]
    fn fausse_corbeille() {
        let b = bac("jeter");
        let (a, c) = (b.fichier("a.txt", b"un"), b.fichier("d/c.txt", b"trois"));
        let r = jeter(&[a.clone(), c.parent().unwrap().into()], true, &rien());
        // Sur un disque sans Corbeille (la machine de GitHub), la question du « pour de bon » vient : rien n'est alors touché.
        if !r.definitifs.is_empty() {
            assert!(a.is_file() && c.is_file() && !r.question.is_empty());
            return;
        }
        assert!(!a.exists() && !c.exists() && r.traces.len() == 2 && r.traces.iter().all(|t| matches!(t, Trace::Jete(..))), "{r:?}");
        let r = faire(Op::Annuler { v: r.traces, quand: i64::MAX, sur: false });
        assert!(a.is_file() && c.is_file() && !r.arrete, "{r:?}");
        assert!(r.traces.iter().all(|t| matches!(t, Trace::Cree(_))));
        let r = faire(Op::Effacer { v: vec![a.clone()], sur: false });
        assert!(a.is_file() && r.definitifs == [a.clone()] && r.question.contains("a.txt"), "sans oui, rien : {r:?}");
        let r = faire(Op::Effacer { v: vec![a.clone()], sur: true });
        assert!(!a.exists() && r.traces.is_empty(), "{r:?}");
    }
    #[test]
    fn un_refus_n_emporte_pas_les_autres() {
        let b = bac("refus");
        let v: Vec<PathBuf> = ["a", "gros", "c", "aussi"].iter().map(|n| b.fichier(n, b"x")).collect();
        let fois = std::cell::Cell::new(0);
        // Windows s'arrête au premier qu'il ne peut pas mettre à la Corbeille.
        let r = corbeille_avec(&v, &|l| {
            fois.set(fois.get() + 1);
            match l.iter().position(|p| *p == v[1] || *p == v[3]) {
                Some(0) => Bilan { arrete: true, definitifs: vec![l[0].clone()], souci: "arrêté".into(), ..Default::default() },
                Some(n) => Bilan { definitifs: vec![l[n].clone()], arrete: true, ..une_fois(&l[..n]) },
                None => une_fois(l),
            }
        });
        assert_eq!((r.definitifs.clone(), r.traces.len(), r.arrete, fois.get()), (vec![v[1].clone(), v[3].clone()], 2, false, 2), "{r:?}");
        assert!(!v[0].exists() && v[1].exists() && !v[2].exists() && v[3].exists());
        // Un refus qu'on ne reconnaît pas : tout s'arrête, sans tourner sans fin.
        let r = corbeille_avec(&v[1..2], &|_| Bilan { definitifs: vec!["C:\\autre".into()], ..Default::default() });
        assert!(r.arrete && r.definitifs.is_empty() && v[1].exists());
    }
    #[test]
    fn annuler_sans_rien_perdre() {
        let b = bac("annuler");
        let maintenant = || crate::appli::maintenant();
        // Un dossier créé, puis rempli : la question d'abord.
        let r = faire(Op::NouveauDossier { dans: b.0.clone(), nom: "neuf".into() });
        let q = maintenant();
        std::thread::sleep(std::time::Duration::from_millis(30));
        let dedans = b.fichier("neuf/lettre.txt", b"important");
        let u = faire(Op::Annuler { v: r.traces.clone(), quand: q, sur: false });
        assert!(dedans.is_file() && u.question.contains("neuf") && u.reste == r.traces && u.definitifs.is_empty(), "{u:?}");
        let u = faire(Op::Annuler { v: r.traces, quand: q, sur: true });
        assert!(!dedans.exists() && !u.arrete, "{u:?}");
        let a = b.fichier("vieux.txt", b"x");
        // Un vieux fichier rangé dedans depuis : la question aussi.
        let r = faire(Op::NouveauDossier { dans: b.0.clone(), nom: "neuf".into() });
        let q = maintenant();
        std::thread::sleep(std::time::Duration::from_millis(30));
        std::fs::rename(&a, b.0.join("neuf\\vieux.txt")).unwrap();
        assert!(!faire(Op::Annuler { v: r.traces, quand: q, sur: false }).question.is_empty());
        std::fs::rename(b.0.join("neuf\\vieux.txt"), &a).unwrap();
        // Une copie d'un vieux fichier, intacte : pas de question.
        std::fs::create_dir_all(b.0.join("la")).unwrap();
        let r = faire(Op::Copier { v: vec![a.clone()], vers: b.0.join("la") });
        let u = faire(Op::Annuler { v: r.traces, quand: maintenant(), sur: false });
        assert!(!u.arrete && noms(&b.0.join("la")).is_empty(), "{u:?}");
        // Un des deux est parti ailleurs : l'autre revient quand même, et c'est dit.
        let c = b.fichier("deux.txt", b"x");
        let r = faire(Op::Deplacer { v: vec![a.clone(), c.clone()], vers: b.0.join("la") });
        std::fs::remove_file(b.0.join("la\\deux.txt")).unwrap();
        let u = faire(Op::Annuler { v: r.traces, quand: 0, sur: false });
        assert!(a.is_file() && !u.arrete && u.souci.contains("deux.txt"), "{u:?}");
        // Son dossier d'avant n'existe plus : dit, et l'étape ne barre pas les autres.
        let c = b.fichier("parti/c.txt", b"x");
        let r = faire(Op::Deplacer { v: vec![c.clone()], vers: b.0.join("la") });
        std::fs::remove_dir(b.0.join("parti")).unwrap();
        let u = faire(Op::Annuler { v: r.traces, quand: 0, sur: false });
        assert!(!u.arrete && u.reste.is_empty() && u.souci.contains("c.txt") && b.0.join("la\\c.txt").is_file(), "{u:?}");
        // Tenu par un programme : rien n'est perdu, on peut réessayer.
        let r = faire(Op::Deplacer { v: vec![a.clone()], vers: b.0.join("la") });
        use std::os::windows::fs::OpenOptionsExt;
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(1).open(b.0.join("la\\vieux.txt")).unwrap();
        let u = faire(Op::Annuler { v: r.traces.clone(), quand: 0, sur: false });
        assert!(u.arrete && u.reste == r.traces, "{u:?}");
        drop(tenu);
        let u = faire(Op::Annuler { v: u.reste, quand: 0, sur: false });
        assert!(a.is_file() && !u.arrete, "{u:?}");
    }
    #[test]
    fn noms_trompeurs() {
        let b = bac("trompeurs");
        let voisin = b.fichier("a", b"le bon");
        for n in ["a.", "a ", "a. ."] {
            for op in [Op::Effacer { v: vec![b.0.join(n)], sur: true }, Op::Jeter { v: vec![b.0.join(n)], sur: true }, Op::Deplacer { v: vec![b.0.join(n)], vers: b.0.join("x") }, Op::Renommer { chemin: b.0.join(n), nom: "b".into() }] {
                let r = faire(op);
                assert!(voisin.is_file() && r.arrete && !r.souci.is_empty(), "{n} {r:?}");
            }
        }
    }
    #[test]
    fn dossiers_du_compte() {
        bac("compte");
        let g = Garde::new();
        for id in [FOLDERID_Documents, FOLDERID_Desktop, FOLDERID_Profile] {
            let p = unsafe {
                let s = SHGetKnownFolderPath(&id, KF_FLAG_DONT_VERIFY, None).unwrap();
                let p = PathBuf::from(s.to_string().unwrap());
                CoTaskMemFree(Some(s.0.cast()));
                p
            };
            // Seule la règle est regardée : rien n'est lancé.
            assert!(defendu(&p, g.refuse(&p.to_string_lossy()).as_ref()).is_some(), "{}", p.display());
        }
        let c = std::time::Instant::now();
        let _ = Garde::new();
        println!("garde : {:?}", c.elapsed());
    }
    #[test]
    fn les_gardes() {
        let g = Garde::new();
        for (p, dur) in [("C:\\", true), ("C:\\Users", true), ("C:\\Windows", true), ("C:\\Windows\\System32", false)] {
            let r = jeter(&[p.into()], false, &g);
            assert!(r.arrete && r.traces.is_empty() && (r.souci.is_empty() != dur) && (r.question.is_empty() == dur), "{p} {r:?}");
        }
        bac("gardes");
        let r = super::faire(&Op::Effacer { v: vec!["C:\\Windows\\notepad.exe".into()], sur: true }, &Garde::new);
        assert_eq!(r.souci, "hors du dossier d'essai");
        for op in [Op::Jeter { v: vec!["C:\\x".into()], sur: true }, Op::Annuler { v: vec![Trace::Bouge("C:\\x".into(), "D:\\y".into())], quand: 0, sur: true }, Op::Renommer { chemin: "C:\\x".into(), nom: "y".into() }] {
            assert!(hors_essai(&op));
        }
    }
    #[test]
    fn chemins_longs() {
        let b = bac("operations-longues");
        let mut p = b.0.clone();
        while p.as_os_str().len() < 330 {
            p = p.join("un nom de dossier assez long pour dépasser la limite");
        }
        let l = |p: &Path| PathBuf::from(format!("\\\\?\\{}", p.display()));
        std::fs::create_dir_all(l(&p)).unwrap();
        std::fs::write(l(&p.join("a.txt")), b"x").unwrap();
        let r = faire(Op::Renommer { chemin: p.join("a.txt"), nom: "b.txt".into() });
        assert!(existe(&p.join("b.txt")), "{r:?}");
        std::fs::remove_dir_all(l(&b.0)).unwrap();
        std::fs::create_dir_all(&b.0).unwrap();
    }
    /// À la main, en lecture seule : un chemin de la vraie Corbeille se laisse-t-il prendre ? Seul son `desktop.ini`, qui y est toujours, est regardé.
    #[test]
    #[ignore]
    fn chemin_de_la_corbeille() {
        bac("chemin-corbeille");
        for d in std::fs::read_dir("C:\\$Recycle.Bin").unwrap().flatten() {
            let p = d.path().join("desktop.ini");
            if existe(&p) {
                let dossier = Voisins::default().dossier(&d.path()).is_ok();
                println!("ouvert {dossier}, pris {}", Voisins::default().de(&p).ok().and_then(|i| chemin_de(&i)).is_some_and(|x| chemins::meme(&x, &p)));
            }
        }
    }
    /// À la main : combien de temps pour beaucoup d'éléments.
    #[test]
    #[ignore]
    fn mille() {
        let b = bac("mille");
        let v: Vec<PathBuf> = (0..1000).map(|i| b.fichier(&format!("f{i}.txt"), b"x")).collect();
        let dire = |quoi: &str, c: std::time::Instant| println!("{quoi} : {:?}", c.elapsed());
        let c = std::time::Instant::now();
        let p = peser(&v, &Garde::new());
        dire("peser", c);
        assert_eq!(p.jetables.len() + p.definitifs.len(), 1000);
        let c = std::time::Instant::now();
        let r = une_fois(&v);
        dire("jeter", c);
        let c = std::time::Instant::now();
        let r = faire(Op::Annuler { v: r.traces, quand: i64::MAX, sur: false });
        dire("annuler", c);
        let c = std::time::Instant::now();
        let vers = b.0.join("copie");
        std::fs::create_dir_all(&vers).unwrap();
        faire(Op::Copier { v: v.clone(), vers });
        dire("copier", c);
        let c = std::time::Instant::now();
        assert_eq!(r.traces.len(), 1000);
        faire(Op::Effacer { v, sur: true });
        dire("effacer", c);
    }
    #[test]
    fn elagage() {
        let c = |s: &str| Trace::Cree(s.into());
        assert_eq!(elaguer(vec![c("C:\\a\\b\\c"), c("C:\\a\\b"), c("C:\\ab")]), [c("C:\\a\\b"), c("C:\\ab")]);
    }
}
