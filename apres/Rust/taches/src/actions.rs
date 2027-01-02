//! Ce qui se fait à un programme : le fermer, l'arrêter, changer sa priorité. Tout passe par `ouvrir`, qui vérifie que c'est bien lui et que Windows n'en meurt pas.
use crate::langue::{t, tf};
use crate::releve::{chemin_de, Cle, Proc};
use crate::vital;
use std::collections::HashSet;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, PartialEq)]
pub enum Refus {
    Vital,
    /// Il n'est plus là : rien à faire.
    Parti,
    /// Il faut les droits d'administrateur.
    Droits,
    /// Même un administrateur n'y arrive pas : protégé par Windows, un antivirus ou un anti-triche.
    Protege,
    Autre(String),
}
impl Refus {
    pub fn dire(&self, nom: &str) -> String {
        match self {
            Refus::Vital => tf("Windows s'arrêterait avec « %1 » : il ne se ferme pas d'ici.", &[&nom]),
            Refus::Parti => tf("« %1 » était déjà fermé.", &[&nom]),
            Refus::Droits => tf("Il faut les droits d'administrateur pour « %1 ».", &[&nom]),
            Refus::Protege => tf("Windows protège « %1 » : même un administrateur ne peut pas y toucher.", &[&nom]),
            Refus::Autre(s) => s.clone(),
        }
    }
}
pub type Fait<T = ()> = std::result::Result<T, Refus>;

pub struct Prise(pub HANDLE);
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = unsafe { CloseHandle(self.0) };
    }
}
fn traduire(e: Error) -> Refus {
    if e.code() == ERROR_ACCESS_DENIED.to_hresult() {
        return if crate::droits::admin() { Refus::Protege } else { Refus::Droits };
    }
    if e.code() == ERROR_INVALID_PARAMETER.to_hresult() {
        return Refus::Parti;
    }
    Refus::Autre(e.message().trim().into())
}
fn cree(h: HANDLE) -> Option<i64> {
    let (mut c, mut f, mut n, mut u) = Default::default();
    unsafe { GetProcessTimes(h, &mut c, &mut f, &mut n, &mut u) }.ok()?;
    Some((c.dwHighDateTime as i64) << 32 | c.dwLowDateTime as i64)
}
/// Ce programme, et pas un autre qui aurait repris son numéro. `toucher` : pour le changer, et alors jamais un vital.
fn ouvrir(c: Cle, droits: PROCESS_ACCESS_RIGHTS, toucher: bool) -> Fait<Prise> {
    if toucher && c.pid <= 4 {
        return Err(Refus::Vital);
    }
    let lu = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, c.pid) }.map(Prise).map_err(traduire)?;
    if cree(lu.0) != Some(c.cree) {
        return Err(Refus::Parti);
    }
    if toucher {
        let chemin = chemin_de(lu.0);
        let nom = chemin.as_ref().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        if vital::marque(lu.0) || vital::est_vital(c.pid, &nom, chemin.as_deref()) {
            return Err(Refus::Vital);
        }
        // Dans les essais, seuls les programmes du dossier d'essai peuvent être touchés.
        #[cfg(feature = "scenario")]
        if !crate::scenario::permis(chemin.as_deref()) {
            return Err(Refus::Autre(format!("essai : « {nom} » n'est pas touché")));
        }
    }
    let p = unsafe { OpenProcess(droits | PROCESS_QUERY_LIMITED_INFORMATION, false, c.pid) }.map(Prise).map_err(traduire)?;
    // Le numéro n'a pas changé de mains entre les deux.
    if cree(p.0) == Some(c.cree) { Ok(p) } else { Err(Refus::Parti) }
}
/// Demande poliment, comme la croix de ses fenêtres : il peut enregistrer, ou poser une question. Rend combien de fenêtres ont reçu la demande.
pub fn fermer(cles: &[(Cle, String)], fenetres: &[isize]) -> Fait<usize> {
    let (mut n, mut raison) = (0, None);
    for f in fenetres.iter().map(|f| HWND(*f as _)) {
        let (mut pid, mut classe) = (0, [0u16; 32]);
        unsafe {
            GetWindowThreadProcessId(f, Some(&mut pid));
            let l = GetClassNameW(f, &mut classe).max(0) as usize;
            // Le cadre d'une application du Store est à Windows : il ferme ce qu'il contient.
            let cadre = String::from_utf16_lossy(&classe[..l]) == "ApplicationFrameWindow";
            // Une fenêtre qui n'est plus à lui n'est pas touchée.
            let Some(c) = cles.iter().find(|c| c.0.pid == pid).or(cles.first().filter(|_| cadre)) else { continue };
            if let Err(r) = ouvrir(c.0, PROCESS_QUERY_LIMITED_INFORMATION, true) {
                raison = Some(r);
                continue;
            }
            match PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)) {
                Ok(()) => n += 1,
                Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => raison = Some(Refus::Droits),
                Err(_) => {}
            }
        }
    }
    match raison {
        Some(r) if n == 0 => Err(r),
        _ => Ok(n),
    }
}
/// De force : ce qui n'est pas enregistré est perdu.
pub fn arreter(c: Cle) -> Fait {
    if c.pid == std::process::id() {
        return Err(Refus::Autre(t("Ce gestionnaire ne s'arrête pas lui-même.").into()));
    }
    let p = ouvrir(c, PROCESS_TERMINATE | PROCESS_SYNCHRONIZE, true)?;
    unsafe {
        TerminateProcess(p.0, 1).map_err(traduire)?;
        WaitForSingleObject(p.0, 3000);
    }
    Ok(())
}
#[cfg(test)]
pub fn est_la(c: Cle) -> bool {
    ouvrir(c, PROCESS_SYNCHRONIZE, false).is_ok_and(|p| unsafe { WaitForSingleObject(p.0, 0) } == WAIT_TIMEOUT)
}

