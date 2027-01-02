//! Ce que Windows sait : registre, programmes ouverts, versions, lancement avec Windows.
use std::path::Path;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

fn texte(u: &[u16]) -> String {
    String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())])
}

// -------------------------------------------------------------- Registre ------

pub fn reg_nombre(racine: HKEY, cle: &str, nom: &str) -> Option<u32> {
    let (mut v, mut n) = (0u32, 4u32);
    let r = unsafe { RegGetValueW(racine, &HSTRING::from(cle), &HSTRING::from(nom), RRF_RT_REG_DWORD, None, Some(&mut v as *mut _ as _), Some(&mut n)) };
    (r == ERROR_SUCCESS).then_some(v)
}
pub fn reg_octets(racine: HKEY, cle: &str, nom: &str) -> Option<Vec<u8>> {
    let mut n = 0u32;
    let (cle, nom) = (HSTRING::from(cle), HSTRING::from(nom));
    unsafe {
        if RegGetValueW(racine, &cle, &nom, RRF_RT_ANY, None, None, Some(&mut n)) != ERROR_SUCCESS {
            return None;
        }
        let mut v = vec![0u8; n as usize + 2];
        n = v.len() as u32;
        (RegGetValueW(racine, &cle, &nom, RRF_RT_ANY, None, Some(v.as_mut_ptr() as _), Some(&mut n)) == ERROR_SUCCESS).then(|| {
            v.truncate(n as usize);
            v
        })
    }
}
pub fn reg_texte(racine: HKEY, cle: &str, nom: &str) -> Option<String> {
    reg_octets(racine, cle, nom).map(|o| texte(&o.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
}
pub fn reg_ecrire(cle: &str, nom: &str, genre: REG_VALUE_TYPE, octets: &[u8]) -> Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(cle), &HSTRING::from(nom), genre.0, Some(octets.as_ptr() as _), octets.len() as u32) }.ok()
}
pub fn reg_enlever(cle: &str, nom: &str) {
    let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, &HSTRING::from(cle), &HSTRING::from(nom)) };
}
pub fn utf16(s: &str) -> Vec<u8> {
    s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect()
}
pub fn reg_existe(racine: HKEY, cle: &str) -> bool {
    let mut k = HKEY::default();
    let ok = unsafe { RegOpenKeyExW(racine, &HSTRING::from(cle), None, KEY_READ, &mut k) } == ERROR_SUCCESS;
    if ok {
        let _ = unsafe { RegCloseKey(k) };
    }
    ok
}
pub fn reg_cles(racine: HKEY, cle: &str) -> Vec<String> {
    let mut k = HKEY::default();
    let mut v = vec![];
    unsafe {
        if RegOpenKeyExW(racine, &HSTRING::from(cle), None, KEY_READ, &mut k) != ERROR_SUCCESS {
            return v;
        }
        for i in 0.. {
            let mut nom = [0u16; 256];
            let mut n = 256;
            if RegEnumKeyExW(k, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None) != ERROR_SUCCESS {
                break;
            }
            v.push(texte(&nom));
        }
        let _ = RegCloseKey(k);
    }
    v
}

const AVANCE: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced";
/// Boutons au centre (Windows 11) : le début de la barre est vide.
pub fn windows_11() -> bool {
    static OUI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *OUI.get_or_init(|| reg_texte(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuildNumber").and_then(|b| b.parse::<u32>().ok()).unwrap_or(0) >= 22000)
}
pub fn barre_centree() -> bool {
    windows_11() && reg_nombre(HKEY_CURRENT_USER, AVANCE, "TaskbarAl") != Some(0)
}
/// Windows peut n'afficher la barre que sur l'écran principal.
pub fn barre_partout() -> bool {
    reg_nombre(HKEY_CURRENT_USER, AVANCE, "MMTaskbarEnabled") != Some(0)
}
pub fn theme_clair() -> bool {
    reg_nombre(HKEY_CURRENT_USER, "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize", "AppsUseLightTheme").is_some_and(|v| v != 0)
}

// ------------------------------------------------------------ Programmes ------

pub struct Processus {
    pub numero: u32,
    pub nom: String,
}
impl Processus {
    pub fn chemin(&self) -> Option<String> {
        unsafe {
            let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, self.numero).ok()?;
            let mut t = [0u16; 1024];
            let mut n = 1024;
            let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(t.as_mut_ptr()), &mut n);
            let _ = CloseHandle(p);
            r.ok().map(|_| texte(&t))
        }
    }
    pub fn arreter(&self) -> Result<()> {
        unsafe {
            let p = OpenProcess(PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, false, self.numero)?;
            let r = TerminateProcess(p, 0);
            WaitForSingleObject(p, 3000);
            let _ = CloseHandle(p);
            r
        }
    }
}
/// Les programmes ouverts qui s'appellent ainsi, sans « .exe ».
pub fn processus(noms: &[&str]) -> Vec<Processus> {
    let mut v = vec![];
    unsafe {
        let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return v };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut encore = Process32FirstW(s, &mut e).is_ok();
        while encore {
            let nom = texte(&e.szExeFile);
            let court = nom.strip_suffix(".exe").or_else(|| nom.strip_suffix(".EXE")).unwrap_or(&nom);
            if noms.iter().any(|n| n.eq_ignore_ascii_case(court)) {
                v.push(Processus { numero: e.th32ProcessID, nom: court.into() });
            }
            encore = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
    }
    v
}

