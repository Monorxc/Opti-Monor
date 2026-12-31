//! Les programmes que la personne a épinglés chez Windows : à sa barre et à son menu Démarrer, dans son ordre, avec les icônes qu'elle a choisies.
//! Rien n'est écrit chez Windows. Lu dans l'aide : la barre ne garde que la liste.
use crate::fenetres::{epingle, prendre, raccourci, Epingle};
use crate::{interface, lieux};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::{CoCreateInstance, IPersistFile, CLSCTX_INPROC_SERVER, STGM_READ};
use windows::Win32::System::Environment::ExpandEnvironmentStringsW;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;
use windows::Win32::UI::Shell::Common::ITEMIDLIST;
use windows::Win32::UI::Shell::*;

/// « %WINDIR%\\… » en entier.
fn developper(t: &str) -> String {
    let mut o = [0u16; 1024];
    let n = unsafe { ExpandEnvironmentStringsW(&HSTRING::from(t), Some(&mut o)) } as usize;
    if n == 0 || n > o.len() { t.to_string() } else { String::from_utf16_lossy(&o[..n - 1]) }
}

// ------------------------------------------------------- La barre de Windows ------

/// Ceux de la barre de Windows. Son ordre et ses applications du Store sont dans le registre, sous une forme que Microsoft ne décrit pas :
/// au moindre doute, on en reste aux raccourcis de son dossier, par ordre alphabétique.
pub fn de_la_barre() -> Vec<Epingle> {
    let v: Vec<Epingle> = favoris().and_then(|f| elements(&f).map(|e| e.iter().filter_map(|p| unsafe { element(p) }).collect())).unwrap_or_default();
    if v.is_empty() { du_dossier().iter().filter_map(|p| raccourci(p)).collect() } else { v }
}
fn du_dossier() -> Vec<PathBuf> {
    let Some(d) = std::env::var_os("APPDATA") else { return vec![] };
    let d = PathBuf::from(d).join("Microsoft\\Internet Explorer\\Quick Launch\\User Pinned\\TaskBar");
    let mut l: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().map(|e| e.path()).filter(|p| est_un_raccourci(p)).collect();
    l.sort();
    l
}
fn est_un_raccourci(p: &Path) -> bool {
    p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk"))
}
fn favoris() -> Option<Vec<u8>> {
    let (cle, nom) = (w!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Taskband"), w!("Favorites"));
    let mut n = 0;
    unsafe { RegGetValueW(HKEY_CURRENT_USER, cle, nom, RRF_RT_REG_BINARY, None, None, Some(&mut n)) }.ok().ok()?;
    let mut v = vec![0u8; n as usize];
    unsafe { RegGetValueW(HKEY_CURRENT_USER, cle, nom, RRF_RT_REG_BINARY, None, Some(v.as_mut_ptr() as _), Some(&mut n)) }.ok().ok()?;
    v.truncate(n as usize);
    Some(v)
}
/// Un zéro, une taille, puis un élément au format de Windows (des morceaux qui commencent par leur taille, et un zéro). 255 à la fin.
/// Rien si un seul octet n'est pas à sa place : un élément faux ne doit jamais être donné à Windows.
fn elements(f: &[u8]) -> Option<Vec<&[u8]>> {
    let (mut v, mut n) = (vec![], 0);
    loop {
        match f.get(n)? {
            0xff => return (n + 1 == f.len()).then_some(v),
            0 => {}
            _ => return None,
        }
        let taille = u32::from_le_bytes(f.get(n + 1..n + 5)?.try_into().ok()?) as usize;
        let e = f.get(n + 5..(n + 5).checked_add(taille)?)?;
        let mut ici = 0;
        loop {
            match u16::from_le_bytes(e.get(ici..ici + 2)?.try_into().ok()?) as usize {
                0 => break,
                1 | 2 => return None,
                m => ici += m,
            }
        }
        if ici + 2 != taille {
            return None;
        }
        v.push(e);
        n += 5 + taille;
    }
}
unsafe fn element(p: &[u8]) -> Option<Epingle> {
    // Aligné comme Windows l'attend.
    let mut a = vec![0u32; p.len().div_ceil(4)];
    std::ptr::copy_nonoverlapping(p.as_ptr(), a.as_mut_ptr() as *mut u8, p.len());
    let i: IShellItem2 = SHCreateItemFromIDList(a.as_ptr() as *const ITEMIDLIST).ok()?;
    let fichier = i.GetDisplayName(SIGDN_FILESYSPATH).ok().and_then(|t| prendre(t)).map(PathBuf::from);
    match fichier {
        Some(f) if est_un_raccourci(&f) => raccourci(&f),
        Some(f) if f.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe")) => Some(epingle(&f.to_string_lossy())),
        _ => i.GetString(&PKEY_AppUserModel_ID).ok().and_then(|t| prendre(t)).filter(|t| !t.is_empty()).map(|id| epingle(&id)),
    }
}

// ----------------------------------------------------------- L'icône choisie ------

/// Le raccourci épinglé de ce programme, si la personne lui a donné une autre icône que celle du programme.
pub fn image_choisie(cle: &str, chemin: &str) -> Option<String> {
    du_dossier().into_iter().find_map(|p| {
        let e = raccourci(&p).filter(|e| e.cle.eq_ignore_ascii_case(cle) || !chemin.is_empty() && e.chemin.eq_ignore_ascii_case(chemin))?;
        let icone = unsafe { icone_du_raccourci(&p) }?;
        (!icone.eq_ignore_ascii_case(&e.chemin)).then(|| p.to_string_lossy().into_owned())
    })
}
unsafe fn icone_du_raccourci(p: &Path) -> Option<String> {
    let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
    l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(p.as_os_str()), STGM_READ).ok()?;
    let (mut t, mut n) = ([0u16; 1024], 0);
    l.GetIconLocation(&mut t, &mut n).ok()?;
    let f = developper(&String::from_utf16_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(0)]));
    // Une autre image du même programme est aussi un choix.
    (!f.is_empty()).then(|| if n == 0 { f } else { format!("{f},{n}") })
}