/// Lui, puis tout ce qu'il a lancé. Un numéro repris par un autre ne compte pas : un enfant naît après son père.
pub fn arbre(procs: &[Proc], racine: Cle) -> Vec<usize> {
    let Some(r) = procs.iter().position(|p| p.cle == racine) else { return vec![] };
    let (mut v, mut vus, mut i) = (vec![r], HashSet::from([r]), 0);
    while i < v.len() {
        let p = &procs[v[i]];
        for (n, e) in procs.iter().enumerate() {
            if e.pere == p.cle.pid && e.cle.cree >= p.cle.cree && e.cle != p.cle && vus.insert(n) {
                v.push(n);
            }
        }
        i += 1;
    }
    v
}
/// Ce gestionnaire, et les autres exemplaires qu'il a lancés pour lui (ouvrir un dossier, faire un changement avec les droits) : « Arrêter » ne les vise jamais.
pub fn epargnes(procs: &[Proc], moi: u32) -> HashSet<usize> {
    let Some(m) = procs.iter().find(|p| p.cle.pid == moi) else { return Default::default() };
    let pareil = |p: &Proc| p.cle.pid == moi || matches!((&p.chemin, &m.chemin), (Some(a), Some(b)) if a.as_os_str().eq_ignore_ascii_case(b.as_os_str()));
    arbre(procs, m.cle).into_iter().filter(|n| pareil(&procs[*n])).collect()
}
/// Ceux que ces programmes ont lancés, et qui ne sont pas encore dans la liste. Eux-mêmes sont peut-être déjà fermés.
pub fn enfants_de(procs: &[Proc], connus: &[Cle]) -> Vec<(Cle, String)> {
    let garde = epargnes(procs, std::process::id());
    procs.iter().enumerate().filter(|(n, p)| !garde.contains(n) && !p.vital && !connus.contains(&p.cle) && connus.iter().any(|c| c.pid == p.pere && c.cree <= p.cle.cree)).filter(|(_, p)| !procs.iter().any(|x| x.cle.pid == p.pere && !connus.contains(&x.cle))).map(|(_, p)| (p.cle, p.nom.to_string())).collect()
}
/// Arrête tout l'arbre, le père d'abord : il ne relance pas ses enfants. Rend combien sont arrêtés, et ceux qui restent avec leur raison.
pub fn arreter_ceux(v: &[(Cle, String)]) -> (usize, Vec<(String, Refus)>) {
    let mut rates = vec![];
    let mut n = 0;
    // Jamais nous : la question a promis que ce gestionnaire reste ouvert.
    for (c, nom) in v.iter().filter(|x| x.0.pid != std::process::id()) {
        match arreter(*c) {
            Ok(()) => n += 1,
            Err(Refus::Parti) => {}
            Err(r) => rates.push((nom.clone(), r)),
        }
    }
    (n, rates)
}

