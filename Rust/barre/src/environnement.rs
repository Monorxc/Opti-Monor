//! Les variables d'environnement (PATH…) changées pendant que la barre tient la place de l'Explorateur.
//!
//! Un installateur qui ajoute son dossier au PATH l'annonce à toutes les fenêtres ; l'Explorateur relit alors les siennes, et les programmes
//! ouverts ensuite en héritent. Sans lui, ils gardaient celles du matin : « commande introuvable » jusqu'au prochain redémarrage.
use std::collections::HashSet;
use std::sync::Mutex;
use windows::Win32::Foundation::LPARAM;
use windows::Win32::System::Registry::{RegCloseKey, RegEnumValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ};
use windows::core::*;

/// Les noms écrits dans Windows à la dernière lecture : un nom qui n'y est plus a été retiré.
static CONNUS: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn noms() -> HashSet<String> {
    let mut v = HashSet::new();
    for (racine, cle) in [(HKEY_CURRENT_USER, w!("Environment")), (HKEY_CURRENT_USER, w!("Volatile Environment")), (HKEY_LOCAL_MACHINE, w!("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment"))] {
        unsafe {
            let mut k = HKEY::default();
            if RegOpenKeyExW(racine, cle, None, KEY_READ, &mut k).is_err() {
                continue;
            }
            for n in 0.. {
                let (mut nom, mut l) = ([0u16; 256], 256u32);
                if RegEnumValueW(k, n, Some(PWSTR(nom.as_mut_ptr())), &mut l, None, None, None, None).is_err() {
                    break;
                }
                v.insert(String::from_utf16_lossy(&nom[..l as usize]).to_uppercase());
            }
            let _ = RegCloseKey(k);
        }
    }
    v
}
/// À l'ouverture : de quoi reconnaître plus tard une variable retirée.
pub fn suivre() {
    *CONNUS.lock().unwrap_or_else(|e| e.into_inner()) = Some(noms());
}
/// `WM_SETTINGCHANGE` : parle-t-il de l'environnement ? Alors les nôtres sont remises à jour, et ce que nous ouvrirons ensuite en hérite.
pub fn change(l: LPARAM) {
    if l.0 == 0 || !unsafe { PCWSTR(l.0 as *const u16).to_string() }.is_ok_and(|t| t == "Environment") {
        return;
    }
    let _ = std::thread::Builder::new().stack_size(256 << 10).spawn(|| {
        let Some(neuf) = crate::interface::environnement() else { return };
        let mut connus = CONNUS.lock().unwrap_or_else(|e| e.into_inner());
        let ecrits = noms();
        for (n, v) in a_poser(&neuf, |n| std::env::var(n).ok()) {
            std::env::set_var(n, v);
        }
        for n in connus.iter().flatten().filter(|n| !ecrits.contains(*n) && !neuf.iter().any(|x| x.0.eq_ignore_ascii_case(n))) {
            std::env::remove_var(n);
        }
        *connus = Some(ecrits);
    });
}
/// Seulement ce qui diffère : le reste n'est pas touché pendant qu'un autre fil le lit.
fn a_poser(neuf: &[(String, String)], la: impl Fn(&str) -> Option<String>) -> Vec<(&str, &str)> {
    neuf.iter().filter(|(n, v)| la(n).as_deref() != Some(v)).map(|(n, v)| (n.as_str(), v.as_str())).collect()
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn seulement_ce_qui_change() {
        let neuf = [("PATH".to_string(), "C:\\a;C:\\b".to_string()), ("TEMP".into(), "C:\\t".into())];
        let la = |n: &str| Some(if n == "PATH" { "C:\\a" } else { "C:\\t" }.to_string());
        assert_eq!(a_poser(&neuf, la), vec![("PATH", "C:\\a;C:\\b")]);
    }
    #[test]
    fn celles_de_ce_pc_se_lisent() {
        assert!(noms().contains("PATH"));
    }
}
