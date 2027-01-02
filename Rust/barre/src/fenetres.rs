//! Les fenêtres ouvertes, une icône par programme, et ce qui occupe tout l'écran.
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::EnhancedStorage::{PKEY_AppUserModel_ID, PKEY_FileDescription};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::Com::StructuredStorage::PropVariantToStringAlloc;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, SHGetPropertyStoreForWindow};
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Programme {
    /// Ce qui réunit les fenêtres d'un même programme.
    pub cle: String,
    pub chemin: String,
    pub fenetres: Vec<isize>,
}

/// Ce qu'on sait déjà d'une fenêtre : son programme ne change pas.
pub type Connues = HashMap<isize, (u32, String, String)>;

pub fn h(f: isize) -> HWND {
    HWND(f as *mut c_void)
}

pub fn classe(f: HWND) -> String {
    let mut t = [0u16; 128];
    let n = unsafe { GetClassNameW(f, &mut t) };
    String::from_utf16_lossy(&t[..n.max(0) as usize])
}

/// L'une de nos propres fenêtres.
pub fn a_nous(f: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
    #[cfg(feature = "scenario")]
    if classe(f) != "OptiMonor.Barre" {
        return false; // les fausses fenêtres d'un essai sont dans le même programme
    }
    pid == std::process::id()
}
pub fn existe(f: isize) -> bool {
    unsafe { IsWindow(Some(h(f))) }.as_bool()
}
pub fn visible(f: isize) -> bool {
    unsafe { IsWindowVisible(h(f)).as_bool() && !IsIconic(h(f)).as_bool() }
}
#[cfg(feature = "scenario")]
pub fn nom_classe(f: isize) -> String {
    classe(h(f))
}
/// Les mêmes règles que Alt+Tab, pour les fenêtres du bureau à l'écran.
pub fn compte(f: HWND) -> bool {
    unsafe { IsWindowVisible(f) }.as_bool() && pour_alt_tab(f) && !crate::bureaux_ici::ailleurs(f.0 as isize)
}
/// Ce que montrent la barre et Alt+Tab : celles des autres bureaux aussi, si la personne l'a choisi.
pub fn listee(f: HWND) -> bool {
    compte(f) || crate::bureaux_ici::a_montrer_aussi(f.0 as isize) && pour_alt_tab(f)
}
/// Celle à qui elle appartient, en remontant jusqu'au bout. `GA_ROOTOWNER` s'arrête à une boîte qui n'a pas le style WS_POPUP.
pub fn chef(f: isize) -> isize {
    let mut c = f;
    for _ in 0..32 {
        match unsafe { GetWindow(h(c), GW_OWNER) } {
            Ok(p) if !p.is_invalid() => c = p.0 as isize,
            _ => break,
        }
    }
    c
}
/// Sans regarder si elle est visible.
pub fn pour_alt_tab(f: HWND) -> bool {
    !masquee(f) && meme_masquee(f)
}
/// Pareil, pour une fenêtre d'un autre bureau de Windows, qu'il masque.
pub fn meme_masquee(f: HWND) -> bool {
    unsafe {
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(f, GWL_EXSTYLE) as u32);
        if GetWindowTextLengthW(f) == 0 || ex.contains(WS_EX_TOOLWINDOW) {
            return false;
        }
        if GetWindow(f, GW_OWNER).is_ok_and(|p| !p.is_invalid()) && !ex.contains(WS_EX_APPWINDOW) {
            return false;
        }
        if ex.contains(WS_EX_NOACTIVATE) && !ex.contains(WS_EX_APPWINDOW) {
            return false;
        }
        !matches!(classe(f).as_str(), "Progman" | "WorkerW" | "Windows.UI.Core.CoreWindow" | "Shell_TrayWnd")
    }
}