pub const PRIORITES: [(PROCESS_CREATION_FLAGS, &str); 6] = [
    (REALTIME_PRIORITY_CLASS, crate::langue::mot("Temps réel")),
    (HIGH_PRIORITY_CLASS, crate::langue::mot("Haute")),
    (ABOVE_NORMAL_PRIORITY_CLASS, crate::langue::mot("Plus que la normale")),
    (NORMAL_PRIORITY_CLASS, crate::langue::mot("Normale")),
    (BELOW_NORMAL_PRIORITY_CLASS, crate::langue::mot("Moins que la normale")),
    (IDLE_PRIORITY_CLASS, crate::langue::mot("Basse")),
];
/// Sa place dans `PRIORITES`.
pub fn priorite(c: Cle) -> Option<usize> {
    let p = ouvrir(c, PROCESS_QUERY_LIMITED_INFORMATION, false).ok()?;
    let x = unsafe { GetPriorityClass(p.0) };
    PRIORITES.iter().position(|y| y.0 .0 == x)
}
pub fn donner_priorite(c: Cle, n: usize) -> Fait {
    let p = ouvrir(c, PROCESS_SET_INFORMATION, true)?;
    unsafe { SetPriorityClass(p.0, PRIORITES[n].0) }.map_err(traduire)?;
    // Sans droits, Windows accepte « Temps réel » et donne « Haute » à la place.
    if unsafe { GetPriorityClass(p.0) } == PRIORITES[n].0 .0 { Ok(()) } else { Err(Refus::Autre(t("Windows n'a pas donné cette priorité : il faut les droits d'administrateur.").into())) }
}
/// Les cœurs qu'il peut prendre, et ceux du PC : un bit pour chacun.
pub fn affinite(c: Cle) -> Fait<(usize, usize)> {
    let p = ouvrir(c, PROCESS_QUERY_LIMITED_INFORMATION, false)?;
    let (mut a, mut s) = (0, 0);
    unsafe { GetProcessAffinityMask(p.0, &mut a, &mut s) }.map_err(traduire)?;
    if a == 0 { Err(Refus::Autre(t("Ce programme choisit lui-même ses cœurs.").into())) } else { Ok((a, s)) }
}
pub fn donner_affinite(c: Cle, masque: usize) -> Fait {
    let p = ouvrir(c, PROCESS_SET_INFORMATION, true)?;
    unsafe { SetProcessAffinityMask(p.0, masque) }.map_err(traduire)
}

