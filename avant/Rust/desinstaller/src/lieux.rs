//! Où sont les dossiers de ce PC, et ceux où rien ne se supprime jamais. `Lieux::essai` donne un faux PC complet dans un dossier et une clé à part.
use crate::registre::Registre;
use std::path::{Component, Path, PathBuf};
use windows::Win32::Storage::FileSystem::GetLongPathNameW;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::UI::Shell::*;
use windows_core::{GUID, HSTRING};

#[derive(Clone, Debug, Default)]
pub struct Lieux {
    pub registre: Registre,
    pub windows: PathBuf,
    /// Program Files (les deux), et celui du compte : AppData\Local\Programs.
    pub programmes: Vec<PathBuf>,
    /// ProgramData, puis AppData : Roaming, Local, LocalLow.
    pub donnees: Vec<PathBuf>,
    /// Les dossiers « Programmes » du menu Démarrer : le sien, celui de tous.
    pub menus: Vec<PathBuf>,
    pub bureaux: Vec<PathBuf>,
    /// Documents, images, téléchargements... Ce qui est dedans est à la personne : jamais coché d'avance.
    pub personnels: Vec<PathBuf>,
    /// Ni eux, ni un dossier qui les contient.
    pub racines: Vec<PathBuf>,
    pub temporaires: Vec<PathBuf>,
    /// Le profil de la personne : au-delà, il faut l'autorisation de Windows.
    pub profil: PathBuf,
    /// Le programme qui se sert de ce moteur : ni ses dossiers, ni son nom.
    pub a_nous: Vec<PathBuf>,
    pub nos_noms: Vec<String>,
    /// Comment les montrer : « %APPDATA% ».
    pub etiquettes: Vec<(PathBuf, String)>,
    /// Les sauvegardes de ce qui touche tout le PC. Seuls les administrateurs y écrivent : voir `coffre`.
    pub coffre: PathBuf,
    /// Le dossier d'un faux PC : la Corbeille, les services et les tâches y sont faux aussi.
    pub faux: Option<PathBuf>,
}