pub fn chemin(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut t, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(t.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&t[..n as usize]))
    }
}
/// D'autres exemplaires de ce programme tournent-ils encore ? Ceux qui portent la marque `sauf` suivie de leur numéro ne comptent pas.
pub fn autres_exemplaires(sauf: &str) -> bool {
    let Ok(moi) = std::env::current_exe() else { return false };
    let fichier = moi.file_name().unwrap_or_default().to_os_string();
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return false };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut suite = Process32FirstW(s, &mut e).is_ok();
        let mut un = false;
        while suite && !un {
            let nom = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]);
            let pid = e.th32ProcessID;
            if pid != std::process::id() && fichier.eq_ignore_ascii_case(&nom) {
                let commande = OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(format!("{sauf}{pid}"))).map(|m| CloseHandle(m)).is_ok();
                un = !commande && chemin(pid).is_some_and(|c| moi.as_os_str().eq_ignore_ascii_case(&c));
            }
            suite = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        un
    }
}
/// Les programmes ouverts qui portent ce nom.
pub fn du_nom_de(fichier: &str) -> Vec<u32> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut suite = Process32FirstW(s, &mut e).is_ok();
        while suite {
            let nom = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]);
            if fichier.eq_ignore_ascii_case(&nom) {
                v.push(e.th32ProcessID);
            }
            suite = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}
/// Le programme de ce nom ouvert par celui-là.
pub fn enfant_de(pere: u32, fichier: &std::ffi::OsStr) -> Option<u32> {
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut suite = Process32FirstW(s, &mut e).is_ok();
        let mut r = None;
        while suite && r.is_none() {
            let nom = String::from_utf16_lossy(&e.szExeFile[..e.szExeFile.iter().position(|c| *c == 0).unwrap_or(0)]);
            r = (e.th32ParentProcessID == pere && fichier.eq_ignore_ascii_case(&nom)).then_some(e.th32ProcessID);
            suite = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        r
    }
}
/// L'identité que certains programmes donnent à leurs fenêtres (applications du Store surtout).
fn identite(f: HWND) -> Option<String> {
    unsafe {
        identite_de(&SHGetPropertyStoreForWindow::<IPropertyStore>(f).ok()?)
    }
}
fn identite_de(s: &IPropertyStore) -> Option<String> {
    unsafe { prendre(PropVariantToStringAlloc(&s.GetValue(&PKEY_AppUserModel_ID).ok()?).ok()?) }
}

unsafe extern "system" fn ramasser(f: HWND, l: LPARAM) -> BOOL {
    (*(l.0 as *mut Vec<isize>)).push(f.0 as isize);
    true.into()
}

/// Toutes les fenêtres de ce bureau, de la première à la dernière, même cachées.
pub fn toutes() -> Vec<isize> {
    let mut v: Vec<isize> = vec![];
    let _ = unsafe { EnumWindows(Some(ramasser), LPARAM(&mut v as *mut _ as isize)) };
    v
}
/// Le programme d'une fenêtre : ce qui le désigne, et son fichier.
pub fn programme_de(f: isize) -> (String, String) {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h(f), Some(&mut pid)) };
    let ou = chemin(pid).unwrap_or_default();
    (identite(h(f)).unwrap_or_else(|| ou.to_lowercase()), ou)
}
/// Programmes ouverts. `ordre` garde leur place d'une fois sur l'autre.
pub fn ouverts(connues: &mut Connues, ordre: &mut Vec<String>) -> Vec<Programme> {
    let vues: Vec<isize> = toutes().into_iter().filter(|&f| listee(h(f))).collect();
    connues.retain(|f, _| vues.contains(f));
    let mut par: Vec<Programme> = vec![];
    for f in vues {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(h(f), Some(&mut pid)) };
        if connues.get(&f).is_none_or(|c| c.0 != pid) {
            let ou = chemin(pid).unwrap_or_default();
            let cle = identite(h(f)).unwrap_or_else(|| ou.to_lowercase());
            connues.insert(f, (pid, cle, ou));
        }
        let (_, cle, ou) = &connues[&f];
        if cle.is_empty() {
            continue;
        }
        match par.iter_mut().find(|p| p.cle == *cle) {
            Some(p) => p.fenetres.push(f),
            None => par.push(Programme { cle: cle.clone(), chemin: ou.clone(), fenetres: vec![f] }),
        }
    }
    ordre.retain(|c| par.iter().any(|p| p.cle == *c));
    for p in par.iter().rev() {
        if !ordre.contains(&p.cle) {
            ordre.push(p.cle.clone());
        }
    }
    par.sort_by_key(|p| ordre.iter().position(|c| *c == p.cle));
    par
}