/// La barre d'Opti Monor tient la place de celle de Windows : l'Explorateur n'est pas à relancer.
pub fn barre_a_nous() -> bool {
    let mut f = None;
    for _ in 0..10 {
        let Ok(x) = (unsafe { FindWindowExW(None, f, w!("Shell_TrayWnd"), None) }) else { return false };
        if !unsafe { GetPropW(x, w!("OptiMonor.Plateau")) }.is_invalid() {
            return true;
        }
        f = Some(x);
    }
    false
}
/// Ferme l'Explorateur comme Windows le fait, puis l'ouvre de nouveau, avec ses droits ordinaires. Une copie de fichiers en cours serait coupée : c'est demandé avant.
pub fn redemarrer_explorateur() -> Fait {
    if cfg!(feature = "scenario") {
        return Err(Refus::Autre("essai : l'Explorateur n'est pas touché".into()));
    }
    if barre_a_nous() {
        return Err(Refus::Autre(t("La barre d'Opti Monor tient la place de celle de Windows : ferme-la d'abord, et l'Explorateur reviendra.").into()));
    }
    unsafe {
        // Ses droits se prennent avant : après, il n'y a plus personne à qui les demander.
        let ordinaire = crate::droits::Ordinaire::du_bureau();
        if let Ok(b) = FindWindowW(w!("Shell_TrayWnd"), None) {
            let mut pid = 0;
            GetWindowThreadProcessId(b, Some(&mut pid));
            let p = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).map(Prise).map_err(traduire)?;
            // « Quitter l'Explorateur », sa propre commande.
            let _ = PostMessageW(Some(b), 0x5B4, WPARAM(0), LPARAM(0));
            if WaitForSingleObject(p.0, 6000) != WAIT_OBJECT_0 {
                TerminateProcess(p.0, 1).map_err(traduire)?;
                WaitForSingleObject(p.0, 3000);
            }
        }
        // Windows le rouvre parfois lui-même.
        let revenu = |ms: u64| {
            let fin = std::time::Instant::now() + std::time::Duration::from_millis(ms);
            loop {
                if FindWindowW(w!("Shell_TrayWnd"), None).is_ok() {
                    return true;
                }
                if std::time::Instant::now() > fin {
                    return false;
                }
                std::thread::sleep(std::time::Duration::from_millis(60));
            }
        };
        if revenu(1500) {
            return Ok(());
        }
        let exe = std::path::PathBuf::from(std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())).join("explorer.exe");
        if !ordinaire.lancer(&exe, &[]) {
            return Err(Refus::Autre(t("L'Explorateur ne s'est pas rouvert : choisis « Exécuter une nouvelle tâche », puis écris explorer.").into()));
        }
        if revenu(15_000) { Ok(()) } else { Err(Refus::Autre(t("L'Explorateur tarde à revenir.").into())) }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::process::{Child, Command};
    use std::time::Duration;
    /// Un petit programme à nous, qui ne fait qu'attendre.
    struct Temoin(Child, Cle);
    impl Temoin {
        fn nouveau() -> Temoin {
            let e = Command::new(std::env::current_exe().unwrap()).args(["--exact", "actions::essais::temoin", "--nocapture"]).env("OPTI_TEMOIN", "1").stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
            let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.id()) }.map(Prise).unwrap();
            let c = Cle { pid: e.id(), cree: cree(h.0).unwrap() };
            Temoin(e, c)
        }
    }
    impl Drop for Temoin {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    #[test]
    fn temoin() {
        if std::env::var_os("OPTI_TEMOIN").is_some() {
            std::thread::sleep(Duration::from_secs(30));
        }
    }
    #[test]
    fn arreter_le_bon() {
        let mut x = Temoin::nouveau();
        assert!(est_la(x.1));
        // Le même numéro, né à un autre moment : ce n'est pas lui.
        let faux = Cle { cree: x.1.cree - 1, ..x.1 };
        assert_eq!((arreter(faux), est_la(faux)), (Err(Refus::Parti), false));
        assert!(x.0.try_wait().unwrap().is_none(), "il n'a pas bougé");
        assert_eq!(arreter(x.1), Ok(()));
        assert_eq!(x.0.wait().unwrap().code(), Some(1));
        assert!(!est_la(x.1));
    }
    /// Les vitaux sont refusés avant même d'essayer : `arreter` n'est appelé que sur des numéros réservés, et `ouvrir` sans droit d'arrêter.
    #[test]
    fn vitaux_refuses() {
        assert_eq!((arreter(Cle { pid: 4, cree: 0 }), arreter(Cle { pid: 0, cree: 0 })), (Err(Refus::Vital), Err(Refus::Vital)));
        let r = crate::releve::Releveur::nouveau(Default::default()).lire(false).unwrap();
        let mut vus = 0;
        for p in r.procs.iter().filter(|p| ["csrss.exe", "wininit.exe", "winlogon.exe", "services.exe", "smss.exe", "lsass.exe"].iter().any(|n| p.nom.eq_ignore_ascii_case(n))) {
            vus += 1;
            assert!(matches!(ouvrir(p.cle, PROCESS_QUERY_LIMITED_INFORMATION, true), Err(Refus::Vital | Refus::Droits | Refus::Protege)), "{}", p.nom);
            assert!(p.vital);
        }
        assert!(vus >= 5, "{vus}");
    }
    /// L'arbre de ce qui nous a lancés ne nous emporte pas, ni au premier tour ni aux suivants.
    #[test]
    fn jamais_nous() {
        let moi = std::process::id();
        let p = |pid: u32, pere: u32, cree: i64, chemin: &str| Proc { cle: Cle { pid, cree }, pere, chemin: Some(std::sync::Arc::new(chemin.into())), ..Default::default() };
        let (a, b, c) = (moi + 1, moi + 2, moi + 3);
        let v = [p(a, 1, 100, "C:\\x\\pere.exe"), p(moi, a, 110, "C:\\x\\Taches.exe"), p(b, moi, 120, "C:\\x\\taches.exe"), p(c, a, 130, "C:\\x\\autre.exe")];
        assert_eq!(enfants_de(&v, &[v[0].cle]).iter().map(|x| x.0.pid).collect::<Vec<_>>(), [c]);
        let mut garde: Vec<usize> = epargnes(&v, moi).into_iter().collect();
        garde.sort();
        assert_eq!(garde, [1, 2], "nous et notre aide");
        // Même demandé en toutes lettres : le programme d'essai est toujours là pour le vérifier.
        let h = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, moi) }.map(Prise).unwrap();
        let ici = Cle { pid: moi, cree: cree(h.0).unwrap() };
        assert_eq!(arreter_ceux(&[(ici, "moi".into())]), (0, vec![]));
        assert!(matches!(arreter(ici), Err(Refus::Autre(_))));
    }
    #[test]
    fn priorite_et_coeurs() {
        let x = Temoin::nouveau();
        // Un programme lancé par un autre en priorité basse en hérite : on part d'une valeur choisie.
        let normale = PRIORITES.iter().position(|p| p.0 == NORMAL_PRIORITY_CLASS).unwrap();
        donner_priorite(x.1, normale).unwrap();
        assert_eq!(priorite(x.1), Some(normale));
        donner_priorite(x.1, 4).unwrap();
        assert_eq!(priorite(x.1), Some(4));
        let (_, s) = affinite(x.1).unwrap();
        donner_affinite(x.1, 1).unwrap();
        assert_eq!(affinite(x.1).unwrap(), (1, s));
        donner_affinite(x.1, s).unwrap();
        assert_eq!(affinite(x.1).unwrap(), (s, s));
    }
    #[test]
    fn l_arbre() {
        let p = |pid: u32, pere: u32, cree: i64| Proc { cle: Cle { pid, cree }, pere, ..Default::default() };
        let v = [p(10, 1, 100), p(11, 10, 110), p(12, 11, 120), p(13, 10, 50), p(14, 2, 130), p(10, 12, 140)];
        // 13 est né avant son « père » : le vrai est parti, et son numéro a resservi.
        assert_eq!(arbre(&v, v[0].cle), [0, 1, 2, 5]);
        assert!(arbre(&v, Cle { pid: 99, cree: 0 }).is_empty());
        // 11 est parti ; 12 reste à lui. 15 est au nouveau 10, pas à l'ancien.
        let v = [p(12, 11, 120), p(10, 12, 140), p(15, 10, 150)];
        assert_eq!(enfants_de(&v, &[Cle { pid: 10, cree: 100 }, Cle { pid: 11, cree: 110 }]).iter().map(|x| x.0.pid).collect::<Vec<_>>(), [12]);
    }
}
