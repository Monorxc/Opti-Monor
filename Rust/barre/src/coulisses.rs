//! Ce que l'Explorateur faisait sans qu'on le voie, et que la barre reprend tant qu'elle tient sa place. Un seul endroit pour tout prendre et
//! tout rendre : quand il revient, rien de nous ne reste. L'inventaire complet est dans la notice.
use crate::{ancrage, batterie, diaporama, touches};
use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::System::Power::POWERBROADCAST_SETTING;

/// Le bureau tient la place de celui de Windows.
pub fn prendre(chef: HWND) {
    touches::prendre(chef);
    ancrage::tenir(true);
    batterie::tenir(chef, true);
    diaporama::tenir(true);
    crate::plateau::reperer();
}
/// L'Explorateur va revenir, ou il est revenu.
pub fn rendre(chef: HWND) {
    touches::rendre(chef);
    ancrage::tenir(false);
    batterie::tenir(chef, false);
    diaporama::tenir(false);
}
/// Les commandes que des programmes envoient à la barre de Windows : tout réduire, tout remettre, montrer le bureau.
pub fn commande(n: usize) -> bool {
    const TOUT_REDUIRE: usize = 415;
    const TOUT_REMETTRE: usize = 416;
    const BUREAU: usize = 407;
    match n {
        TOUT_REDUIRE => touches::le_bureau(Some(true)),
        TOUT_REMETTRE => touches::le_bureau(Some(false)),
        BUREAU => touches::le_bureau(None),
        _ => return false,
    }
    true
}
/// Une nouvelle du courant : vrai si c'est la batterie, que l'icône montre aussi.
pub fn energie(l: LPARAM) -> bool {
    let la_batterie = l.0 == 0 || unsafe { (*(l.0 as *const POWERBROADCAST_SETTING)).PowerSetting } == batterie::RESTE;
    if la_batterie {
        batterie::voir();
    }
    la_batterie
}
/// Un réglage de Windows a changé.
pub fn reglage() {
    if crate::interface::tenue() {
        diaporama::tenir(true);
    }
}