/// Où sont ces fenêtres à l'écran, sans leur ombre. Une fenêtre réduite n'est nulle part.
pub fn places(p: &[Programme]) -> Vec<RECT> {
    let place = |f: isize| unsafe {
        let mut r = RECT::default();
        let vue = !IsIconic(h(f)).as_bool() && DwmGetWindowAttribute(h(f), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_ok();
        vue.then_some(r)
    };
    p.iter().flat_map(|p| &p.fenetres).filter(|f| !crate::bureaux_ici::ailleurs(**f)).filter_map(|f| place(*f)).collect()
}

/// L'icône d'un programme, en pixels BGRA prémultipliés.
pub fn icone(cle: &str, chemin: &str, cote: i32) -> Option<(u32, u32, Vec<u8>)> {
    let essai = |nom: String| -> Result<(u32, u32, Vec<u8>)> {
        unsafe {
            let i: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(nom), None)?;
            let b = i.GetImage(SIZE { cx: cote, cy: cote }, SIIGBF_ICONONLY)?;
            let r = pixels(b);
            let _ = DeleteObject(b.into());
            r.ok_or_else(|| E_FAIL.into())
        }
    };
    let magasin = (!cle.eq_ignore_ascii_case(chemin)).then(|| essai(format!("shell:AppsFolder\\{cle}")).ok()).flatten();
    magasin.or_else(|| essai(chemin.to_string()).ok())
}
fn pixels(b: HBITMAP) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut i = BITMAP::default();
        if GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut i as *mut _ as _)) == 0 || i.bmWidth <= 0 || i.bmHeight <= 0 {
            return None;
        }
        let (l, h) = (i.bmWidth, i.bmHeight);
        let mut px = vec![0u8; (l * h * 4) as usize];
        let mut e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
        let dc = GetDC(None);
        let n = GetDIBits(dc, b, 0, h as u32, Some(px.as_mut_ptr() as _), &mut e, DIB_RGB_COLORS);
        ReleaseDC(None, dc);
        if n == 0 {
            return None;
        }
        // Une icône sans transparence n'a que des zéros à cet endroit : elle est pleine.
        if px.iter().skip(3).step_by(4).all(|a| *a == 0) {
            px.iter_mut().skip(3).step_by(4).for_each(|a| *a = 255);
        }
        Some((l as u32, h as u32, px))
    }
}

/// Ce qu'un clic sur l'icône doit faire, su avant de le demander à Windows : la barre le montre sans attendre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geste {
    Montrer(isize),
    Reduire(isize),
    Lancer,
}
/// Montrer le programme, passer à sa fenêtre suivante, ou la réduire si elle est seule et déjà devant.
pub fn geste(fenetres: &[isize], devant: isize) -> Geste {
    match fenetres {
        [] => Geste::Lancer,
        [f] if *f == devant => Geste::Reduire(*f),
        // La plus ancienne des autres : on fait ainsi le tour.
        f if f.contains(&devant) => Geste::Montrer(f[f.len() - 1]),
        f => Geste::Montrer(f[0]),
    }
}
pub fn montrer(f: isize) {
    crate::bureaux_ici::rejoindre(f);
    unsafe {
        if IsIconic(h(f)).as_bool() {
            let _ = ShowWindowAsync(h(f), SW_RESTORE);
        }
        let _ = SetForegroundWindow(h(f));
    }
}
pub fn reduire(f: isize) {
    let _ = unsafe { ShowWindowAsync(h(f), SW_MINIMIZE) };
}
/// Demande à la fenêtre de se fermer, comme sa croix : elle peut encore proposer d'enregistrer.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn fermer(f: isize) {
    let _ = unsafe { PostMessageW(Some(h(f)), WM_SYSCOMMAND, WPARAM(SC_CLOSE as usize), LPARAM(0)) };
}
pub fn titre(f: isize) -> String {
    let mut t = [0u16; 256];
    // Lu dans ce que Windows garde : une fenêtre bloquée ne bloque pas la barre.
    let n = unsafe { InternalGetWindowText(h(f), &mut t) };
    String::from_utf16_lossy(&t[..n.max(0) as usize])
}
/// Où est cette fenêtre, réduite ou non, pour connaître la forme de son aperçu.
pub fn dimensions(f: isize) -> (f32, f32) {
    let r = place(f);
    ((r.right - r.left).max(1) as f32, (r.bottom - r.top).max(1) as f32)
}
/// Où elle est à l'écran ; réduite, où elle reviendra.
pub fn place(f: isize) -> RECT {
    unsafe {
        let mut p = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
        let mut r = RECT::default();
        if IsIconic(h(f)).as_bool() && GetWindowPlacement(h(f), &mut p).is_ok() && !p.flags.contains(WPF_RESTORETOMAXIMIZED) {
            // Windows la compte depuis le coin de la place libre, pas de l'écran.
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST), &mut i);
            let (x, y) = (i.rcWork.left - i.rcMonitor.left, i.rcWork.top - i.rcMonitor.top);
            let n = p.rcNormalPosition;
            r = RECT { left: n.left + x, top: n.top + y, right: n.right + x, bottom: n.bottom + y };
        } else if IsIconic(h(f)).as_bool() {
            let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
            let _ = GetMonitorInfoW(MonitorFromRect(&p.rcNormalPosition, MONITOR_DEFAULTTONEAREST), &mut i);
            r = i.rcWork;
        } else if DwmGetWindowAttribute(h(f), DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut _ as _, size_of::<RECT>() as u32).is_err() {
            let _ = GetWindowRect(h(f), &mut r);
        }
        r
    }
}

