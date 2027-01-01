//! Ce qui s'ouvre avec Windows. Rien n'est jamais supprimé : un programme se coupe exactement comme dans le Gestionnaire de Windows (`StartupApproved`), et se remet de la même façon.
//! Mêmes sources et mêmes règles que l'onglet Applications d'Opti Monor (`application/src/onglets/applis/entrees.rs`) : les deux lisent et écrivent la même chose. Les tâches planifiées et les services se règlent là-bas.
use crate::registre as reg;
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::UI::Shell::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// Le registre de la personne, de tout le PC, et des programmes 32 bits.
    CU,
    LM,
    LM32,
    /// Le dossier Démarrage de la personne, et celui de tout le PC.
    DossierCU,
    DossierLM,
    Store,
}
const TOUTES: [(Source, &str); 6] = [(Source::CU, "CU"), (Source::LM, "LM"), (Source::LM32, "LM32"), (Source::DossierCU, "DossierCU"), (Source::DossierLM, "DossierLM"), (Source::Store, "Store")];
const STORE: &str = "Software\\Classes\\Local Settings\\Software\\Microsoft\\Windows\\CurrentVersion\\AppModel\\SystemAppData";
impl Source {
    pub fn mot(self) -> &'static str {
        TOUTES[self as usize].1
    }
    pub fn de(s: &str) -> Option<Source> {
        TOUTES.iter().find(|x| x.1 == s).map(|x| x.0)
    }
    /// Vaut pour tous les comptes : il faut l'autorisation de Windows.
    pub fn admin(self) -> bool {
        matches!(self, Source::LM | Source::LM32 | Source::DossierLM)
    }
    fn racine(self) -> HKEY {
        if self.admin() { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }
    }
    fn registre(self) -> &'static str {
        if self == Source::LM32 { "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run" } else { "Software\\Microsoft\\Windows\\CurrentVersion\\Run" }
    }
    /// Là où Windows note qu'une entrée est coupée.
    fn etats(self) -> String {
        let nom = match self {
            Source::CU | Source::LM => "Run",
            Source::LM32 => "Run32",
            _ => "StartupFolder",
        };
        format!("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\{nom}")
    }
    fn dossier(self) -> Option<PathBuf> {
        let quoi = if self == Source::DossierCU { FOLDERID_Startup } else { FOLDERID_CommonStartup };
        unsafe {
            let p = SHGetKnownFolderPath(&quoi, KF_FLAG_DEFAULT, None).ok()?;
            let s = p.to_string();
            CoTaskMemFree(Some(p.0 as _));
            s.ok().map(PathBuf::from)
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Entree {
    pub source: Source,
    /// Tel que Windows le range : c'est lui qui sert à la retrouver.
    pub nom: String,
    pub commande: String,
    /// Le fichier qui s'ouvre, s'il se trouve.
    pub fichier: Option<PathBuf>,
    /// Le paquet, pour une application du Store.
    pub paquet: Option<String>,
    pub actif: bool,
    /// Décidé par une organisation : Windows ne laisse pas changer.
    pub verrou: bool,
}
/// Le programme d'une ligne de commande, guillemets ou pas.
pub fn programme(commande: &str) -> Option<PathBuf> {
    let s = etendre(commande);
    let s = s.trim_start();
    if let Some((p, _)) = s.strip_prefix('"').and_then(|r| r.split_once('"')).filter(|x| !x.0.is_empty()) {
        return Some(p.into());
    }
    let o = s.as_bytes();
    let fin = (1..o.len()).find_map(|i| {
        let e = [".exe", ".cmd", ".bat", ".com", ".vbs"].iter().find(|e| o[i..].len() >= e.len() && o[i..i + e.len()].eq_ignore_ascii_case(e.as_bytes()))?;
        o.get(i + e.len()).is_none_or(u8::is_ascii_whitespace).then_some(i + e.len())
    })?;
    Some(s[..fin].into())
}
pub fn etendre(s: &str) -> String {
    if !s.contains('%') {
        return s.into();
    }
    let mut o = vec![0u16; 8192];
    let n = unsafe { windows::Win32::System::Environment::ExpandEnvironmentStringsW(&HSTRING::from(s), Some(&mut o)) } as usize;
    if n == 0 || n > o.len() { s.into() } else { String::from_utf16_lossy(&o[..n - 1]) }
}
/// Douze octets par choix : le premier est pair quand l'entrée est active, impair quand elle est coupée.
fn approuvee(o: Option<Vec<u8>>) -> bool {
    o.is_none_or(|o| o[0] & 1 == 0)
}
/// Ce qui y était déjà compte : le premier octet garde le reste de ses drapeaux.
fn nouvel_etat(avant: Option<Vec<u8>>, actif: bool, heure: u64) -> [u8; 12] {
    let mut o = [0u8; 12];
    o[0] = avant.map_or(2, |a| a[0] & 0xfe);
    if !actif {
        o[0] |= 1;
        o[4..].copy_from_slice(&heure.to_le_bytes());
    }
    o
}
fn raccourci(f: &Path) -> Option<(PathBuf, String)> {
    unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
        l.cast::<IPersistFile>().ok()?.Load(&HSTRING::from(f), STGM_READ).ok()?;
        let (mut p, mut a) = ([0u16; 1024], [0u16; 2048]);
        l.GetPath(&mut p, std::ptr::null_mut(), 0).ok()?;
        let _ = l.GetArguments(&mut a);
        let mot = |o: &[u16]| String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(o.len())]);
        Some((PathBuf::from(mot(&p)), mot(&a))).filter(|x| !x.0.as_os_str().is_empty())
    }
}
/// Tout ce qui s'ouvre avec Windows. Une source illisible n'empêche pas de voir les autres.
pub fn lire() -> Vec<Entree> {
    let mut v = vec![];
    for s in [Source::CU, Source::LM, Source::LM32] {
        for nom in reg::noms(s.racine(), s.registre(), false).into_iter().filter(|n| !n.is_empty()) {
            let commande = reg::texte(s.racine(), s.registre(), &nom).unwrap_or_default();
            v.push(Entree { source: s, fichier: programme(&commande), paquet: None, actif: approuvee(reg::octets(s.racine(), &s.etats(), &nom)), verrou: false, commande, nom });
        }
    }
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        for s in [Source::DossierCU, Source::DossierLM] {
            for f in s.dossier().and_then(|d| std::fs::read_dir(d).ok()).into_iter().flatten().flatten() {
                let nom = f.file_name().to_string_lossy().to_string();
                if !f.path().is_file() || nom.eq_ignore_ascii_case("desktop.ini") {
                    continue;
                }
                let lien = nom.to_lowercase().ends_with(".lnk").then(|| raccourci(&f.path())).flatten();
                let (fichier, commande) = lien.map_or_else(|| (f.path(), format!("\"{}\"", f.path().display())), |(p, a)| (p.clone(), format!("\"{}\" {a}", p.display()).trim().into()));
                v.push(Entree { source: s, actif: approuvee(reg::octets(s.racine(), &s.etats(), &nom)), fichier: Some(fichier), paquet: None, verrou: false, commande, nom });
            }
        }
        if com.is_ok() {
            CoUninitialize();
        }
    }
    // Applis du Store. 0 jamais activée, 1 coupée, 2 active, 3 et 4 décidé par une organisation.
    for paquet in reg::noms(HKEY_CURRENT_USER, STORE, true) {
        for tache in reg::noms(HKEY_CURRENT_USER, &format!("{STORE}\\{paquet}"), true) {
            let cle = format!("{STORE}\\{paquet}\\{tache}");
            let Some(etat) = reg::nombre(HKEY_CURRENT_USER, &cle, "State").filter(|_| reg::nombre(HKEY_CURRENT_USER, &cle, "UserEnabledStartupOnce").is_some()) else { continue };
            v.push(Entree { source: Source::Store, nom: format!("{paquet}\\{tache}"), commande: String::new(), fichier: None, paquet: Some(paquet.clone()), actif: matches!(etat, 2 | 4), verrou: matches!(etat, 3 | 4) });
        }
    }
    v
}
/// Comme le Gestionnaire de Windows : l'entrée reste en place, seul son état change.
pub fn regler(source: Source, nom: &str, actif: bool) -> std::result::Result<(), Option<String>> {
    // L'entrée doit être là maintenant : on n'écrit pas l'état d'un inconnu.
    let e = lire().into_iter().find(|e| e.source == source && e.nom == nom && !e.verrou).ok_or(Some(crate::langue::t("Ce programme ne s'ouvre plus avec Windows : la liste est relue.").to_string()))?;
    let r = if source == Source::Store {
        let cle = format!("{STORE}\\{}", e.nom);
        let mettre = |n: &str, v: u32| reg::ecrire(HKEY_CURRENT_USER, &cle, n, REG_DWORD, &v.to_le_bytes());
        mettre("State", if actif { 2 } else { 1 }).and_then(|_| if actif { mettre("UserEnabledStartupOnce", 1) } else { Ok(()) })
    } else {
        let h = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
        let o = nouvel_etat(reg::octets(source.racine(), &source.etats(), nom), actif, (h.dwHighDateTime as u64) << 32 | h.dwLowDateTime as u64);
        reg::ecrire(source.racine(), &source.etats(), nom, REG_BINARY, &o)
    };
    // Sans texte : il faut les droits d'administrateur.
    r.map_err(|e| (e.code() != windows::Win32::Foundation::ERROR_ACCESS_DENIED.to_hresult()).then(|| e.message().trim().to_string()))
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Les mêmes octets que ceux de l'application (`applis_etats`, dans `entrees.rs`).
    #[test]
    fn comme_windows() {
        assert_eq!(nouvel_etat(None, false, 7), [3, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(nouvel_etat(Some(vec![3, 0, 0, 0, 9, 9, 9, 9, 9, 9, 9, 9]), true, 7), [2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        assert_eq!(nouvel_etat(Some(vec![6]), false, 1)[0], 7);
        assert!(approuvee(None) && approuvee(Some(vec![2])) && approuvee(Some(vec![6])) && !approuvee(Some(vec![3])) && !approuvee(Some(vec![1])));
    }
    #[test]
    fn commandes() {
        assert_eq!(programme("\"C:\\a b\\x.exe\" -s").unwrap(), Path::new("C:\\a b\\x.exe"));
        assert_eq!(programme("C:\\a b\\x.exe /q").unwrap(), Path::new("C:\\a b\\x.exe"));
        assert!(programme("").is_none());
    }
    /// Lecture seule.
    #[test]
    fn vraie_liste() {
        let v = lire();
        println!("{} entrées, {} actives", v.len(), v.iter().filter(|e| e.actif).count());
        assert!(v.iter().all(|e| !e.nom.is_empty()));
    }
    /// Écrit pour de vrai, dans une entrée à lui : sur une machine de GitHub seulement.
    #[test]
    fn aller_retour() {
        if std::env::var("GITHUB_ACTIONS").as_deref() != Ok("true") {
            return;
        }
        let nom = "Opti Monor essai";
        for (s, r) in [(Source::CU, HKEY_CURRENT_USER), (Source::LM, HKEY_LOCAL_MACHINE), (Source::LM32, HKEY_LOCAL_MACHINE)] {
            reg::ecrire_texte(r, s.registre(), nom, "\"C:\\x y\\rien.exe\" -a").unwrap();
            let voir = || lire().into_iter().find(|e| e.source == s && e.nom == nom).unwrap();
            assert!(voir().actif && voir().fichier.unwrap() == Path::new("C:\\x y\\rien.exe"));
            regler(s, nom, false).unwrap();
            assert!(!voir().actif && reg::octets(r, &s.etats(), nom).unwrap().len() == 12);
            regler(s, nom, true).unwrap();
            assert!(voir().actif);
            reg::effacer(r, s.registre(), nom).unwrap();
            reg::effacer(r, &s.etats(), nom).unwrap();
            assert!(regler(s, nom, false).is_err() && reg::octets(r, &s.etats(), nom).is_none(), "rien n'est écrit pour un inconnu");
        }
    }
}
