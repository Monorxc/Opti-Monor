//! Windows + X, et le clic droit sur le logo Windows : le menu que tenait l'Explorateur. Les mêmes lignes, dans le même ordre, avec les lettres
//! soulignées de Windows. C'est un menu de Windows, comme les autres menus de la barre : rien n'en reste en mémoire une fois refermé.
use crate::barre::{en_rect, Cible};
use crate::langue::t;
use crate::recherche::Energie;
use crate::touches::Touche;
use crate::{avec, dossier, fenetres, noter, verifier, T_SOURIS_VIDE};
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Power::{GetPwrCapabilities, SYSTEM_POWER_CAPABILITIES};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ligne {
    /// Un programme, un outil de gestion, une page des Paramètres.
    Ouvrir(&'static str),
    /// Le Terminal, ou PowerShell s'il n'est pas installé ; vrai : en administrateur, Windows demande alors son accord.
    Terminal(bool),
    /// « Ce PC », avec le programme choisi pour les dossiers.
    Fichiers,
    Raccourci(Touche),
    Trait,
    /// La suite, jusqu'au bout, va dans le sous-menu « Arrêter ou se déconnecter ».
    Sortie,
    Session,
    Hiberner,
    /// Éteindre, redémarrer, mettre en veille.
    Courant(Energie),
}
use Ligne::*;

/// Les lignes de Windows 11. Le « & » est devant la lettre soulignée ; celle du Gestionnaire des tâches est un « â » dans Windows, qu'aucun clavier ne donne en une touche.
fn lignes() -> [(&'static str, Ligne); 24] {
    [
        (t("Applications i&nstallées"), Ouvrir("ms-settings:appsfeatures")),
        (t("&Options d'alimentation"), Ouvrir("ms-settings:powersleep")),
        (t("Obser&vateur d'événements"), Ouvrir("eventvwr.msc")),
        (t("S&ystème"), Ouvrir("ms-settings:about")),
        (t("&Gestionnaire de périphériques"), Ouvrir("devmgmt.msc")),
        (t("Conne&xions réseau"), Ouvrir("ms-settings:network-status")),
        (t("Ges&tion des disques"), Ouvrir("diskmgmt.msc")),
        (t("Ge&stion de l'ordinateur"), Ouvrir("compmgmt.msc")),
        (t("Term&inal"), Terminal(false)),
        (t("Terminal (&administrateur)"), Terminal(true)),
        ("", Trait),
        (t("Gestionnaire des tâ&ches"), Ouvrir(dossier::GESTIONNAIRE)),
        (t("Para&mètres"), Ouvrir("ms-settings:")),
        (t("&Explorateur de fichiers"), Fichiers),
        (t("&Rechercher"), Raccourci(Touche::Rechercher)),
        (t("Ex&écuter"), Raccourci(Touche::Executer)),
        ("", Trait),
        (t("&Bureau"), Raccourci(Touche::Bureau)),
        (t("Arrêter ou se &déconnecter"), Sortie),
        (t("Se &déconnecter"), Session),
        (t("Mettre en &veille"), Courant(Energie::Veille)),
        (t("&Mettre en veille prolongée"), Hiberner),
        (t("&Arrêter"), Courant(Energie::Eteindre)),
        (t("&Redémarrer"), Courant(Energie::Redemarrer)),
    ]
}
/// La veille, puis la veille prolongée : ce que ce PC sait faire.
fn veilles() -> (bool, bool) {
    let mut c = SYSTEM_POWER_CAPABILITIES::default();
    if !unsafe { GetPwrCapabilities(&mut c) } {
        return (true, false);
    }
    (c.SystemS1 || c.SystemS2 || c.SystemS3 || c.AoAc, c.SystemS4 && c.HiberFilePresent)
}
/// Ce qui manque à ce PC n'est pas proposé, comme dans Windows.
fn montree(l: Ligne, veilles: (bool, bool)) -> bool {
    match l {
        Courant(Energie::Veille) => veilles.0,
        Hiberner => veilles.1,
        _ => true,
    }
}

/// `clavier` : ouvert par Windows + X. Les lettres sont alors soulignées, et un second appui le referme.
pub fn ouvrir(ici: HWND, clavier: bool) -> Result<()> {
    proposer(ici, clavier, 0)
}
/// Alt + F4 sur le bureau : seulement de quoi éteindre, redémarrer ou se déconnecter.
pub fn sortie(ici: HWND) -> Result<()> {
    proposer(ici, true, lignes().iter().position(|l| l.1 == Sortie).map_or(0, |n| n + 1))
}
fn proposer(ici: HWND, clavier: bool, depuis: usize) -> Result<()> {
    let (lignes, veilles) = (lignes(), veilles());
    let m = unsafe {
        let m = CreatePopupMenu()?;
        let mut ou = m;
        for (n, (nom, l)) in lignes.iter().enumerate().skip(depuis).filter(|x| montree(x.1 .1, veilles)) {
            match l {
                Trait => AppendMenuW(ou, MF_SEPARATOR, 0, None)?,
                Sortie => {
                    let s = CreatePopupMenu()?;
                    // Avant « Bureau », la dernière ligne de Windows.
                    InsertMenuW(m, GetMenuItemCount(Some(m)) as u32 - 1, MF_BYPOSITION | MF_POPUP, s.0 as usize, &HSTRING::from(*nom))?;
                    ou = s;
                }
                _ => AppendMenuW(ou, MF_STRING, n + 1, &HSTRING::from(*nom))?,
            }
        }
        m
    };
    match attendre(ici, m, Cible::Demarrer, clavier)?.and_then(|n| lignes.get(n)) {
        Some(l) => faire(ici, l.1),
        None => Ok(()),
    }
}
/// Quelques lignes au-dessus de cet endroit de la barre, au clavier. Vrai devant une ligne : elle est cochée.
pub fn choisir(ici: HWND, cible: Cible, lignes: &[(String, bool)]) -> Result<Option<usize>> {
    if lignes.is_empty() {
        return Ok(None);
    }
    let m = unsafe { CreatePopupMenu()? };
    for (n, (nom, coche)) in lignes.iter().enumerate() {
        unsafe { AppendMenuW(m, if *coche { MF_CHECKED } else { MF_STRING }, n + 1, &HSTRING::from(nom.replace('&', "&&")))? };
    }
    attendre(ici, m, cible, true)
}
static OUVERT: AtomicBool = AtomicBool::new(false);
/// Le montre et attend la réponse. La barre n'est pas empruntée pendant ce temps : le menu fait tourner sa propre boucle.
fn attendre(ici: HWND, m: HMENU, cible: Cible, clavier: bool) -> Result<Option<usize>> {
    if OUVERT.swap(true, Ordering::Relaxed) {
        return unsafe { DestroyMenu(m).and(EndMenu()) }.map(|_| None);
    }
    let r = montrer(ici, m, cible, clavier);
    OUVERT.store(false, Ordering::Relaxed);
    let _ = unsafe { DestroyMenu(m) };
    r
}
fn montrer(ici: HWND, m: HMENU, cible: Cible, clavier: bool) -> Result<Option<usize>> {
    let Some((f, place, haut)) = avec(ici, |b| {
        let _ = (b.fermer_apercu(), b.fermer_panneau(), b.fermer_recherche(), b.fermer_bascule());
        let p = b.place_de(cible);
        let haut = b.reglages.oui(crate::reglages::Champ::Haut);
        // Cet élément n'est pas sur la barre, ou elle est cachée : dans le coin, comme dans Windows.
        let e = en_rect(b.ecran);
        let (x, y) = if p.w > 0.0 && !b.cachee && !b.retiree { (p.x, if haut { p.bottom() + 6.0 } else { p.y - 6.0 }) } else { (e.x + 8.0, if haut { e.y + 8.0 } else { e.bottom() - 8.0 }) };
        (b.s.saisie, (x as i32, y as i32), haut)
    }) else {
        return Ok(None);
    };
    unsafe {
        let avant = GetForegroundWindow();
        let _ = SetForegroundWindow(f); // sans quoi il ne recevrait pas le clavier, et ne se fermerait pas au clic ailleurs
        // Lettres soulignées : 2 les montre, 1 les cache.
        const CACHER_LES_LETTRES: usize = 2;
        SendMessageW(f, WM_UPDATEUISTATE, Some(WPARAM(if clavier { 2 } else { 1 } | CACHER_LES_LETTRES << 16)), None);
        avec(ici, |b| b.menu = true);
        let c = TrackPopupMenu(m, TPM_RETURNCMD | TPM_NONOTIFY | TPM_NOANIMATION | if haut { TPM_TOPALIGN } else { TPM_BOTTOMALIGN }, place.0, place.1, None, f, None).0 as usize;
        avec(ici, |b| {
            b.menu = false;
            b.compter(T_SOURIS_VIDE, 60);
        });
        if GetForegroundWindow() == f {
            let _ = SetForegroundWindow(avant);
        }
        Ok(c.checked_sub(1))
    }
}
fn faire(ici: HWND, l: Ligne) -> Result<()> {
    let ouvrir = |quoi: &str| _ = avec(ici, |b| b.ouvrir_programme(quoi));
    match l {
        Ouvrir(q) => ouvrir(q),
        Terminal(admin) => {
            let q = if terminal_la() { "wt.exe" } else { "powershell.exe" };
            ouvrir(&if admin { format!("{}{q}", fenetres::ADMIN) } else { q.into() });
        }
        Fichiers => ouvrir(dossier::CE_PC),
        Raccourci(t) => verifier("menu", crate::faire(t).unwrap_or(Ok(()))),
        Session => arreter("/l"),
        Hiberner => arreter("/h"),
        Courant(e) => crate::recherche::faire(e),
        Trait | Sortie => {}
    }
    Ok(())
}
/// Le Terminal de Windows, installé pour cette personne.
fn terminal_la() -> bool {
    // Ce fichier est un renvoi vers une application du Store : l'ouvrir échouerait, lire ce qu'il est suffit.
    std::env::var_os("LOCALAPPDATA").is_some_and(|d| std::path::Path::new(&d).join("Microsoft\\WindowsApps\\wt.exe").symlink_metadata().is_ok())
}
#[cfg(feature = "scenario")]
fn arreter(quoi: &str) {
    crate::scenario::noter_ouverture(&format!("shutdown {quoi}"));
}
#[cfg(not(feature = "scenario"))]
fn arreter(quoi: &str) {
    use std::os::windows::process::CommandExt;
    const SANS_FENETRE: u32 = 0x0800_0000;
    let exe = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into()) + "\\System32\\shutdown.exe";
    if let Err(e) = std::process::Command::new(exe).arg(quoi).creation_flags(SANS_FENETRE).spawn() {
        noter(&format!("arrêt refusé : {e}"));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn lettres(v: &[(&str, Ligne)]) -> Vec<char> {
        v.iter().filter(|l| l.1 != Trait).map(|(n, _)| n.split_once('&').and_then(|x| x.1.chars().next()).unwrap_or_else(|| panic!("pas de lettre : {n}")).to_ascii_lowercase()).collect()
    }
    /// Une lettre par ligne : sinon l'appui ne ferait que passer de l'une à l'autre.
    #[test]
    fn une_lettre_chacune() {
        let v = lignes();
        let sortie = v.iter().position(|l| l.1 == Sortie).unwrap();
        for v in [lettres(&v[..=sortie]), lettres(&v[sortie + 1..])] {
            let mut seules = v.clone();
            seules.sort();
            seules.dedup();
            assert_eq!(seules.len(), v.len(), "{v:?}");
        }
    }
    #[test]
    fn rien_de_ce_que_le_pc_ne_sait_pas_faire() {
        assert!(!montree(Hiberner, (true, false)) && !montree(Courant(Energie::Veille), (false, true)));
        assert!(lignes().iter().filter(|l| montree(l.1, (false, false))).any(|l| l.1 == Courant(Energie::Eteindre)));
    }
}