/// Un programme épinglé : ce qui le reconnaît, et ce qui le lance.
#[derive(Clone, Debug, PartialEq)]
pub struct Epingle {
    pub cle: String,
    pub chemin: String,
    pub lancer: String,
}
/// Une clé gardée dans les réglages : l'identité d'une application, ou le chemin d'un programme.
pub fn epingle(cle: &str) -> Epingle {
    let chemin = cle.contains(":\\");
    Epingle { cle: cle.to_string(), chemin: if chemin { cle.to_string() } else { String::new() }, lancer: if chemin { cle.to_string() } else { format!("shell:AppsFolder\\{cle}") } }
}
/// Ce qu'un raccourci ouvre.
pub fn raccourci(p: &std::path::Path) -> Option<Epingle> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ).ok()?;
        let mut t = [0u16; 1024];
        l.GetPath(&mut t, std::ptr::null_mut(), 0).ok()?;
        let n = t.iter().position(|c| *c == 0).unwrap_or(0);
        let chemin = String::from_utf16_lossy(&t[..n]);
        let id = l.cast::<IPropertyStore>().ok().and_then(|s| identite_de(&s));
        // L'Explorateur n'a parfois pas de chemin dans son raccourci.
        let chemin = if chemin.is_empty() && id.as_deref().is_some_and(|i| i.eq_ignore_ascii_case("Microsoft.Windows.Explorer")) { format!("{}\\explorer.exe", std::env::var("WINDIR").unwrap_or_default()) } else { chemin };
        if chemin.is_empty() && id.is_none() {
            return None;
        }
        Some(Epingle { cle: id.unwrap_or_else(|| chemin.to_lowercase()), chemin, lancer: p.to_string_lossy().into_owned() })
    }
}
/// Un raccourci vers « --rendre », à côté de la barre ou de ses données : il remet la barre de Windows même si plus rien ne marche.
/// La fenêtre de Windows pour enregistrer ou ouvrir un fichier de disposition. Rien : la personne a renoncé.
pub fn choisir_fichier(enregistrer: bool, nom: &str, sorte: &str) -> Option<String> {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, FileSaveDialog, IFileDialog, FOS_DONTADDTORECENT, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};
    unsafe {
        let d: IFileDialog = CoCreateInstance(if enregistrer { &FileSaveDialog } else { &FileOpenDialog }, None, CLSCTX_INPROC_SERVER).ok()?;
        let sorte = HSTRING::from(sorte);
        d.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(sorte.as_ptr()), pszSpec: w!("*.disposition") }]).ok()?;
        d.SetDefaultExtension(w!("disposition")).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_FORCEFILESYSTEM | FOS_DONTADDTORECENT).ok()?;
        if enregistrer {
            d.SetFileName(&HSTRING::from(nom)).ok()?;
        }
        d.Show(None).ok()?;
        prendre(d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?)
    }
}
pub fn ecrire_raccourci(ou: &str) -> Result<()> {
    unsafe {
        let exe = HSTRING::from(std::env::current_exe().unwrap_or_default().as_os_str());
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&exe)?;
        l.SetArguments(w!("--rendre"))?;
        l.SetIconLocation(&exe, 0)?;
        l.cast::<IPersistFile>()?.Save(&HSTRING::from(ou), true)?;
        // Il n'y en a qu'un : celui de l'autre langue s'en va.
        let ou = std::path::Path::new(ou);
        crate::remplacer::RACCOURCIS.iter().filter(|n| ou.file_name().is_some_and(|f| f != **n)).for_each(|n| {
            let _ = std::fs::remove_file(ou.with_file_name(n));
        });
        Ok(())
    }
}
/// Devant un programme : l'ouvrir en administrateur. Windows demande alors son accord à la personne.
pub const ADMIN: &str = "admin:";
/// Ouvre un programme, un dossier, une page de réglages. Vrai si Windows a accepté.
#[cfg_attr(feature = "scenario", allow(dead_code))]
pub fn lancer(quoi: &str) -> bool {
    let (verbe, quoi) = quoi.strip_prefix(ADMIN).map_or((PCWSTR::null(), quoi), |q| (w!("runas"), q));
    let quoi = HSTRING::from(quoi);
    // Sans attendre la suite : ce programme-ci peut se fermer juste après.
    let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI, lpVerb: verbe, lpFile: PCWSTR(quoi.as_ptr()), nShow: SW_SHOWNORMAL.0, ..Default::default() };
    // La personne a répondu non : elle a eu sa réponse, il n'y a rien à réessayer.
    match unsafe { ShellExecuteExW(&mut i) } {
        Ok(()) => true,
        Err(e) => e.code() == ERROR_CANCELLED.to_hresult(),
    }
}