/// La version écrite dans un programme : (majeure, mineure, correctif, révision).
pub fn version_fichier(f: &Path) -> Option<[u32; 4]> {
    unsafe {
        let f = HSTRING::from(f.as_os_str());
        let n = GetFileVersionInfoSizeW(&f, None);
        let mut v = vec![0u8; n as usize];
        GetFileVersionInfoW(&f, None, n, v.as_mut_ptr() as _).ok()?;
        let (mut p, mut l) = (std::ptr::null_mut(), 0);
        if n == 0 || !VerQueryValueW(v.as_ptr() as _, w!("\\"), &mut p, &mut l).as_bool() {
            return None;
        }
        let i = &*(p as *const VS_FIXEDFILEINFO);
        Some([i.dwFileVersionMS >> 16, i.dwFileVersionMS & 0xffff, i.dwFileVersionLS >> 16, i.dwFileVersionLS & 0xffff])
    }
}
/// Un texte de la fiche d'un programme : « ProductName », « ProductVersion »...
pub fn fiche_fichier(f: &Path, quoi: &str) -> Option<String> {
    unsafe {
        let f = HSTRING::from(f.as_os_str());
        let n = GetFileVersionInfoSizeW(&f, None);
        let mut v = vec![0u8; n as usize];
        GetFileVersionInfoW(&f, None, n, v.as_mut_ptr() as _).ok()?;
        let (mut p, mut l) = (std::ptr::null_mut(), 0);
        if n == 0 || !VerQueryValueW(v.as_ptr() as _, w!("\\VarFileInfo\\Translation"), &mut p, &mut l).as_bool() || l < 4 {
            return None;
        }
        let x = *(p as *const [u16; 2]);
        let cle = HSTRING::from(format!("\\StringFileInfo\\{:04x}{:04x}\\{quoi}", x[0], x[1]));
        if !VerQueryValueW(v.as_ptr() as _, &cle, &mut p, &mut l).as_bool() || l == 0 {
            return None;
        }
        Some(texte(std::slice::from_raw_parts(p as *const u16, l as usize)).trim().to_string())
    }
}

/// Ouvrir un programme, un fichier ou une page de Windows, comme un double clic.
pub fn ouvrir(cible: &str, arguments: &str) -> std::result::Result<(), String> {
    let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(cible), &HSTRING::from(arguments), None, SW_SHOWNORMAL) };
    if r.0 as usize > 32 {
        Ok(())
    } else {
        // Windows laisse parfois sa place vide pour le nom du programme.
        let nom = Path::new(cible).file_name().map_or(cible.into(), |n| n.to_string_lossy());
        Err(Error::from_thread().message().replace("%1", &nom))
    }
}

/// Windows demande l'autorisation, puis l'ouvre avec les droits.
pub fn ouvrir_en_administrateur(cible: &str) -> std::result::Result<(), String> {
    let r = unsafe { ShellExecuteW(None, w!("runas"), &HSTRING::from(cible), None, None, SW_SHOWNORMAL) };
    if r.0 as usize > 32 { Ok(()) } else { Err(Error::from_thread().message()) }
}

/// Un raccourci dans le menu Démarrer. À écrire hors du fil de la fenêtre.
pub fn raccourci(lien: &Path, cible: &Path, dossier: &Path, description: &str) -> std::result::Result<(), String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
    crate::pc::com();
    let h = |p: &Path| HSTRING::from(p.as_os_str());
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message())?;
        l.SetPath(&h(cible)).and_then(|_| l.SetWorkingDirectory(&h(dossier))).and_then(|_| l.SetDescription(&HSTRING::from(description))).map_err(|e| e.message())?;
        l.cast::<IPersistFile>().and_then(|f| f.Save(&h(lien), true)).map_err(|e| e.message())
    }
}

/// Un autre Opti Monor est ouvert avec ce nom de verrou.
pub fn verrou_pris(nom: &str) -> bool {
    unsafe {
        match OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &HSTRING::from(nom)) {
            Ok(h) => {
                let _ = CloseHandle(h);
                true
            }
            Err(e) => e.code() == ERROR_ACCESS_DENIED.to_hresult(), // ouvert en administrateur
        }
    }
}

