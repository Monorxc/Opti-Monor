//! Ce qu'on n'arrête jamais, et ce qu'on n'arrête pas sans demander.
use crate::langue::mot;
use std::path::Path;
use windows::core::BOOL;
use windows::Win32::Foundation::{FALSE, HANDLE};
use windows::Win32::System::Threading::IsProcessCritical;

/// Sans eux, Windows s'arrête ou ferme la session.
const VITAUX: [&str; 13] = ["system", "registry", "secure system", "memory compression", "memcompression", "idle", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "lsass.exe", "lsaiso.exe"];

pub fn dossier_de_windows() -> String {
    std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase()
}
/// Un faux « csrss.exe », rangé ailleurs que chez Windows, reste arrêtable. Dans le doute (chemin illisible), il est vital.
pub fn est_vital(pid: u32, nom: &str, chemin: Option<&Path>) -> bool {
    if pid <= 4 {
        return true;
    }
    let n = nom.to_lowercase();
    VITAUX.contains(&n.as_str()) && chemin.is_none_or(|c| {
        let c = c.to_string_lossy().to_lowercase();
        c.starts_with(&format!("{}\\system32\\", dossier_de_windows())) || !c.contains('\\')
    })
}
/// Windows l'a marqué lui-même : son arrêt donnerait un écran bleu.
pub fn marque(h: HANDLE) -> bool {
    let mut oui: BOOL = FALSE;
    unsafe { IsProcessCritical(h, &mut oui) }.is_ok() && oui.as_bool()
}
/// La même question pour toute une ligne : le premier de ses programmes qui en demande une.
pub fn sensible_d_un<'a>(membres: impl IntoIterator<Item = (&'a str, Option<&'a Path>)>, moi: bool) -> Option<&'static str> {
    if moi {
        return sensible("", None, true);
    }
    membres.into_iter().find_map(|(nom, chemin)| sensible(nom, chemin, false))
}
/// Ce qui se passerait si on l'arrêtait. `None` : rien de spécial.
pub fn sensible(nom: &str, chemin: Option<&Path>, moi: bool) -> Option<&'static str> {
    if moi {
        return Some(mot("C'est ce gestionnaire : il se fermera."));
    }
    let n = nom.to_lowercase();
    let c = chemin.map(|c| c.to_string_lossy().to_lowercase()).unwrap_or_default();
    let de_windows = c.is_empty() || c.starts_with(&format!("{}\\", dossier_de_windows()));
    // Les nôtres se reconnaissent à leur dossier.
    let a_nous = |x: &str| n == x && ["\\lanceur\\", "opti monor"].iter().any(|d| c.contains(d));
    Some(match n.as_str() {
        _ if a_nous("barre.exe") => mot("C'est la barre des tâches d'Opti Monor. Celle de Windows doit revenir, mais tu peux rester un moment sans barre."),
        _ if a_nous("batteries.exe") => mot("Ce sont les logos d'Opti Monor, à côté de l'horloge. La taille de ta barre des tâches peut changer avec eux."),
        "explorer.exe" if de_windows => mot("C'est le bureau, la barre des tâches et tes dossiers ouverts. Pour le remettre d'aplomb, choisis plutôt « Redémarrer l'Explorateur »."),
        "dwm.exe" if de_windows => mot("Il dessine tout ce que tu vois. L'écran deviendra noir un instant, et des programmes peuvent se fermer."),
        "sihost.exe" | "ctfmon.exe" | "taskhostw.exe" | "fontdrvhost.exe" if de_windows => mot("Il fait partie de l'interface de Windows : le menu Démarrer, le clavier ou les réglages peuvent ne plus répondre."),
        "svchost.exe" if de_windows => mot("Il fait tourner des services de Windows : le son, le réseau ou autre chose peut s'arrêter jusqu'au prochain démarrage."),
        "audiodg.exe" if de_windows => mot("Il s'occupe du son. Il revient tout seul, mais les programmes ouverts peuvent rester muets."),
        "logonui.exe" | "userinit.exe" | "spoolsv.exe" | "wudfhost.exe" | "dashost.exe" if de_windows => mot("Il fait partie de Windows : ce qu'il gère s'arrêtera avec lui."),
        "msmpeng.exe" | "nissrv.exe" | "securityhealthservice.exe" | "mpdefendercoreservice.exe" => mot("Il fait partie de la protection de Windows."),
        _ => return None,
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn jamais_arretables() {
        let w = dossier_de_windows();
        let s = |n: &str| Path::new(&format!("{w}\\System32\\{n}")).to_path_buf();
        for n in ["csrss.exe", "WinInit.exe", "winlogon.exe", "services.exe", "smss.exe", "lsass.exe"] {
            assert!(est_vital(900, n, Some(&s(n))) && est_vital(900, n, None), "{n}");
        }
        assert!(est_vital(4, "System", None) && est_vital(0, "", None) && est_vital(120, "Registry", Some(Path::new("Registry"))));
        assert!(!est_vital(900, "csrss.exe", Some(Path::new("C:\\Users\\x\\csrss.exe"))), "un faux ne se protège pas en prenant ce nom");
        assert!(!est_vital(900, "notepad.exe", Some(&s("notepad.exe"))) && !est_vital(900, "svchost.exe", Some(&s("svchost.exe"))));
    }
    #[test]
    fn toute_la_ligne() {
        let b = Path::new("D:\\Opti Monor\\Application\\Lanceur\\Barre.exe");
        let v = || [("notepad.exe", None), ("Barre.exe", Some(b))];
        assert_eq!(sensible_d_un(v(), false), sensible("Barre.exe", Some(b), false));
        assert!(sensible_d_un(v(), false).is_some() && sensible_d_un([("notepad.exe", None)], false).is_none());
        assert_eq!(sensible_d_un(v(), true), sensible("", None, true));
    }
    #[test]
    fn demandes() {
        assert!(sensible("Barre.exe", Some(Path::new("D:\\Jeux\\Opti Monor\\Application\\Lanceur\\Barre.exe")), false).is_some());
        assert!(sensible("Barre.exe", Some(Path::new("D:\\Autre\\Barre.exe")), false).is_none());
        assert!(sensible("explorer.exe", None, false).is_some() && sensible("notepad.exe", None, false).is_none() && sensible("x.exe", None, true).is_some());
    }
}