fn connu(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.filter(|s| !s.is_empty()).map(PathBuf::from)
    }
}
impl Lieux {
    pub fn du_pc() -> Lieux {
        let tous = |v: &[GUID]| {
            let mut r: Vec<PathBuf> = vec![];
            for p in v.iter().filter_map(connu) {
                if !r.iter().any(|x| x.as_os_str().eq_ignore_ascii_case(&p)) {
                    r.push(p);
                }
            }
            r
        };
        let windows = connu(&FOLDERID_Windows).unwrap_or_else(|| PathBuf::from("C:\\Windows"));
        let profil = connu(&FOLDERID_Profile).unwrap_or_default();
        let (roaming, local) = (connu(&FOLDERID_RoamingAppData).unwrap_or_default(), connu(&FOLDERID_LocalAppData).unwrap_or_default());
        let mut programmes = tous(&[FOLDERID_ProgramFilesX64, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_UserProgramFiles]);
        if !local.as_os_str().is_empty() && !programmes.iter().any(|p| p.as_os_str().eq_ignore_ascii_case(local.join("Programs"))) {
            programmes.push(local.join("Programs"));
        }
        let donnees = tous(&[FOLDERID_ProgramData, FOLDERID_RoamingAppData, FOLDERID_LocalAppData, FOLDERID_LocalAppDataLow]);
        let menus = tous(&[FOLDERID_Programs, FOLDERID_CommonPrograms]);
        let bureaux = tous(&[FOLDERID_Desktop, FOLDERID_PublicDesktop]);
        let mut personnels = tous(&[
            FOLDERID_Documents, FOLDERID_Pictures, FOLDERID_Music, FOLDERID_Videos, FOLDERID_Downloads, FOLDERID_SavedGames, FOLDERID_Desktop, FOLDERID_Favorites, FOLDERID_Contacts, FOLDERID_Links, FOLDERID_Objects3D, FOLDERID_SkyDrive, FOLDERID_Public, FOLDERID_PublicDocuments,
        ]);
        personnels.extend(std::env::vars_os().filter(|(k, _)| k.to_string_lossy().to_lowercase().starts_with("onedrive")).map(|x| PathBuf::from(x.1)));
        let mut racines = tous(&[
            FOLDERID_ProgramFilesCommonX64, FOLDERID_ProgramFilesCommonX86, FOLDERID_ProgramFilesCommon, FOLDERID_UserProgramFilesCommon, FOLDERID_UserProfiles, FOLDERID_StartMenu, FOLDERID_CommonStartMenu, FOLDERID_Startup, FOLDERID_CommonStartup, FOLDERID_AdminTools, FOLDERID_CommonAdminTools, FOLDERID_Templates,
            FOLDERID_CommonTemplates, FOLDERID_SendTo, FOLDERID_Recent, FOLDERID_QuickLaunch, FOLDERID_Fonts, FOLDERID_InternetCache, FOLDERID_Cookies, FOLDERID_History, FOLDERID_SavedSearches, FOLDERID_AppsFolder,
        ]);
        racines.extend([&profil, &windows].into_iter().chain(&programmes).chain(&donnees).chain(&menus).chain(&bureaux).chain(&personnels).cloned());
        racines.extend([local.join("Packages"), local.join("Temp"), local.join("Microsoft"), roaming.join("Microsoft"), profil.join("AppData")]);
        let mut etiquettes = vec![(roaming, "%APPDATA%".into()), (local.clone(), "%LOCALAPPDATA%".into()), (profil.clone(), "%USERPROFILE%".into())];
        etiquettes.retain(|x| !x.0.as_os_str().is_empty());
        Lieux {
            coffre: donnees.first().cloned().unwrap_or_default().join("Opti Monor - sauvegardes"),
            registre: Registre::default(),
            temporaires: vec![local.join("Temp"), windows.join("Temp"), std::env::temp_dir()],
            a_nous: std::env::current_exe().ok().and_then(|x| x.parent().map(Path::to_path_buf)).into_iter().collect(),
            nos_noms: vec!["Opti Monor".into()],
            racines: racines.into_iter().filter(|p| !p.as_os_str().is_empty()).collect(),
            windows, programmes, donnees, menus, bureaux, personnels, profil, etiquettes,
            faux: None,
        }
    }
    /// Un faux PC : rien de vrai n'y est lu ni touché. `cle` : sous « HKCU\Software\OptiMonorEssai ».
    pub fn essai(base: &Path, cle: &str) -> Lieux {
        assert!(cle.starts_with("Software\\OptiMonorEssai"), "un essai reste dans sa clé");
        let (c, u) = (base.join("C"), base.join("C\\Users\\Moi"));
        let (roaming, local) = (u.join("AppData\\Roaming"), u.join("AppData\\Local"));
        let mut l = Lieux {
            coffre: c.join("ProgramData\\Opti Monor - sauvegardes"),
            registre: Registre::sous(cle),
            windows: c.join("Windows"),
            programmes: vec![c.join("Program Files"), c.join("Program Files (x86)"), local.join("Programs")],
            donnees: vec![c.join("ProgramData"), roaming.clone(), local.clone(), u.join("AppData\\LocalLow")],
            menus: vec![roaming.join("Microsoft\\Windows\\Start Menu\\Programs"), c.join("ProgramData\\Microsoft\\Windows\\Start Menu\\Programs")],
            bureaux: vec![u.join("Desktop")],
            personnels: ["Documents", "Downloads", "Saved Games", "Desktop"].map(|n| u.join(n)).to_vec(),
            racines: vec![],
            temporaires: vec![local.join("Temp")],
            profil: u.clone(),
            a_nous: vec![c.join("Outils\\Opti Monor")],
            nos_noms: vec!["Opti Monor".into()],
            etiquettes: vec![(roaming, "%APPDATA%".into()), (local.clone(), "%LOCALAPPDATA%".into()), (u.clone(), "%USERPROFILE%".into()), (c.clone(), "C:".into())],
            faux: Some(base.into()),
        };
        let v = [&l.windows, &u].into_iter().chain(&l.programmes).chain(&l.donnees).chain(&l.menus).chain(&l.bureaux).chain(&l.personnels).cloned().chain([c.clone(), c.join("Users"), c.join("Program Files\\Common Files"), local.join("Packages"), l.menus[0].join("Startup"), u.join("AppData")]).collect();
        l.racines = v;
        l
    }
    /// Un chemin court à lire, sans le nom du compte.
    pub fn montrer(&self, p: &str) -> String {
        let mieux = self.etiquettes.iter().filter(|(r, _)| sous(Path::new(p), r)).max_by_key(|x| x.0.as_os_str().len());
        mieux.map_or(p.into(), |(r, nom)| format!("{nom}{}", &p[r.as_os_str().len()..]))
    }
}
/// `p` est ce dossier, ou dedans. Sans regarder les majuscules, et par noms entiers : « C:\Foobar » n'est pas dans « C:\Foo ».
pub fn sous(p: &Path, dossier: &Path) -> bool {
    let (p, d) = (minuscules(p), minuscules(dossier));
    !d.is_empty() && p.strip_prefix(d.as_str()).is_some_and(|r| r.is_empty() || r.starts_with('\\') || d.ends_with('\\'))
}
pub(crate) fn minuscules(p: &Path) -> String {
    let s = p.to_string_lossy().replace('/', "\\").to_lowercase();
    if s.len() > 3 { s.trim_end_matches('\\').into() } else { s }
}
/// Le même chemin, écrit d'une seule façon : sans « . », ni « \\ » en double, ni nom court (« PROGRA~1 »). Un lien n'est pas suivi.
pub(crate) fn propre(p: &Path) -> PathBuf {
    let mut p: PathBuf = p.components().filter(|c| *c != Component::CurDir).collect();
    if !p.to_string_lossy().contains('~') {
        return p;
    }
    // Windows ne sait allonger que ce qui existe : le plus long morceau encore là.
    let mut reste = vec![];
    loop {
        let mut v = vec![0u16; 4096];
        let n = unsafe { GetLongPathNameW(&HSTRING::from(p.as_os_str()), Some(&mut v)) } as usize;
        if n > 0 && n < v.len() {
            p = PathBuf::from(String::from_utf16_lossy(&v[..n]));
            break;
        }
        match (p.file_name().map(|n| n.to_os_string()), p.parent().map(Path::to_path_buf)) {
            (Some(n), Some(d)) => {
                reste.push(n);
                p = d;
            }
            _ => break,
        }
    }
    p.extend(reste.iter().rev());
    p
}
/// Toutes les façons d'écrire ce dossier : la propre, et celle où mènent ses liens. Pour savoir ce qui est à un autre programme.
pub(crate) fn net(p: &Path) -> Vec<PathBuf> {
    let p = propre(p);
    let vrai = p.ancestors().find_map(|a| Some(a.canonicalize().ok()?.join(p.strip_prefix(a).ok()?))).map(|v| propre(Path::new(v.to_string_lossy().trim_start_matches("\\\\?\\"))));
    let vrai = vrai.filter(|v| minuscules(v) != minuscules(&p));
    [p].into_iter().chain(vrai).collect()
}
/// Efface la clé d'un essai, « Software\OptiMonorEssai\… » ou « Software\OptiMonorEssai-… », et la clé commune si plus rien n'y est.
pub fn effacer_essai(cle: &str) {
    use windows::Win32::System::Registry::*;
    use windows_core::w;
    if cle.strip_prefix("Software\\OptiMonorEssai").is_some_and(|r| r.len() > 1 && r.starts_with(['\\', '-'])) {
        unsafe {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(cle));
            // Refuse toute seule s'il y a encore une clé dedans.
            let _ = RegDeleteKeyW(HKEY_CURRENT_USER, w!("Software\\OptiMonorEssai"));
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn lieux_de_ce_pc() {
        let l = Lieux::du_pc();
        assert!(l.windows.is_dir() && l.programmes.len() >= 2 && l.donnees.len() == 4 && l.menus.len() == 2 && l.racines.len() > 30);
        assert!(l.racines.iter().chain(&l.programmes).chain(&l.donnees).all(|p| p.is_absolute()), "aucun chemin vide ou relatif");
        assert!(l.montrer(&l.donnees[1].join("X").to_string_lossy()) == "%APPDATA%\\X" && l.montrer("C:\\Program Files\\X") == "C:\\Program Files\\X");
        assert!(sous(Path::new("c:\\foo\\Bar"), Path::new("C:\\Foo\\")) && !sous(Path::new("C:\\Foobar"), Path::new("C:\\Foo")) && !sous(Path::new("C:\\x"), Path::new("")));
        assert!(sous(Path::new("C:\\x"), Path::new("C:\\")));
        for p in ["C:\\Program Files\\\\Rien du tout\\x", "C:\\.\\Program Files\\.\\Rien du tout\\x\\", "C:/Program Files/Rien du tout/x"] {
            assert_eq!(propre(Path::new(p)).as_os_str(), "C:\\Program Files\\Rien du tout\\x", "{p}");
        }
    }
}
