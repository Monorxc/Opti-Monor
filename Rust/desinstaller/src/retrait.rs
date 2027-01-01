//! Lancer le vrai désinstallateur, visible, et attendre sa fin. Aucun mot « silencieux » n'est ajouté : la personne voit ce que le programme demande.
use crate::processus::{self, Famille};
use crate::programmes::{Moyen, Programme};
use crate::{boutique, dire, Lieux};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Threading::{GetExitCodeProcess, GetProcessId};
use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SEE_MASK_NO_CONSOLE, SHELLEXECUTEINFOW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows_core::{HSTRING, PCWSTR};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fin {
    /// Windows ne le connaît plus.
    Parti,
    /// Parti, mais un redémarrage finira le travail.
    Redemarrer,
    /// Son désinstallateur est fermé, et il est toujours là : annulé, ou raté.
    Encore,
    /// La personne n'a pas voulu attendre.
    Arrete,
}
/// Toujours dans la liste de Windows ?
pub fn present(p: &Programme, l: &Lieux) -> bool {
    match &p.moyen {
        Moyen::Boutique(c) => boutique::presente(c),
        // La clé vide que laissent certains désinstallateurs ne compte pas. Une clé illisible, si : dans le doute, il est là.
        _ => l.registre.essayer(&p.cle).map_or(true, |k| k.is_some_and(|k| !k.texte("DisplayName").is_empty())),
    }
}
/// Ce qui sera lancé : le programme, et ses mots.
pub fn commande(p: &Programme, l: &Lieux) -> Option<(PathBuf, String)> {
    match &p.moyen {
        Moyen::Programme(f, a) | Moyen::Lanceur(f, a) => Some((f.clone(), a.clone())),
        Moyen::Msi(n) => Some((l.windows.join("System32\\msiexec.exe"), format!("/x {n}"))),
        _ => None,
    }
}
/// `suite` reçoit ce qu'on attend : le nom d'un programme encore ouvert. `arret` : ne plus attendre ; rien n'est fermé.
pub fn lancer(p: &Programme, l: &Lieux, fenetre: isize, arret: &AtomicBool, suite: &mut dyn FnMut(&str)) -> Result<Fin, String> {
    if crate::refus::programme(p, l).is_some() {
        return Err("refusé".into());
    }
    if let Moyen::Boutique(c) = &p.moyen {
        boutique::retirer(c)?;
        return Ok(if present(p, l) { Fin::Encore } else { Fin::Parti });
    }
    let (f, a) = commande(p, l).filter(|c| crate::programmes::la(&c.0)).ok_or("son désinstallateur n'est plus là")?;
    let code = suivre(&f, &a, &l.windows.join("System32"), fenetre, arret, suite)?;
    let lanceur = matches!(p.moyen, Moyen::Lanceur(..));
    // Un lanceur reste ouvert et travaille à son rythme : on regarde la liste de Windows. Les autres : quelques secondes de grâce.
    let limite = Instant::now() + Duration::from_secs(if lanceur { 3600 } else { 4 });
    while present(p, l) && Instant::now() < limite && !matches!(code, Some(1602)) {
        if arret.load(Ordering::Relaxed) {
            return Ok(Fin::Arrete);
        }
        if lanceur {
            suite(&f.file_stem().unwrap_or_default().to_string_lossy());
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if present(p, l) {
        return Ok(if arret.load(Ordering::Relaxed) { Fin::Arrete } else { Fin::Encore });
    }
    Ok(if matches!(code, Some(3010 | 1641)) { Fin::Redemarrer } else { Fin::Parti })
}
/// Lance `f` et attend la fin de tous ceux qu'il ouvre. Rend le code du premier, s'il est connu.
fn suivre(f: &Path, mots: &str, ici: &Path, fenetre: isize, arret: &AtomicBool, suite: &mut dyn FnMut(&str)) -> Result<Option<u32>, String> {
    let (hf, hm, hi) = (HSTRING::from(f.as_os_str()), HSTRING::from(mots), HSTRING::from(ici.as_os_str()));
    let mut s = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_NO_CONSOLE,
        hwnd: HWND(fenetre as _),
        lpFile: PCWSTR(hf.as_ptr()),
        lpParameters: PCWSTR(hm.as_ptr()),
        // Pas dans son dossier : il ne pourrait plus se supprimer lui-même.
        lpDirectory: PCWSTR(hi.as_ptr()),
        nShow: SW_SHOWNORMAL.0,
        ..Default::default()
    };
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        // S'il lui faut des droits, c'est Windows qui les demande, au nom de ce programme-là.
        ShellExecuteExW(&mut s).map_err(|e| if e.code().0 as u32 == 0x800704C7 { "l'autorisation de Windows a été refusée".into() } else { dire(e) })?;
        if s.hProcess.is_invalid() {
            return Ok(None);
        }
        let numero = GetProcessId(s.hProcess);
        // Tant que `hProcess` est ouvert, son numéro n'est donné à personne d'autre. Déjà fini : ses enfants sont plus jeunes que maintenant moins un peu.
        let lire = || {
            // Une liste illisible une fois n'est pas la fin du désinstallateur : on redemande. S'il le faut, la liste de Windows dira s'il est encore là.
            (0..20).find_map(|_| processus::lire().map_err(|_| std::thread::sleep(Duration::from_millis(50))).ok()).unwrap_or_default()
        };
        let tous = lire();
        let debut = tous.iter().find(|x| x.numero == numero).map_or(0, |x| x.debut);
        let mut famille = Famille::de(numero, debut);
        let mut tous = Some(tous);
        loop {
            let encore = famille.suivre(&tous.take().unwrap_or_else(lire));
            let Some(p) = encore.last() else { break };
            suite(&p.nom);
            if arret.load(Ordering::Relaxed) {
                break;
            }
            std::thread::sleep(Duration::from_millis(60));
        }
        let mut code = 0;
        let r = GetExitCodeProcess(s.hProcess, &mut code).is_ok().then_some(code).filter(|c| *c != 259);
        let _ = CloseHandle(s.hProcess);
        Ok(r)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn commandes() {
        let l = Lieux::du_pc();
        let c = |moyen| commande(&Programme { moyen, ..Default::default() }, &l);
        assert_eq!(c(Moyen::Msi("{X}".into())), Some((l.windows.join("System32\\msiexec.exe"), "/x {X}".into())));
        assert_eq!((c(Moyen::Aucun), c(Moyen::Perdu("C:\\x".into())), c(Moyen::Boutique("x".into()))), (None, None, None));
    }
    #[test]
    fn refuse_de_lancer() {
        let l = Lieux::du_pc();
        let non = AtomicBool::new(false);
        let f = l.windows.join("System32\\rien-du-tout.exe");
        for p in [Programme { nom: "Opti Monor".into(), ..Default::default() }, Programme { garde: true, ..Default::default() }, Programme { nom: "Truc".into(), moyen: Moyen::Programme(f, "".into()), ..Default::default() }] {
            assert!(lancer(&p, &l, 0, &non, &mut |_| panic!()).is_err());
        }
    }
}