/// Ce qui se voit dans l'îlot des programmes : un programme, ou une seule de ses fenêtres quand on montre leurs titres.
#[derive(Clone, Debug, PartialEq)]
pub struct Entree {
    /// Ce qui la reconnaît d'une fois sur l'autre.
    pub id: String,
    pub cle: String,
    pub chemin: String,
    pub fenetres: Vec<isize>,
    pub lancer: Option<String>,
}
impl Entree {
    /// Ce qui ouvre une autre fenêtre de ce programme. Le fichier d'une application du Store ne s'ouvre pas directement, et ses fenêtres
    /// sont tenues par un autre programme : c'est son identité (« Famille!Application ») que Windows sait ouvrir.
    pub fn nouvelle_fenetre(&self) -> String {
        if self.cle.contains('!') && !self.cle.contains(":\\") {
            return format!("shell:AppsFolder\\{}", self.cle);
        }
        if self.chemin.is_empty() { self.lancer.clone().unwrap_or_else(|| self.cle.clone()) } else { self.chemin.clone() }
    }
}
/// Les épinglés d'abord, à leur place, puis les autres dans l'ordre où ils ont été ouverts.
pub fn entrees(programmes: &[Programme], epingles: &[Epingle], une_par_fenetre: bool) -> Vec<Entree> {
    let meme = |p: &Programme, e: &Epingle| p.cle.eq_ignore_ascii_case(&e.cle) || (!e.chemin.is_empty() && p.chemin.eq_ignore_ascii_case(&e.chemin));
    let mut v = vec![];
    let ajouter = |v: &mut Vec<Entree>, p: &Programme, lancer: Option<String>| {
        if une_par_fenetre {
            v.extend(p.fenetres.iter().map(|f| Entree { id: format!("{} {f}", p.cle), cle: p.cle.clone(), chemin: p.chemin.clone(), fenetres: vec![*f], lancer: lancer.clone() }));
        } else {
            v.push(Entree { id: p.cle.clone(), cle: p.cle.clone(), chemin: p.chemin.clone(), fenetres: p.fenetres.clone(), lancer });
        }
    };
    let mut pris = vec![false; programmes.len()];
    for e in epingles {
        let mut ouvert = false;
        for (n, p) in programmes.iter().enumerate() {
            if !pris[n] && meme(p, e) {
                (pris[n], ouvert) = (true, true);
                ajouter(&mut v, p, Some(e.lancer.clone()));
            }
        }
        if !ouvert {
            v.push(Entree { id: e.cle.clone(), cle: e.cle.clone(), chemin: e.chemin.clone(), fenetres: vec![], lancer: Some(e.lancer.clone()) });
        }
    }
    for (p, _) in programmes.iter().zip(&pris).filter(|x| !x.1) {
        ajouter(&mut v, p, None);
    }
    v
}

