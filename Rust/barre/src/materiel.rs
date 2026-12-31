//! Ce que Windows montrait près de l'heure à la place de l'Explorateur : clés USB, micro utilisé, langue du clavier. Lecture seule ; rien n'est relu en boucle, Windows prévient.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Globalization::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Les disques qui se retirent : la lettre, puis leur nom.
pub fn cles() -> Vec<(char, String)> {
    let lettres = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|n| lettres >> n & 1 != 0).map(|n| (b'A' + n) as char).filter_map(|l| Some((l, amovible(l)?))).collect()
}
fn amovible(l: char) -> Option<String> {
    let racine = HSTRING::from(format!("{l}:\\"));
    // 2 : amovible, 3 : fixe, comme un disque dur USB.
    if !matches!(unsafe { GetDriveTypeW(&racine) }, 2 | 3) {
        return None;
    }
    unsafe {
        let d = Owned::new(CreateFileW(&HSTRING::from(format!("\\\\.\\{l}:")), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?);
        let q = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
        let mut r = [0u64; 128];
        DeviceIoControl(*d, IOCTL_STORAGE_QUERY_PROPERTY, Some(&q as *const _ as _), size_of_val(&q) as u32, Some(r.as_mut_ptr() as _), size_of_val(&r) as u32, None, None).ok()?;
        // USB, carte SD, carte MMC.
        if ![7, 12, 13].contains(&(*(r.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR)).BusType.0) {
            return None;
        }
        // Un lecteur de cartes vide a une lettre, mais rien à retirer.
        let mut nom = [0u16; 64];
        GetVolumeInformationW(&racine, Some(&mut nom), None, None, None, None).ok()?;
        let nom = String::from_utf16_lossy(&nom[..nom.iter().position(|c| *c == 0).unwrap_or(0)]);
        Some(nom)
    }
}

const MICRO: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone");
struct Cle(HKEY);
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
fn ouvrir(ou: HKEY, quoi: &HSTRING, droits: REG_SAM_FLAGS) -> Option<Cle> {
    let mut c = HKEY::default();
    unsafe { RegOpenKeyExW(ou, quoi, None, droits, &mut c) }.is_ok().then_some(Cle(c))
}
fn enfants(c: &Cle) -> Vec<String> {
    let mut v = vec![];
    for n in 0.. {
        let mut nom = [0u16; 256];
        let mut l = nom.len() as u32;
        if unsafe { RegEnumKeyExW(c.0, n, Some(PWSTR(nom.as_mut_ptr())), &mut l, None, None, None, None) }.is_err() {
            break;
        }
        v.push(String::from_utf16_lossy(&nom[..l as usize]));
    }
    v
}
/// Encore en train d'écouter : Windows a noté le début, et zéro pour la fin.
fn ecoute(c: &Cle, qui: &str) -> bool {
    let lire = |nom: PCWSTR| {
        let (mut v, mut l) = (0u64, 8u32);
        unsafe { RegGetValueW(c.0, &HSTRING::from(qui), nom, RRF_RT_REG_QWORD, None, Some(&mut v as *mut _ as _), Some(&mut l)) }.is_ok().then_some(v)
    };
    lire(w!("LastUsedTimeStart")).is_some_and(|v| v != 0) && lire(w!("LastUsedTimeStop")) == Some(0)
}
/// Le nom d'un programme, d'après la façon dont Windows le range : son chemin avec des dièses, ou l'identité d'une application du Store.
fn nom_de(cle: &str) -> String {
    let nom = match cle.rsplit_once('#') {
        Some((_, f)) => f.strip_suffix(".exe").or(f.strip_suffix(".EXE")).unwrap_or(f),
        None => cle.split('_').next().unwrap_or(cle).rsplit('.').next().unwrap_or(cle),
    };
    let mut c = nom.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}
/// Les programmes qui se servent du micro en ce moment.
pub fn micro() -> Vec<String> {
    let Some(c) = ouvrir(HKEY_CURRENT_USER, &unsafe { MICRO.to_hstring() }, KEY_READ) else { return vec![] };
    let mut v: Vec<String> = enfants(&c).into_iter().filter(|e| e != "NonPackaged" && ecoute(&c, e)).map(|e| nom_de(&e)).collect();
    if let Some(n) = ouvrir(c.0, &"NonPackaged".into(), KEY_READ) {
        v.extend(enfants(&n).into_iter().filter(|e| ecoute(&n, e)).map(|e| nom_de(&e)));
    }
    v.sort();
    v.dedup();
    v
}
/// Appelle `f` dès qu'un programme commence ou finit d'écouter. Un fil de Windows attend, le nôtre dort.
pub fn suivre_micro(f: impl Fn() + Send + Sync + 'static) {
    struct Suivi {
        cle: Cle,
        signal: HANDLE,
        dire: Box<dyn Fn() + Send + Sync>,
    }
    fn armer(s: &Suivi) {
        let _ = unsafe { RegNotifyChangeKeyValue(s.cle.0, true, REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC, Some(s.signal), true) };
    }
    unsafe extern "system" fn change(s: *mut core::ffi::c_void, _: bool) {
        let s = &*(s as *const Suivi);
        armer(s);
        (s.dire)();
    }
    unsafe {
        let Some(cle) = ouvrir(HKEY_CURRENT_USER, &MICRO.to_hstring(), KEY_READ) else { return };
        let Ok(signal) = CreateEventW(None, false, false, None) else { return };
        // Gardé jusqu'à la fin du programme.
        let s: &'static Suivi = Box::leak(Box::new(Suivi { cle, signal, dire: Box::new(f) }));
        armer(s);
        let mut attente = HANDLE::default();
        let _ = RegisterWaitForSingleObject(&mut attente, signal, Some(change), Some(s as *const _ as _), INFINITE, WT_EXECUTEDEFAULT);
    }
}

/// Les claviers installés, celui de cette fenêtre d'abord repéré : ses trois lettres, comme Windows. Rien s'il n'y en a qu'un.
pub fn langue(devant: isize) -> Option<String> {
    if claviers().len() < 2 {
        return None;
    }
    lettres(clavier_de(devant))
}
pub fn clavier_de(devant: isize) -> isize {
    unsafe { GetKeyboardLayout(GetWindowThreadProcessId(HWND(devant as _), None)).0 as isize }
}
pub fn claviers() -> Vec<isize> {
    let mut v = [HKL::default(); 32];
    let n = unsafe { GetKeyboardLayoutList(Some(&mut v)) }.max(0) as usize;
    v[..n].iter().map(|h| h.0 as isize).collect()
}
fn dire(hkl: isize, quoi: u32) -> Option<String> {
    let mut nom = [0u16; 128];
    let n = unsafe { GetLocaleInfoW((hkl & 0xffff) as u32, quoi, Some(&mut nom)) };
    (n > 1).then(|| String::from_utf16_lossy(&nom[..n as usize - 1]))
}
pub fn lettres(hkl: isize) -> Option<String> {
    dire(hkl, LOCALE_SABBREVLANGNAME)
}
/// « Français (France) ».
pub fn en_entier(hkl: isize) -> String {
    let n = dire(hkl, LOCALE_SLOCALIZEDDISPLAYNAME).unwrap_or_default();
    let mut c = n.chars();
    c.next().map(|p| p.to_uppercase().chain(c).collect()).unwrap_or_default()
}
/// Demande au programme de devant de passer à ce clavier, comme le fait Windows.
pub fn changer_de_clavier(devant: isize, hkl: isize) {
    let _ = unsafe { PostMessageW(Some(HWND(devant as _)), WM_INPUTLANGCHANGEREQUEST, WPARAM(0), LPARAM(hkl)) };
}

/// Le navigateur choisi dans Windows.
pub fn navigateur() -> Option<String> {
    use windows::Win32::UI::Shell::{AssocQueryStringW, ASSOCF_NONE, ASSOCSTR_EXECUTABLE};
    let mut o = [0u16; 520];
    let mut n = o.len() as u32;
    unsafe { AssocQueryStringW(ASSOCF_NONE, ASSOCSTR_EXECUTABLE, w!("https"), w!("open"), Some(PWSTR(o.as_mut_ptr())), &mut n) }.ok().ok()?;
    Some(String::from_utf16_lossy(&o[..(n as usize).saturating_sub(1)])).filter(|c| std::path::Path::new(c).is_file())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn noms_des_programmes() {
        assert_eq!(nom_de("C:#Program Files#Voix#discord.exe"), "Discord");
        assert_eq!(nom_de("Microsoft.WindowsCamera_8wekyb3d8bbwe"), "WindowsCamera");
        assert_eq!(lettres(0x040c040c).as_deref(), Some("FRA"));
    }
    /// Lecture seule du vrai PC.
    #[test]
    fn vrai_materiel() {
        println!("{} disques, {} programmes au micro, {} claviers", cles().len(), micro().len(), claviers().len());
    }
}
