//! Ce que les menus de la barre proposent pour les bureaux : en ouvrir un, en fermer un, y envoyer des fenêtres. Sur le repère, sur un programme,
//! et derrière « … ». Rien n'est proposé quand ils ne peuvent pas servir.
use crate::barre::Cible;
use crate::bureaux::{Ou, AU_PLUS};
use crate::bureaux_ici::{self as bureaux, etat};
use crate::langue::{t, tf};
use crate::{fenetres, menu_x};
use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Loin des numéros des autres lignes.
const PREMIER: usize = 700;
/// Ce que `M_MENU` demande pour ce menu-ci.
pub const DEMANDE: usize = 900;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Geste {
    Aller(usize),
    Nouveau,
    Fermer(usize),
    Envoyer(Ou),
}
use Geste::*;
#[derive(Default)]
pub struct Lignes {
    v: Vec<(String, bool, Geste)>,
    /// À envoyer.
    fenetres: Vec<isize>,
}
pub fn nom(n: usize) -> String {
    tf("Bureau %1", &[&(n + 1).to_string()])
}
/// Où peuvent aller ces fenêtres. Un bureau neuf en fin de liste.
fn destinations(ou: Option<Ou>, nombre: usize) -> Vec<(String, bool, Geste)> {
    let mut v: Vec<_> = (0..nombre).filter(|_| nombre > 1).map(|n| (nom(n), ou == Some(Ou::Sur(n)), Envoyer(Ou::Sur(n)))).collect();
    if nombre < AU_PLUS {
        v.push((t("Nouveau bureau").into(), false, Envoyer(Ou::Sur(nombre))));
    }
    if nombre > 1 {
        v.push((t("Tous les bureaux").into(), ou == Some(Ou::Partout), Envoyer(Ou::Partout)));
    }
    v
}
/// `vise` : ce qui est sous la souris ; `fenetres` : celles du programme visé.
pub fn pour(vise: Option<Cible>, fenetres: &[isize]) -> Lignes {
    if !bureaux::possibles() {
        return Lignes::default();
    }
    let (nombre, _) = etat();
    let mut v = vec![];
    match vise {
        Some(Cible::Virtuel(n)) => {
            if nombre < AU_PLUS {
                v.push((t("Nouveau bureau").into(), false, Nouveau));
            }
            v.push((tf("Fermer le bureau %1", &[&(n + 1).to_string()]), false, Fermer(n)));
        }
        Some(Cible::Programme(_)) if !fenetres.is_empty() => v = destinations(Some(bureaux::de(fenetres[0])), nombre),
        Some(Cible::Programme(_)) => {}
        _ if nombre < AU_PLUS => v.push((t("Nouveau bureau").into(), false, Nouveau)),
        _ => {}
    }
    Lignes { v, fenetres: fenetres.to_vec() }
}
impl Lignes {
    /// Ses lignes dans ce menu, dans un sous-menu s'il s'agit d'envoyer.
    pub fn ajouter(&self, m: HMENU) -> Result<()> {
        if self.v.is_empty() {
            return Ok(());
        }
        unsafe {
            let ou = if self.fenetres.is_empty() { m } else { CreatePopupMenu()? };
            for (n, (nom, coche, _)) in self.v.iter().enumerate() {
                AppendMenuW(ou, if *coche { MF_CHECKED } else { MF_STRING }, PREMIER + n, &HSTRING::from(nom.as_str()))?;
            }
            if ou != m {
                AppendMenuW(m, MF_POPUP, ou.0 as usize, &HSTRING::from(t("Envoyer vers")))?;
            }
            AppendMenuW(m, MF_SEPARATOR, 0, None)
        }
    }
    /// Vrai si cette ligne était à nous.
    pub fn faire(&self, choix: usize) -> bool {
        let Some((_, _, g)) = choix.checked_sub(PREMIER).and_then(|n| self.v.get(n)) else { return false };
        faire(*g, &self.fenetres);
        true
    }
}
fn faire(g: Geste, fenetres: &[isize]) {
    match g {
        Aller(n) => bureaux::changer(n),
        Nouveau => bureaux::creer(),
        Fermer(n) => bureaux::fermer(Some(n)),
        Envoyer(ou) => fenetres.iter().for_each(|f| bureaux::envoyer(*f, ou)),
    }
}
/// Le repère n'a pas la place d'être sur la barre : la liste des bureaux, et ce qu'on peut en faire.
pub fn ouvrir(ici: HWND) -> Result<()> {
    if !bureaux::possibles() {
        return Ok(());
    }
    let (nombre, courant) = etat();
    let mut v: Vec<(String, bool, Geste)> = (0..nombre).map(|n| (nom(n), n == courant, Aller(n))).collect();
    if nombre < AU_PLUS {
        v.push((t("Nouveau bureau").into(), false, Nouveau));
    }
    if nombre > 1 {
        v.push((tf("Fermer le bureau %1", &[&(courant + 1).to_string()]), false, Fermer(courant)));
    }
    let noms: Vec<(String, bool)> = v.iter().map(|l| (l.0.clone(), l.1)).collect();
    if let Some(l) = menu_x::choisir(ici, Cible::Virtuels, &noms)?.and_then(|n| v.get(n)) {
        faire(l.2, &[]);
    }
    Ok(())
}
/// Ce qui est ouvert sur ce bureau, pour la bulle du repère.
pub fn dessus(n: usize) -> Vec<String> {
    const AU_PLUS_LIGNES: usize = 6;
    let la = |f: &isize| cache_ou_visible(*f) && fenetres::pour_alt_tab(fenetres::h(*f)) && !fenetres::a_nous(fenetres::h(*f)) && matches!(bureaux::de(*f), Ou::Sur(x) if x == n);
    let v: Vec<String> = fenetres::toutes().into_iter().filter(la).map(fenetres::titre).collect();
    let reste = v.len().saturating_sub(AU_PLUS_LIGNES);
    let mut l: Vec<String> = v.into_iter().take(AU_PLUS_LIGNES).collect();
    if reste > 0 {
        l.push(tf("et %1 de plus", &[&reste.to_string()]));
    }
    l
}
fn cache_ou_visible(f: isize) -> bool {
    crate::cachette::ouverte(fenetres::h(f))
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn ou_envoyer() {
        let g = |v: Vec<(String, bool, Geste)>| v.into_iter().map(|l| (l.1, l.2)).collect::<Vec<_>>();
        assert_eq!(g(destinations(Some(Ou::Sur(0)), 1)), [(false, Envoyer(Ou::Sur(1)))], "un seul bureau : seulement en ouvrir un autre");
        assert_eq!(g(destinations(Some(Ou::Sur(1)), 2)), [(false, Envoyer(Ou::Sur(0))), (true, Envoyer(Ou::Sur(1))), (false, Envoyer(Ou::Sur(2))), (false, Envoyer(Ou::Partout))]);
        assert_eq!(destinations(Some(Ou::Partout), AU_PLUS).len(), AU_PLUS + 1, "pas un de plus");
    }
}