/// Le nom d'un programme, tel que Windows le dit dans le menu Démarrer ou dans ses propriétés.
pub fn nom(cle: &str, chemin: &str) -> String {
    let du_menu = || unsafe {
        if cle.eq_ignore_ascii_case(chemin) || cle.is_empty() {
            return None;
        }
        let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(format!("shell:AppsFolder\\{cle}")), None).ok()?;
        prendre(i.GetDisplayName(SIGDN_NORMALDISPLAY).ok()?)
    };
    let du_fichier = || unsafe {
        let i: IShellItem2 = SHCreateItemFromParsingName(&HSTRING::from(chemin), None).ok()?;
        prendre(i.GetString(&PKEY_FileDescription).ok()?)
    };
    let du_chemin = || std::path::Path::new(chemin).file_stem().map(|s| s.to_string_lossy().into_owned());
    du_menu().or_else(du_fichier).or_else(du_chemin).unwrap_or_else(|| cle.to_string())
}
/// Un texte que Windows a réservé pour nous.
pub fn prendre(t: PWSTR) -> Option<String> {
    unsafe {
        let r = t.to_string().ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        CoTaskMemFree(Some(t.0 as _));
        r
    }
}

fn couvre(f: RECT, e: RECT) -> bool {
    f.left <= e.left && f.top <= e.top && f.right >= e.right && f.bottom >= e.bottom
}
/// Le bureau lui-même, avec ses icônes.
pub fn est_le_bureau(f: HWND) -> bool {
    matches!(classe(f).as_str(), "Progman" | "WorkerW")
}
/// Une fenêtre qu'on ne fait que traverser du regard : les calques des outils d'enregistrement ou de mesure posés sur tout l'écran.
fn calque(f: HWND) -> bool {
    let ex = WINDOW_EX_STYLE(unsafe { GetWindowLongPtrW(f, GWL_EXSTYLE) } as u32);
    ex.contains(WS_EX_TRANSPARENT) || ex.contains(WS_EX_NOACTIVATE) || ex.contains(WS_EX_LAYERED | WS_EX_TOOLWINDOW)
}
pub fn masquee(f: HWND) -> bool {
    let mut m = 0u32;
    let _ = unsafe { DwmGetWindowAttribute(f, DWMWA_CLOAKED, &mut m as *mut _ as _, 4) };
    m != 0
}
/// Un jeu ou une vidéo occupe tout cet écran. Une fenêtre agrandie n'en est pas un : elle a une barre de titre, ou au moins un bord
/// qu'on peut tirer (beaucoup de programmes dessinent leur titre eux-mêmes).
pub fn plein_ecran(f: HWND, ecran: RECT) -> bool {
    visible(f.0 as isize) && occupe(f, ecran)
}
fn occupe(f: HWND, ecran: RECT) -> bool {
    unsafe {
        let mut r = RECT::default();
        if f.is_invalid() || GetWindowRect(f, &mut r).is_err() || !couvre(r, ecran) || calque(f) {
            return false;
        }
        let style = WINDOW_STYLE(GetWindowLongPtrW(f, GWL_STYLE) as u32);
        let agrandie = IsZoomed(f).as_bool() && (style.contains(WS_CAPTION) || style.contains(WS_THICKFRAME));
        !agrandie && !masquee(f) && !de_windows(&classe(f))
    }
}
/// Ce que Windows pose lui-même sur tout un écran : le bureau, Alt + Tab, le menu Démarrer.
fn de_windows(c: &str) -> bool {
    matches!(c, "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "XamlExplorerHostIslandWindow" | "ForegroundStaging" | "Windows.UI.Core.CoreWindow")
}
/// La fenêtre qui occupe tout cet écran, ou 0. `devant` : celle qui a le clavier ; `avant` : celle qui l'occupait la dernière fois.
pub fn couvrante(devant: HWND, ecran: RECT, moniteur: isize, avant: isize) -> isize {
    if plein_ecran(devant, ecran) {
        return devant.0 as isize;
    }
    let avant = if avant != 0 && plein_ecran(h(avant), ecran) { avant } else { 0 };
    let programme = |f: HWND| {
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(f, Some(&mut pid)) };
        pid
    };
    let c = classe(devant);
    // Alt + Tab est ouvert : on attend de savoir où il mène.
    if matches!(c.as_str(), "XamlExplorerHostIslandWindow" | "ForegroundStaging") {
        return avant;
    }
    let ici = !devant.is_invalid() && unsafe { MonitorFromWindow(devant, MONITOR_DEFAULTTONULL) }.0 as isize == moniteur;
    // Sans l'Explorateur, la recherche de Windows prend parfois le clavier sans se montrer : elle ne dit rien de l'écran.
    let muette = c == "Windows.UI.Core.CoreWindow" && crate::interface::tenue();
    if ici && !est_le_bureau(devant) && !a_nous(devant) && !muette {
        // Une petite fenêtre du lecteur ou du jeu lui-même ne le fait pas quitter ; une autre fenêtre du même navigateur, si.
        let titre = WINDOW_STYLE(unsafe { GetWindowLongPtrW(devant, GWL_STYLE) } as u32).contains(WS_CAPTION);
        let a_lui = || unsafe { GetAncestor(devant, GA_ROOTOWNER) } == h(avant) || !titre && programme(devant) == programme(h(avant));
        return if avant != 0 && a_lui() { avant } else { 0 };
    }
    tout_en_haut(ecran, moniteur)
}
/// Ce qui couvre tout cet écran, vu d'en haut, sans regarder qui a le clavier. Rien si une fenêtre ordinaire est devant.
pub fn tout_en_haut(ecran: RECT, moniteur: isize) -> isize {
    struct Cherche(RECT, isize, isize);
    unsafe extern "system" fn une(f: HWND, l: LPARAM) -> BOOL {
        let c = &mut *(l.0 as *mut Cherche);
        if !visible(f.0 as isize) || MonitorFromWindow(f, MONITOR_DEFAULTTONULL).0 as isize != c.1 && !est_le_bureau(f) {
            return true.into();
        }
        if est_le_bureau(f) {
            return false.into();
        }
        if plein_ecran(f, c.0) {
            c.2 = f.0 as isize;
            return false.into();
        }
        let ex = WINDOW_EX_STYLE(GetWindowLongPtrW(f, GWL_EXSTYLE) as u32);
        // Un petit outil toujours devant ne compte pas ; une fenêtre ordinaire, si.
        (a_nous(f) || calque(f) || ex.contains(WS_EX_TOPMOST) || ex.contains(WS_EX_TOOLWINDOW) || masquee(f) || de_windows(&classe(f))).into()
    }
    let mut c = Cherche(ecran, moniteur, 0);
    let _ = unsafe { EnumWindows(Some(une), LPARAM(&mut c as *mut _ as isize)) };
    c.2
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn une_autre_fenetre() {
        let e = |cle: &str, chemin: &str, lancer: Option<&str>| Entree { id: String::new(), cle: cle.into(), chemin: chemin.into(), fenetres: vec![1], lancer: lancer.map(str::to_string) }.nouvelle_fenetre();
        assert_eq!(e("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", r"C:\Program Files\WindowsApps\x\CalculatorApp.exe", None), r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App");
        assert_eq!(e(r"c:\jeux\wow!\jeu.exe", r"C:\Jeux\Wow!\jeu.exe", None), r"C:\Jeux\Wow!\jeu.exe");
        assert_eq!(e("Brave", r"C:\Brave\brave.exe", Some(r"C:\x.lnk")), r"C:\Brave\brave.exe");
        assert_eq!((e("Outil", "", Some(r"C:\x.lnk")), e("Outil", "", None)), (r"C:\x.lnk".into(), "Outil".into()));
    }
    #[test]
    fn tout_l_ecran() {
        let r = |l, t, d, b| RECT { left: l, top: t, right: d, bottom: b };
        let e = r(0, 0, 2560, 1440);
        assert!(couvre(e, e));
        assert!(!couvre(r(0, 0, 2560, 1400), e), "la barre de Windows se voit encore");
        assert!(!couvre(r(2560, 0, 4480, 1440), e), "un jeu sur l'autre écran");
    }
    /// Avec de vraies fenêtres, jamais montrées.
    #[test]
    fn jeu_ou_fenetre_agrandie() {
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        unsafe {
            let i = GetModuleHandleW(None).unwrap();
            let creer = |style, l, h| CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("essai"), style, 0, 0, l, h, None, None, Some(i.into()), None).unwrap();
            let e = RECT { left: 0, top: 0, right: 800, bottom: 600 };
            let jeu = creer(WS_POPUP, 800, 600);
            assert!(occupe(jeu, e));
            assert!(!plein_ecran(jeu, e), "pas encore montré : il ne couvre rien");
            assert!(!occupe(jeu, RECT { left: 800, top: 0, right: 1600, bottom: 600 }), "jeu sur l'autre écran");
            let agrandie = creer(WS_OVERLAPPEDWINDOW | WS_MAXIMIZE, 900, 700);
            assert!(!occupe(agrandie, e), "une fenêtre agrandie n'est pas un jeu");
            assert!(!occupe(HWND::default(), e) && !plein_ecran(HWND::default(), e));
            let _ = (DestroyWindow(jeu), DestroyWindow(agrandie));
        }
    }
    #[test]
    fn un_clic() {
        assert_eq!(geste(&[], 5), Geste::Lancer);
        assert_eq!([geste(&[5], 5), geste(&[5], 9)], [Geste::Reduire(5), Geste::Montrer(5)]);
        assert_eq!([geste(&[5, 6, 7], 5), geste(&[5, 6, 7], 9)], [Geste::Montrer(7), Geste::Montrer(5)], "le tour de ses fenêtres");
    }
    #[test]
    fn epingles_et_ouverts() {
        let p = |c: &str, ch: &str, f: &[isize]| Programme { cle: c.into(), chemin: ch.into(), fenetres: f.to_vec() };
        let ouverts = [p("discord", r"C:\d.exe", &[1]), p("Brave", r"C:\Brave.exe", &[2, 3]), p(r"c:\windows\explorer.exe", r"C:\Windows\explorer.exe", &[4])];
        let e = [epingle("Brave"), epingle("Spotify"), Epingle { cle: "Microsoft.Windows.Explorer".into(), chemin: r"c:\windows\EXPLORER.EXE".into(), lancer: "x.lnk".into() }];
        let v = entrees(&ouverts, &e, false);
        assert_eq!(v.iter().map(|e| (e.cle.as_str(), e.fenetres.len(), e.lancer.is_some())).collect::<Vec<_>>(), [("Brave", 2, true), ("Spotify", 0, true), (r"c:\windows\explorer.exe", 1, true), ("discord", 1, false)]);
        let v = entrees(&ouverts, &e, true);
        assert_eq!(v.iter().map(|e| e.fenetres.first().copied()).collect::<Vec<_>>(), [Some(2), Some(3), None, Some(4), Some(1)], "une case par fenêtre");
        let mut ids: Vec<_> = v.iter().map(|e| &e.id).collect();
        ids.dedup();
        assert_eq!(ids.len(), v.len());
        assert_eq!(epingle(r"C:\a b.exe").lancer, r"C:\a b.exe");
        assert_eq!(epingle("Un.App!x").lancer, r"shell:AppsFolder\Un.App!x");
    }
    #[test]
    fn noms_et_raccourcis() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        let w = std::env::var("WINDIR").unwrap();
        let n = nom("", &format!("{w}\\System32\\notepad.exe"));
        assert!(!n.is_empty() && !n.contains(".exe"), "{n}");
        assert_eq!(nom("", r"C:\nulle part\Mon Jeu.exe"), "Mon Jeu");
        for e in crate::epingles::de_la_barre() {
            assert!(!e.cle.is_empty() && (e.lancer.ends_with(".lnk") || e.chemin.is_empty()), "{e:?}");
        }
    }
    /// Lecture seule du vrai PC. La personne s'en sert : un programme peut s'ouvrir ou se fermer entre deux lectures, mais ceux qui restent
    /// gardent leur ordre, et un nouveau se met au bout.
    #[test]
    fn vraies_fenetres() {
        // Comme la barre. Sans COM sur ce fil, Windows prêterait celui d'un autre essai, et le reprendrait au milieu d'une lecture.
        unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) }.unwrap();
        let (mut c, mut o) = (Connues::new(), vec![]);
        let [avant, encore, apres] = [0, 1, 2].map(|_| {
            let p = ouverts(&mut c, &mut o);
            assert!(p.iter().all(|p| !p.fenetres.is_empty()));
            p.into_iter().map(|p| p.cle).collect::<Vec<_>>()
        });
        let restent: Vec<_> = avant.iter().filter(|c| encore.contains(c)).cloned().collect();
        assert_eq!(encore[..restent.len()], restent, "les icônes ne changent pas de place");
        assert!(avant.iter().filter(|c| apres.contains(c)).all(|c| encore.contains(c)), "là avant et après, donc là au milieu : {avant:?} {encore:?}");
    }
}