// --------------------------------------------------------- Le menu Démarrer ------

/// Ceux du menu Démarrer, dans l'ordre : Windows sait les écrire dans un fichier (`Export-StartLayout`). La dernière liste lue sert quand il ne peut pas,
/// et tant qu'elle a moins d'un jour.
pub fn du_menu() -> Vec<Epingle> {
    let la = lieux::donnees().join("menu-epingles.tsv");
    let recente = std::fs::metadata(&la).and_then(|m| m.modified()).is_ok_and(|m| m.elapsed().is_ok_and(|e| e.as_secs() < 86400));
    if !recente && interface::explorateur_la() {
        if let Some(v) = demander_a_windows().filter(|v| !v.is_empty()) {
            let _ = std::fs::write(&la, v.iter().map(ligne).collect::<String>());
            return v;
        }
    }
    std::fs::read_to_string(&la).map(|t| t.lines().filter_map(de_la_ligne).collect()).unwrap_or_default()
}
pub fn ligne(e: &Epingle) -> String {
    format!("{}\t{}\t{}\n", e.cle, e.chemin, e.lancer)
}
pub fn de_la_ligne(l: &str) -> Option<Epingle> {
    let mut c = l.split('\t').map(str::to_string);
    Some(Epingle { cle: c.next()?, chemin: c.next()?, lancer: c.next()? })
}
fn demander_a_windows() -> Option<Vec<Epingle>> {
    let f = std::env::temp_dir().join(format!("opti-menu-{}.json", std::process::id()));
    let ps = PathBuf::from(std::env::var_os("SystemRoot")?).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe");
    let commande = format!("Export-StartLayout -Path '{}'", f.to_string_lossy().replace('\'', "''"));
    let r = std::process::Command::new(ps).args(["-NoProfile", "-NonInteractive", "-Command", &commande]).creation_flags(CREATE_NO_WINDOW.0).status();
    let t = std::fs::read(&f).ok();
    let _ = std::fs::remove_file(&f);
    r.ok().filter(|r| r.success())?;
    let t = String::from_utf8_lossy(&t?).into_owned();
    Some(choses(t.trim_start_matches('\u{feff}')).into_iter().filter_map(|(quoi, v)| chose(&quoi, &v)).collect())
}
fn chose(quoi: &str, v: &str) -> Option<Epingle> {
    match quoi {
        "desktopAppLink" => raccourci(Path::new(&developper(v))),
        // « {dossier connu}\Programme.exe » ou une identité : le menu Démarrer sait ouvrir les deux.
        "desktopAppId" | "packagedAppId" => Some(epingle(v)),
        _ => None,
    }
}
/// Les paires « nom : texte » de la liste, dans l'ordre du fichier. Le reste du fichier ne sert pas.
fn choses(t: &str) -> Vec<(String, String)> {
    let Some(n) = t.find("\"pinnedList\"") else { return vec![] };
    let (mut v, mut nom, mut suite) = (vec![], None::<String>, t[n + 12..].chars().peekable());
    let mut fond = 0;
    while let Some(c) = suite.next() {
        match c {
            '[' | '{' => fond += 1,
            ']' | '}' => {
                fond -= 1;
                nom = None;
                if fond <= 0 {
                    break;
                }
            }
            ',' => nom = None,
            '"' => {
                let mut s = String::new();
                while let Some(c) = suite.next().filter(|c| *c != '"') {
                    match (c, if c == '\\' { suite.next() } else { None }) {
                        ('\\', Some('u')) => {
                            let code: String = (0..4).filter_map(|_| suite.next()).collect();
                            s.push(u32::from_str_radix(&code, 16).ok().and_then(char::from_u32).unwrap_or('\u{fffd}'));
                        }
                        ('\\', Some(e)) => s.push(match e { 'n' => '\n', 't' => '\t', 'r' => '\r', e => e }),
                        (c, _) => s.push(c),
                    }
                }
                while suite.next_if(|c| c.is_whitespace()).is_some() {}
                if suite.peek() == Some(&':') {
                    nom = Some(s);
                } else if let Some(n) = nom.take() {
                    v.push((n, s));
                }
            }
            _ => {}
        }
    }
    v
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn la_liste_de_la_barre() {
        let e = |v: &[&[u8]]| {
            let corps: Vec<u8> = v.iter().flat_map(|m| [&((m.len() + 2) as u16).to_le_bytes()[..], m].concat()).chain([0, 0]).collect();
            [&[0u8][..], &(corps.len() as u32).to_le_bytes(), &corps].concat()
        };
        let (a, b) = (e(&[b"racine", b"Brave.lnk"]), e(&[b"boutique"]));
        let tout = [&a[..], &b, &[0xff]].concat();
        let v = elements(&tout).unwrap();
        assert_eq!((v.len(), v[0], v[1]), (2, &a[5..], &b[5..]));
        assert_eq!(elements(&[0xff]), Some(vec![]));
        // Tout ce qui n'est pas exactement ça est refusé.
        for n in 0..tout.len() {
            assert_eq!(elements(&tout[..n]), None, "coupée à {n}");
        }
        assert_eq!(elements(&[&tout[..], &[0]].concat()), None);
        assert_eq!(elements(&[&[0, 4, 0, 0, 0][..], &[1, 0, 0, 0], &[0xff]].concat()), None, "un morceau plus petit que sa taille");
        assert_eq!(elements(&[0, 0xff, 0xff, 0xff, 0xff, 1]), None);
    }
    #[test]
    fn la_liste_du_menu() {
        let t = r#"{ "applyOnce": true, "pinnedList": [ {"desktopAppId":"MSEdge"}, {"packagedAppId" : "Microsoft.WindowsStore_8wekyb3d8bbwe!App"},
            {"desktopAppLink":"%ALLUSERSPROFILE%\\Microsoft\\\u00e9t\u00e9.lnk"}, {"secondaryTile":{"tileId":"x","arguments":"a,\"b\""}} ], "autre":"rien" }"#;
        let v = choses(t);
        let p = |a: &str, b: &str| (a.to_string(), b.to_string());
        assert_eq!(v[..3], [p("desktopAppId", "MSEdge"), p("packagedAppId", "Microsoft.WindowsStore_8wekyb3d8bbwe!App"), p("desktopAppLink", "%ALLUSERSPROFILE%\\Microsoft\\été.lnk")]);
        assert!(v.iter().all(|x| x.0 != "autre"));
        assert_eq!(v[3..].iter().filter_map(|(a, b)| chose(a, b)).count(), 0, "un site épinglé n'est pas un programme");
        assert!(choses("").is_empty() && choses("{\"pinnedList\":[").is_empty());
        let e = Epingle { cle: "A!b".into(), chemin: String::new(), lancer: "shell:AppsFolder\\A!b".into() };
        assert_eq!(de_la_ligne(ligne(&e).trim_end()), Some(e));
    }
    #[test]
    fn celles_de_ce_pc() {
        unsafe { let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED); }
        for e in de_la_barre() {
            assert!(!e.cle.is_empty() && !e.lancer.is_empty(), "{e:?}");
        }
    }
}
