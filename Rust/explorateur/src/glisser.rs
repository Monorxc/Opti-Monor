//! Le glisser-déposer avec les autres programmes, et le presse-papiers. Les fichiers eux-mêmes sont copiés par l'aide.
use crate::appli::*;
use crate::chemins;
use crate::fenetre::avec;
use crate::langue::t;
use crate::operations::Op;
use std::cell::{Cell, OnceCell, RefCell};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::ScreenToClient;
use windows::Win32::System::Com::*;
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const FICHIERS: u16 = CF_HDROP.0;
fn format(n: PCWSTR) -> u16 {
    unsafe { RegisterClipboardFormatW(n) as u16 }
}
/// Des chemins, comme Windows les range dans le presse-papiers : un en-tête de 20 octets, puis les noms séparés par des zéros.
fn paquet(v: &[PathBuf]) -> Vec<u8> {
    let mut o: Vec<u8> = [20u32, 0, 0, 0, 1].iter().flat_map(|n| n.to_le_bytes()).collect();
    for p in v {
        o.extend(chemins::large(p).iter().flat_map(|c| c.to_le_bytes()));
    }
    o.extend([0, 0]);
    o
}
fn deballer(o: &[u8]) -> Vec<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    let n = |i: usize| o.get(i..i + 4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
    let Some(noms) = o.get(n(0) as usize..).filter(|_| n(0) >= 20) else { return vec![] };
    let u: Vec<u16> = if n(16) != 0 { noms.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect() } else { noms.iter().map(|c| *c as u16).collect() };
    u.split(|c| *c == 0).take_while(|s| !s.is_empty()).filter_map(|s| {
        let p = PathBuf::from(std::ffi::OsString::from_wide(s));
        // « a. » nettoyé deviendrait « a », le voisin : gardé tel quel, l'aide le refusera.
        if crate::operations::trompeur(&p) { Some(p) } else { chemins::net(&p) }
    }).collect()
}
unsafe fn octets(g: HGLOBAL) -> Vec<u8> {
    let p = GlobalLock(g) as *const u8;
    if p.is_null() {
        return vec![];
    }
    let v = std::slice::from_raw_parts(p, GlobalSize(g)).to_vec();
    let _ = GlobalUnlock(g);
    v
}
/// Un effet rangé dans un presse-papiers ou un glissement : 2 veut dire « couper ».
fn effet(o: &[u8]) -> u32 {
    o.get(..4).map_or(0, |c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
}

// --------------------------------------------------------------- Presse-papiers ------
struct Ouvert;
impl Ouvert {
    /// Un autre programme peut le tenir un instant.
    fn ouvrir(f: HWND) -> Option<Ouvert> {
        (0..10).find_map(|n| {
            if n > 0 {
                std::thread::sleep(std::time::Duration::from_millis(15));
            }
            unsafe { OpenClipboard(Some(f)) }.is_ok().then_some(Ouvert)
        })
    }
}
impl Drop for Ouvert {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}
unsafe fn poser(format: u16, o: &[u8]) -> Result<()> {
    let g = GlobalAlloc(GMEM_MOVEABLE, o.len())?;
    let p = GlobalLock(g) as *mut u8;
    if p.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    std::ptr::copy_nonoverlapping(o.as_ptr(), p, o.len());
    let _ = GlobalUnlock(g);
    // Windows devient le propriétaire de cette mémoire.
    SetClipboardData(format as u32, Some(HANDLE(g.0))).map(|_| ())
}
thread_local! {
    /// Dans les essais, le presse-papiers est celui-ci : celui de Windows est à la personne, même depuis un bureau invisible.
    static FAUX: RefCell<(Vec<PathBuf>, bool)> = const { RefCell::new((vec![], false)) };
    static FAUX_NUMERO: Cell<u32> = const { Cell::new(1) };
}
const ESSAI: bool = cfg!(any(test, feature = "scenario"));
/// Change à chaque fois que quelqu'un copie quelque chose, ici ou ailleurs.
pub fn numero() -> u32 {
    if ESSAI { FAUX_NUMERO.get() } else { unsafe { GetClipboardSequenceNumber() } }
}
pub fn copier(f: HWND, v: &[PathBuf], couper: bool) -> Result<u32> {
    if ESSAI {
        FAUX.with(|x| *x.borrow_mut() = (deballer(&paquet(v)), couper));
        FAUX_NUMERO.set(FAUX_NUMERO.get() + 1);
        return Ok(numero());
    }
    let Some(ouvert) = Ouvert::ouvrir(f) else { return Err(E_FAIL.into()) };
    unsafe {
        EmptyClipboard()?;
        poser(FICHIERS, &paquet(v))?;
        poser(format(CFSTR_PREFERREDDROPEFFECT), &if couper { DROPEFFECT_MOVE.0 } else { DROPEFFECT_COPY.0 | DROPEFFECT_LINK.0 }.to_le_bytes())?;
        drop(ouvert);
        Ok(numero())
    }
}
/// Les fichiers copiés, et s'ils ont été coupés.
pub fn copies(f: HWND) -> (Vec<PathBuf>, bool) {
    if ESSAI {
        return FAUX.with(|x| x.borrow().clone());
    }
    let Some(_ouvert) = Ouvert::ouvrir(f) else { return (vec![], false) };
    let lire = |n: u16| unsafe { GetClipboardData(n as u32) }.map(|h| unsafe { octets(HGLOBAL(h.0)) }).unwrap_or_default();
    (deballer(&lire(FICHIERS)), effet(&lire(format(CFSTR_PREFERREDDROPEFFECT))) & DROPEFFECT_MOVE.0 != 0)
}
pub fn vider(f: HWND) {
    if ESSAI {
        return FAUX.with(|x| *x.borrow_mut() = Default::default());
    }
    if let Some(_ouvert) = Ouvert::ouvrir(f) {
        let _ = unsafe { EmptyClipboard() };
    }
}
/// Des fichiers attendent-ils d'être collés ? Le presse-papiers n'est pas ouvert pour le savoir.
pub fn a_coller() -> bool {
    if ESSAI { FAUX.with(|x| !x.borrow().0.is_empty()) } else { unsafe { IsClipboardFormatAvailable(FICHIERS as u32) }.is_ok() }
}
/// Ce qui est copié ou coupé, dans ce dossier.
pub fn coller(f: HWND, vers: PathBuf) {
    if avec(|a| a.colle.is_some()) == Some(true) {
        avec(|a| a.dire(t("Une opération est encore en cours.").into(), false));
        return;
    }
    let presse = numero();
    let (v, coupes) = copies(f);
    if v.is_empty() {
        avec(|a| a.dire(t("Aucun fichier n'est copié.").into(), false));
        return;
    }
    // Coupé : le presse-papiers n'est vidé qu'une fois le déplacement réussi.
    avec(|a| a.colle = poser_dans(a, v, vers, coupes).filter(|id| coupes && a.attendue(*id)).map(|id| (id, presse)));
}
/// Copie ou déplace, si cela a un sens.
pub fn poser_dans(a: &mut Appli, v: Vec<PathBuf>, vers: PathBuf, deplacer: bool) -> Option<u32> {
    if v.iter().any(|p| chemins::dedans(&vers, p)) {
        a.dire(t("Un dossier ne peut pas aller dans lui-même.").into(), false);
        return None;
    }
    if deplacer && v.iter().all(|p| p.parent().is_some_and(|d| chemins::meme(d, &vers))) {
        return None;
    }
    Some(a.operer(if deplacer { Op::Deplacer { v, vers } } else { Op::Copier { v, vers } }))
}

// --------------------------------------------------------------------- Recevoir ------
/// Copier ou déplacer, selon les touches et les disques, comme l'Explorateur : le même disque déplace, un autre copie.
pub fn que_faire(touches: MODIFIERKEYS_FLAGS, permis: DROPEFFECT, v: &[PathBuf], vers: &Path) -> DROPEFFECT {
    let a = |m: MODIFIERKEYS_FLAGS| touches.0 & m.0 != 0;
    let veut = match (a(MK_CONTROL), a(MK_SHIFT)) {
        (true, false) => DROPEFFECT_COPY,
        (false, true) => DROPEFFECT_MOVE,
        _ if !v.is_empty() && v.iter().all(|p| chemins::meme(&chemins::racine(p), &chemins::racine(vers))) => DROPEFFECT_MOVE,
        _ => DROPEFFECT_COPY,
    };
    [veut, DROPEFFECT_COPY, DROPEFFECT_MOVE].into_iter().find(|e| permis.0 & e.0 != 0).unwrap_or(DROPEFFECT_NONE)
}
fn prendre(d: &IDataObject, format: u16) -> Vec<u8> {
    let f = FORMATETC { cfFormat: format, dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
    unsafe {
        let Ok(mut m) = d.GetData(&f) else { return vec![] };
        let o = octets(m.u.hGlobal);
        ReleaseStgMedium(&mut m);
        o
    }
}
thread_local! {
    /// Ce glissement vient d'ici : nos fichiers ne risquent pas de disparaître dès qu'il est lâché.
    static DE_NOUS: Cell<bool> = const { Cell::new(false) };
}
#[implement(IDropTarget)]
pub struct Receveur {
    f: HWND,
    porte: RefCell<(Vec<PathBuf>, bool)>,
    /// L'image qui suit la souris. Demandée au premier glissement : elle charge la moitié du dessin de Windows.
    image: OnceCell<Option<IDropTargetHelper>>,
    droite: Cell<bool>,
}
impl Receveur {
    pub fn nouveau(f: HWND) -> IDropTarget {
        Receveur { f, porte: Default::default(), image: OnceCell::new(), droite: Cell::new(false) }.into()
    }
    /// Où cela tomberait, et ce qui serait fait.
    fn regarder(&self, touches: MODIFIERKEYS_FLAGS, p: POINTL, permis: DROPEFFECT) -> (Option<PathBuf>, DROPEFFECT) {
        let mut c = POINT { x: p.x, y: p.y };
        let _ = unsafe { ScreenToClient(self.f, &mut c) };
        let (v, virtuels) = &*self.porte.borrow();
        let vers = avec(|a| a.viser(c.x as f32 / a.k, c.y as f32 / a.k)).flatten();
        let Some(vers) = vers.filter(|_| !v.is_empty() || *virtuels) else { return (None, DROPEFFECT_NONE) };
        let e = que_faire(touches, permis, v, &vers);
        let inutile = v.iter().any(|p| chemins::dedans(&vers, p)) || e == DROPEFFECT_MOVE && !v.is_empty() && v.iter().all(|p| p.parent().is_some_and(|d| chemins::meme(d, &vers)));
        if inutile { (None, DROPEFFECT_NONE) } else { (Some(vers), e) }
    }
    fn image(&self) -> Option<&IDropTargetHelper> {
        self.image.get_or_init(|| unsafe { CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER) }.ok()).as_ref()
    }
    fn oublier(&self) {
        *self.porte.borrow_mut() = Default::default();
        avec(|a| a.ne_plus_viser());
    }
}
impl IDropTarget_Impl for Receveur_Impl {
    fn DragEnter(&self, d: Ref<IDataObject>, touches: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        if let Some(d) = d.as_ref() {
            let f = FORMATETC { cfFormat: format(CFSTR_FILEDESCRIPTORW), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
            *self.porte.borrow_mut() = (deballer(&prendre(d, FICHIERS)), unsafe { d.QueryGetData(&f) } == S_OK);
        }
        self.droite.set(touches.0 & MK_RBUTTON.0 != 0);
        unsafe {
            let r = self.regarder(touches, *p, *e);
            *e = r.1;
            if let (Some(i), Some(d)) = (self.image(), d.as_ref()) {
                let _ = i.DragEnter(self.f, d, &POINT { x: p.x, y: p.y }, *e);
            }
        }
        Ok(())
    }
    fn DragOver(&self, touches: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            *e = self.regarder(touches, *p, *e).1;
            if let Some(i) = self.image() {
                let _ = i.DragOver(&POINT { x: p.x, y: p.y }, *e);
            }
        }
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        if let Some(i) = self.image() {
            let _ = unsafe { i.DragLeave() };
        }
        self.oublier();
        Ok(())
    }
    fn Drop(&self, d: Ref<IDataObject>, touches: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            let permis = *e;
            let (vers, mut quoi) = self.regarder(touches, *p, permis);
            // Jamais « déplacé » : celui qui donne effacerait lui-même ses fichiers. C'est Windows qui les déplace, ici.
            *e = DROPEFFECT_NONE;
            if let (Some(i), Some(d)) = (self.image(), d.as_ref()) {
                let _ = i.Drop(d, &POINT { x: p.x, y: p.y }, quoi);
            }
            let (v, _) = std::mem::take(&mut *self.porte.borrow_mut());
            avec(|a| a.ne_plus_viser());
            let (Some(vers), Some(d)) = (vers, d.as_ref()) else { return Ok(()) };
            let _ = SetForegroundWindow(self.f);
            if v.is_empty() {
                // Des fichiers qui n'existent pas encore sur ce PC (pièce jointe, image d'un site) : Windows les écrit lui-même.
                return deposer_virtuels(self.f, d, &vers, touches, p, e);
            }
            if self.droite.get() {
                match demander(self.f, p) {
                    Some(q) => quoi = q,
                    None => return Ok(()),
                }
            }
            let id = avec(|a| poser_dans(a, v, vers, quoi == DROPEFFECT_MOVE)).flatten();
            if let Some(id) = id {
                if quoi == DROPEFFECT_COPY {
                    *e = DROPEFFECT_COPY;
                }
                if !DE_NOUS.get() {
                    attendre(id, d);
                }
            }
        }
        Ok(())
    }
}
/// Un programme peut effacer ses fichiers provisoires dès qu'il a repris la main : on ne la lui rend qu'à la fin. La fenêtre, elle, continue de répondre.
unsafe fn attendre(id: u32, _d: &IDataObject) {
    let mut m = MSG::default();
    while avec(|a| a.attendue(id)) == Some(true) && GetMessageW(&mut m, None, 0, 0).as_bool() {
        let _ = TranslateMessage(&m);
        DispatchMessageW(&m);
    }
    if m.message == WM_QUIT {
        PostQuitMessage(0);
    }
}
/// Fait dans un fil à part : écrire sur un disque lent ne fige pas la fenêtre, qui répond pendant ce temps à celui qui donne.
unsafe fn deposer_virtuels(f: HWND, d: &IDataObject, vers: &Path, touches: MODIFIERKEYS_FLAGS, p: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
    use std::sync::mpsc::{channel, TryRecvError};
    let paquet = AgileReference::new(d)?;
    let (vers, p, fenetre, ici) = (vers.to_path_buf(), *p, f.0 as isize, windows::Win32::System::Threading::GetCurrentThreadId());
    // Toujours une copie simple : le menu du bouton droit s'ouvrirait depuis un autre fil que celui de la fenêtre.
    let t = MODIFIERKEYS_FLAGS(touches.0 & !(MK_CONTROL.0 | MK_SHIFT.0 | MK_RBUTTON.0) | MK_LBUTTON.0);
    let (dire, savoir) = channel();
    let parti = std::thread::Builder::new().stack_size(1 << 20).spawn(move || {
        let _ = OleInitialize(None);
        let r = (|| -> Result<DROPEFFECT> {
            let d: IDataObject = paquet.resolve()?;
            let c: IDropTarget = crate::operations::objet(&vers)?.BindToHandler::<_, IShellFolder>(None, &BHID_SFObject)?.CreateViewObject(HWND(fenetre as _))?;
            let mut x = DROPEFFECT_COPY;
            c.DragEnter(&d, t, p, &mut x)?;
            x = DROPEFFECT_COPY;
            c.DragOver(t, p, &mut x)?;
            x = DROPEFFECT_COPY;
            c.Drop(&d, t, p, &mut x)?;
            Ok(x)
        })();
        drop(paquet);
        let _ = dire.send(r);
        let _ = PostThreadMessageW(ici, WM_NULL, WPARAM(0), LPARAM(0));
        OleUninitialize();
    });
    if parti.is_err() {
        return Err(E_OUTOFMEMORY.into());
    }
    let mut m = MSG::default();
    let r = loop {
        match savoir.try_recv() {
            Ok(r) => break r,
            Err(TryRecvError::Disconnected) => break Err(E_FAIL.into()),
            Err(TryRecvError::Empty) => {}
        }
        // Fini ou pas, un regard toutes les demi-secondes : aucun message perdu ne bloque.
        MsgWaitForMultipleObjects(None, false, 500, QS_ALLINPUT);
        while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
            if m.message == WM_QUIT {
                PostQuitMessage(m.wParam.0 as i32);
                return Err(E_ABORT.into());
            }
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    };
    match r {
        Ok(x) => *e = x,
        Err(_) => drop(avec(|a| a.dire(crate::langue::t("Windows n'a pas pu écrire ce qui a été déposé.").into(), false))),
    }
    avec(|a| a.relire());
    Ok(())
}
/// Lâché avec le bouton droit : la question de l'Explorateur.
unsafe fn demander(f: HWND, p: &POINTL) -> Option<DROPEFFECT> {
    let m = CreatePopupMenu().ok()?;
    for (n, s) in [(1, t("Copier ici")), (2, t("Déplacer ici"))] {
        let _ = AppendMenuW(m, MF_STRING, n, &HSTRING::from(s));
    }
    let _ = AppendMenuW(m, MF_SEPARATOR, 0, None);
    let _ = AppendMenuW(m, MF_STRING, 3, &HSTRING::from(t("Annuler")));
    let r = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, None, f, None).0;
    let _ = DestroyMenu(m);
    match r {
        1 => Some(DROPEFFECT_COPY),
        2 => Some(DROPEFFECT_MOVE),
        _ => None,
    }
}