// ------------------------------------------------- Lancement avec Windows ------

fn dossier_taches() -> Result<ITaskFolder> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let vide = VARIANT::default();
        s.Connect(&vide, &vide, &vide, &vide)?;
        s.GetFolder(&BSTR::from("\\"))
    }
}
/// `verifier` : Windows lit la tâche et dit si elle est juste, sans rien créer.
pub fn tache_ecrire(nom: &str, xml: &str, verifier: bool) -> Result<()> {
    unsafe {
        let vide = VARIANT::default();
        let comment = if verifier { TASK_VALIDATE_ONLY.0 } else { TASK_CREATE_OR_UPDATE.0 };
        // À blanc, Windows ne rend pas de tâche : ce n'est pas une erreur.
        match dossier_taches()?.RegisterTask(&BSTR::from(nom), &BSTR::from(xml), comment, &vide, &vide, TASK_LOGON_INTERACTIVE_TOKEN, &vide) {
            Err(e) if e.code().is_err() => Err(e),
            _ => Ok(()),
        }
    }
}
/// Le programme que lance une tâche ; vide si elle n'existe pas.
pub fn tache_commande(nom: &str) -> String {
    let xml = dossier_taches().and_then(|d| unsafe { d.GetTask(&BSTR::from(nom))?.Xml() }).map(|x| x.to_string()).unwrap_or_default();
    entre(&xml, "<Command>", "</Command>").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
}
fn entre<'a>(s: &'a str, a: &str, b: &str) -> &'a str {
    s.split_once(a).and_then(|x| x.1.split_once(b)).map_or("", |x| x.0.trim())
}
pub fn tache_enlever(nom: &str) {
    let _ = dossier_taches().and_then(|d| unsafe { d.DeleteTask(&BSTR::from(nom), 0) });
}
pub fn moi() -> String {
    let v = |n: &str| std::env::var(n).unwrap_or_default();
    format!("{}\\{}", v("USERDOMAIN"), v("USERNAME"))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn registre_et_versions() {
        assert!(reg_texte(HKEY_LOCAL_MACHINE, "SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "ProductName").is_some());
        assert!(reg_nombre(HKEY_LOCAL_MACHINE, "SOFTWARE\\Rien\\Du\\Tout", "x").is_none());
        let v = version_fichier(Path::new("C:\\Windows\\explorer.exe")).unwrap();
        assert!(v[0] >= 6, "Windows donne 6.2 à un programme sans fiche de compatibilité");
        assert!(fiche_fichier(Path::new("C:\\Windows\\explorer.exe"), "ProductName").unwrap().contains("Windows"));
        assert!(!processus(&["explorer", "sihost"]).is_empty());
    }
    #[test]
    fn commande_d_une_tache() {
        assert_eq!(entre("<Exec><Command> C:\\a b\\x.exe </Command></Exec>", "<Command>", "</Command>"), "C:\\a b\\x.exe");
        assert_eq!(entre("<Exec/>", "<Command>", "</Command>"), "");
        assert_eq!(tache_commande("Opti Monor, une tâche qui n'existe pas"), "");
    }
}

/// La fenêtre de Windows où choisir un fichier. À lancer à part ; rien si la personne annule. `motif` : « *.exe ».
pub fn choisir_fichier(fenetre: isize, titre: &str, genre: &str, motif: &str) -> Option<String> {
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, SIGDN_FILESYSPATH};
    if crate::pc::a_blanc() {
        // Les essais disent d'avance ce qui serait choisi.
        return std::env::var("OPTI_ESSAI_FICHIER").ok().filter(|s| !s.is_empty());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let (genre, motif) = (HSTRING::from(genre), HSTRING::from(motif));
        f.SetTitle(&HSTRING::from(titre)).ok()?;
        f.SetFileTypes(&[COMDLG_FILTERSPEC { pszName: PCWSTR(genre.as_ptr()), pszSpec: PCWSTR(motif.as_ptr()) }]).ok()?;
        f.SetOptions(f.GetOptions().ok()? | FOS_FILEMUSTEXIST | FOS_FORCEFILESYSTEM).ok()?;
        f.Show(Some(HWND(fenetre as _))).ok()?;
        let p = f.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
/// La même fenêtre, pour un dossier.
pub fn choisir_dossier(fenetre: isize, titre: &str) -> Option<String> {
    use windows::Win32::UI::Shell::{FileOpenDialog, IFileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH};
    if crate::pc::a_blanc() {
        return std::env::var("OPTI_ESSAI_DOSSIER").ok().filter(|s| !s.is_empty());
    }
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let f: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        f.SetTitle(&HSTRING::from(titre)).ok()?;
        f.SetOptions(f.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        f.Show(Some(HWND(fenetre as _))).ok()?;
        let p = f.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}