// ----------------------------------------------------------------------- Donner ------
/// Les éléments choisis, tels que les autres programmes les prennent.
pub fn donnees(v: &[(PathBuf, u32)]) -> Result<IDataObject> {
    let mut l: Vec<*mut ITEMIDLIST> = vec![];
    unsafe {
        let r = (|| {
            for (p, attributs) in v {
                let mut x = std::ptr::null_mut();
                // Windows croit ce qu'on lui dit de chaque fichier au lieu d'aller voir : un disque lent ne retient pas la main.
                SHParseDisplayName(PCWSTR(chemins::large(p).as_ptr()), &crate::aide::sans_regarder(*attributs)?, &mut x, 0, None)?;
                l.push(x);
            }
            let r: Vec<*const ITEMIDLIST> = l.iter().map(|x| *x as *const _).collect();
            SHCreateShellItemArrayFromIDLists(&r)?.BindToHandler(None, &BHID_DataObject)
        })();
        l.iter().for_each(|x| CoTaskMemFree(Some(x.cast())));
        r
    }
}
/// Tient jusqu'au relâcher. Rien n'est jamais effacé ici, quoi que dise celui qui reçoit.
pub fn glisser(f: HWND) {
    let v = avec(|a| {
        let o = a.onglet();
        o.choisis().iter().map(|i| (o.liste.chemin(*i), o.liste.v[*i as usize].attributs & 0xffff)).collect::<Vec<_>>()
    }).unwrap_or_default();
    if v.is_empty() {
        return;
    }
    if let Ok(d) = donnees(&v) {
        DE_NOUS.set(true);
        let _ = unsafe { SHDoDragDrop(Some(f), &d, None, DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK) };
        DE_NOUS.set(false);
    }
    avec(|a| {
        a.ne_plus_viser();
        a.tout();
    });
}
impl Appli {
    /// Le dossier où tomberait ce qui est lâché ici.
    fn viser(&mut self, x: f32, y: f32) -> Option<PathBuf> {
        if self.question.is_some() {
            return None;
        }
        let (cible, vers) = match self.trouver(x, y).map(|z| z.geste.clone()) {
            Some(Geste::Aller(Lieu::Dossier(p))) => (Some(Cible::Lieu(p.clone())), Some(p)),
            Some(Geste::Onglet(n)) if n != self.ici => {
                // Tenu un instant sur un onglet, il s'ouvre.
                if self.survol != Some(Geste::Onglet(n)) {
                    self.survol = Some(Geste::Onglet(n));
                    self.minuteur(T_ONGLET, 600);
                    self.tout();
                }
                return self.onglets[n].lieu.dossier().filter(|_| matches!(self.onglets[n].lieu, Lieu::Dossier(_))).map(Into::into);
            }
            Some(_) => (None, None),
            None => {
                let o = self.onglet();
                // Rien ne se dépose dans un dossier de la Corbeille.
                if o.lieu.corbeille() {
                    self.cible = None;
                    return None;
                }
                let sur = self.grille.sous(x, y, o.defile).filter(|p| o.elem(*p).is_some_and(|i| o.liste.v[i as usize].dossier() && !(DE_NOUS.get() && o.choix.a(i))));
                match (sur, &o.lieu) {
                    (Some(p), _) => (Some(Cible::Element(p)), o.elem(p).map(|i| o.liste.chemin(i))),
                    (None, Lieu::Dossier(p)) if self.parties().contenu.contient(x, y) && matches!(o.etat, Etat::Pret) => (Some(Cible::Ici), Some(p.clone())),
                    _ => (None, None),
                }
            }
        };
        if self.survol.take().is_some() {
            self.minuteur(T_ONGLET, 0);
            self.tout();
        }
        if cible != self.cible {
            self.cible = cible;
            self.tout();
        }
        vers
    }
    fn ne_plus_viser(&mut self) {
        self.minuteur(T_ONGLET, 0);
        self.survol = None;
        if self.cible.take().is_some() {
            self.tout();
        }
    }
}
/// Pour les essais : un glissement complet, sans souris, de `v` vers ce point de la fenêtre.
#[cfg(feature = "scenario")]
pub fn simuler(f: HWND, v: &[(PathBuf, u32)], x: i32, y: i32, touches: u32) -> String {
    let r = (|| -> Result<String> {
        let (r, d) = (Receveur::nouveau(f), donnees(v)?);
        let mut p = POINT { x, y };
        unsafe {
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(f, &mut p);
            let (p, t) = (POINTL { x: p.x, y: p.y }, MODIFIERKEYS_FLAGS(touches | 1));
            let mut e = DROPEFFECT_COPY | DROPEFFECT_MOVE;
            r.DragEnter(&d, t, p, &mut e)?;
            let voulu = e;
            e = DROPEFFECT_COPY | DROPEFFECT_MOVE;
            r.DragOver(t, p, &mut e)?;
            e = DROPEFFECT_COPY | DROPEFFECT_MOVE;
            r.Drop(&d, t, p, &mut e)?;
            Ok(format!("glisser : {} puis {}", voulu.0, e.0))
        }
    })();
    r.unwrap_or_else(|e| format!("glisser : {e}"))
}

/// Pour les essais : un fichier qui n'existe pas encore, comme une pièce jointe, lâché sur ce point.
#[cfg(feature = "scenario")]
pub fn simuler_virtuel(f: HWND, nom: &str, texte: &str, x: i32, y: i32) -> String {
    let r = (|| -> Result<String> {
        unsafe {
            let d: IDataObject = SHCreateDataObject(None, None, None)?;
            let mettre = |format: u16, lindex: i32, o: &[u8]| -> Result<()> {
                let g = GlobalAlloc(GMEM_MOVEABLE, o.len())?;
                std::ptr::copy_nonoverlapping(o.as_ptr(), GlobalLock(g) as *mut u8, o.len());
                let _ = GlobalUnlock(g);
                let c = FORMATETC { cfFormat: format, dwAspect: DVASPECT_CONTENT.0, lindex, tymed: TYMED_HGLOBAL.0 as u32, ..Default::default() };
                d.SetData(&c, &STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: g }, ..Default::default() }, true)
            };
            let mut g = FILEGROUPDESCRIPTORW { cItems: 1, ..Default::default() };
            let mut n = [0u16; 260];
            nom.encode_utf16().zip(n.iter_mut()).for_each(|(c, x)| *x = c);
            g.fgd[0] = FILEDESCRIPTORW { dwFlags: FD_FILESIZE.0 as u32, nFileSizeLow: texte.len() as u32, cFileName: n, ..Default::default() };
            mettre(format(CFSTR_FILEDESCRIPTORW), -1, std::slice::from_raw_parts(&g as *const _ as *const u8, size_of_val(&g)))?;
            mettre(format(CFSTR_FILECONTENTS), 0, texte.as_bytes())?;
            let r = Receveur::nouveau(f);
            let mut p = POINT { x, y };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(f, &mut p);
            let (p, mut e) = (POINTL { x: p.x, y: p.y }, DROPEFFECT_COPY);
            r.DragEnter(&d, MK_LBUTTON, p, &mut e)?;
            let voulu = e;
            e = DROPEFFECT_COPY;
            r.Drop(&d, MK_LBUTTON, p, &mut e)?;
            Ok(format!("virtuel : {} puis {}", voulu.0, e.0))
        }
    })();
    r.unwrap_or_else(|e| format!("virtuel : {e}"))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn aller_retour_des_chemins() {
        let v: Vec<PathBuf> = vec!["C:\\a b\\é.txt".into(), "\\\\serveur\\partage\\x".into()];
        assert_eq!(deballer(&paquet(&v)), v);
        assert!(deballer(&[]).is_empty() && deballer(&[9; 12]).is_empty() && deballer(&paquet(&[])).is_empty());
        // L'ancienne forme, une lettre par octet.
        let mut o: Vec<u8> = [20u32, 0, 0, 0, 0].iter().flat_map(|n| n.to_le_bytes()).collect();
        o.extend(b"C:\\x\0D:\\y\0\0");
        assert_eq!(deballer(&o), [PathBuf::from("C:\\x"), "D:\\y".into()]);
    }
    #[test]
    fn un_nom_trompeur_n_est_pas_pris_pour_son_voisin() {
        let v: Vec<PathBuf> = vec!["C:\\x\\a.".into(), "C:\\x\\a ".into()];
        let r = deballer(&paquet(&v));
        assert!(r.len() == 2 && r.iter().zip(&v).all(|(a, b)| a.as_os_str() == b.as_os_str()), "{r:?}");
    }
    #[test]
    fn copier_ou_deplacer() {
        let tout = DROPEFFECT(7);
        let q = |t: u32, v: &str, vers: &str| que_faire(MODIFIERKEYS_FLAGS(t), tout, &[v.into()], Path::new(vers));
        assert_eq!((q(0, "C:\\a\\x", "c:\\b"), q(0, "C:\\a\\x", "D:\\b"), q(MK_CONTROL.0, "C:\\a\\x", "C:\\b"), q(MK_SHIFT.0, "C:\\a\\x", "D:\\b")), (DROPEFFECT_MOVE, DROPEFFECT_COPY, DROPEFFECT_COPY, DROPEFFECT_MOVE));
        assert_eq!(que_faire(MODIFIERKEYS_FLAGS(0), DROPEFFECT_COPY, &["C:\\a".into()], Path::new("C:\\b")), DROPEFFECT_COPY, "ce qui est permis d'abord");
        assert_eq!(que_faire(MODIFIERKEYS_FLAGS(0), DROPEFFECT_LINK, &[], Path::new("C:\\b")), DROPEFFECT_NONE);
    }
    #[test]
    fn un_objet_que_les_autres_comprennent() {
        unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); }
        // Ni l'un ni l'autre n'existe : Windows ne va pas voir.
        let v: Vec<(PathBuf, u32)> = vec![("C:\\Q rien\\a.txt".into(), 32), ("C:\\Q rien\\d".into(), 16)];
        let d = donnees(&v).unwrap();
        assert_eq!(deballer(&prendre(&d, FICHIERS)), v.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
    }
}
