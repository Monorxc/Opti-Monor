//! Cacher les fenêtres d'un autre bureau sans jamais en perdre une.
//!
//! Avant d'être cachée, chaque fenêtre est notée deux fois : dans un fichier, et par une marque posée sur elle. Windows retire la marque quand la
//! fenêtre se ferme : son numéro peut être repris par un autre programme, la marque non. Tout ce qui porte la marque est à remontrer, par la barre,
//! par son secours, par le gardien de Windows ou à la prochaine ouverture ; rien d'autre ne l'est jamais. Une fenêtre que son propre programme
//! a cachée n'a pas de marque : elle reste cachée.
//!
//! Rien n'attend la réponse d'un programme : une fenêtre figée ne fige pas la barre, et les demandes lui arrivent dans l'ordre.
use crate::fenetres::{classe, h, toutes};
use crate::lieux;
use std::path::PathBuf;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::*;

const MARQUE: PCWSTR = w!("OptiMonor.Bureaux");

/// De quoi reconnaître une fenêtre, même si son numéro a changé de mains.
#[derive(Clone, Debug, PartialEq)]
pub struct Fiche {
    pub f: isize,
    pub pid: u32,
    /// Quand son programme est né.
    pub ne: u64,
    pub fil: u32,
    pub classe: String,
}
impl Fiche {
    pub fn de(f: isize) -> Option<Fiche> {
        let mut pid = 0;
        let fil = unsafe { GetWindowThreadProcessId(h(f), Some(&mut pid)) };
        let ne = naissance(pid)?;
        (fil != 0).then(|| Fiche { f, pid, ne, fil, classe: classe(h(f)) })
    }
    fn ligne(&self) -> String {
        format!("{}\t{}\t{}\t{}\t{}", self.f, self.pid, self.ne, self.fil, self.classe.replace(['\t', '\r', '\n'], " "))
    }
    fn lire(l: &str) -> Option<Fiche> {
        let mut m = l.splitn(5, '\t');
        Some(Fiche { f: m.next()?.parse().ok()?, pid: m.next()?.parse().ok()?, ne: m.next()?.parse().ok()?, fil: m.next()?.parse().ok()?, classe: m.next()?.to_string() })
    }
}
fn naissance(pid: u32) -> Option<u64> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut t = [FILETIME::default(); 4];
        let [a, b, c, d] = &mut t;
        let r = GetProcessTimes(p, a, b, c, d);
        let _ = CloseHandle(p);
        r.ok()?;
        Some((t[0].dwHighDateTime as u64) << 32 | t[0].dwLowDateTime as u64)
    }
}

/// Une par session de Windows, comme celle du secours.
fn fichier() -> PathBuf {
    let mut n = 0;
    let _ = unsafe { ProcessIdToSessionId(GetCurrentProcessId(), &mut n) };
    // Un essai sur un bureau à part n'a pas la liste de la personne.
    let b = crate::explorateur::bureau();
    lieux::donnees().join(if b.eq_ignore_ascii_case("Default") { format!("bureaux-{n}.tsv") } else { format!("bureaux-{n}-{b}.tsv") })
}
/// Écrit la liste entière à côté, puis la met à la place de l'autre : coupée au milieu, l'ancienne reste. Vrai si c'est bien écrit.
pub fn noter(v: &[Fiche]) -> bool {
    noter_dans(&fichier(), v)
}
fn noter_dans(ou: &std::path::Path, v: &[Fiche]) -> bool {
    let r = || {
        if v.is_empty() {
            return std::fs::remove_file(ou).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) });
        }
        let neuf = ou.with_extension("neuf");
        std::fs::write(&neuf, v.iter().map(|f| f.ligne() + "\n").collect::<String>())?;
        std::fs::rename(&neuf, ou)
    };
    // Un antivirus le lit parfois juste à cet instant.
    (0..6).any(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        r().is_ok()
    })
}
/// Ajoute à la liste, ou en retire, sans toucher au reste.
pub fn ajouter(v: &[Fiche]) -> bool {
    let mut t = lues();
    t.retain(|x| !v.iter().any(|n| n.f == x.f));
    t.extend_from_slice(v);
    noter(&t)
}
pub fn retirer(v: &[isize]) {
    let mut t = lues();
    t.retain(|x| !v.contains(&x.f));
    noter(&t);
}
fn lues() -> Vec<Fiche> {
    std::fs::read_to_string(fichier()).unwrap_or_default().lines().filter_map(Fiche::lire).collect()
}

/// Sans attendre son programme, sans lui donner le clavier et sans changer l'ordre des fenêtres : `ShowWindowAsync` le change, mesuré.
fn poser(f: isize, quoi: SET_WINDOW_POS_FLAGS) -> bool {
    unsafe { SetWindowPos(h(f), None, 0, 0, 0, 0, quoi | SWP_ASYNCWINDOWPOS | SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER) }.is_ok()
}
/// Cachée par la barre, en ce moment.
pub fn marquee(f: isize) -> bool {
    !unsafe { GetPropW(h(f), MARQUE) }.is_invalid()
}
/// Visible, ou seulement cachée par la barre : pour qui veut savoir ce qu'un programme a d'ouvert.
pub fn ouverte(f: HWND) -> bool {
    unsafe { IsWindowVisible(f) }.as_bool() || marquee(f.0 as isize)
}
/// Windows nous laisserait-il la cacher ? Rien n'est changé : la marque est posée, puis retirée.
pub fn a_nous_de_cacher(f: isize) -> bool {
    marquee(f) || unsafe { SetPropW(h(f), MARQUE, Some(HANDLE(1 as _))).is_ok() && RemovePropW(h(f), MARQUE).is_ok() }
}
/// Faux si Windows le refuse : un programme administrateur. Rien n'a alors changé.
pub fn cacher(f: isize) -> bool {
    unsafe {
        if SetPropW(h(f), MARQUE, Some(HANDLE(1 as _))).is_err() {
            return false;
        }
        let fait = poser(f, SWP_HIDEWINDOW);
        if !fait {
            let _ = RemovePropW(h(f), MARQUE);
        }
        fait
    }
}
/// La remontre là où elle était, sans lui donner le clavier. La marque part en dernier : arrêtés entre les deux, la fenêtre serait remontrée une fois de trop, jamais perdue.
pub fn montrer(f: isize) -> bool {
    unsafe {
        let fait = poser(f, SWP_SHOWWINDOW) || !IsWindow(Some(h(f))).as_bool();
        if fait {
            let _ = RemovePropW(h(f), MARQUE);
        }
        fait
    }
}
/// Elle s'est remontrée seule, ou elle n'est plus à nous.
pub fn oublier(f: isize) {
    let _ = unsafe { RemovePropW(h(f), MARQUE) };
}

/// Ce qu'il faut remontrer, de la plus basse à la plus haute : ce qui porte la marque, et ce qui est noté et n'a pas changé de mains.
fn a_remontrer(toutes: &[isize], marquee: impl Fn(isize) -> bool, notees: &[Fiche], maintenant: impl Fn(isize) -> Option<Fiche>) -> Vec<isize> {
    let mut v: Vec<isize> = toutes.iter().rev().copied().filter(|f| marquee(*f)).collect();
    for n in notees {
        if !v.contains(&n.f) && maintenant(n.f).as_ref() == Some(n) {
            v.push(n.f);
        }
    }
    v
}
/// Remontre tout ce que la barre avait caché, de n'importe lequel de nos programmes. Rend combien. Sans effet la seconde fois.
pub fn tout_remontrer() -> usize {
    let notees = lues();
    let v = a_remontrer(&toutes(), marquee, &notees, Fiche::de);
    let restent: Vec<isize> = v.iter().copied().filter(|f| !montrer(*f)).collect();
    if !notees.is_empty() {
        let reste: Vec<Fiche> = notees.into_iter().filter(|n| restent.contains(&n.f)).collect();
        noter(&reste);
    }
    v.len() - restent.len()
}

#[cfg(test)]
mod essais {
    use super::*;
    fn fiche(f: isize, pid: u32, ne: u64) -> Fiche {
        Fiche { f, pid, ne, fil: 7, classe: "Une classe".into() }
    }
    #[test]
    fn la_fiche_se_relit() {
        let f = Fiche { classe: "Avec\tdes\nsignes".into(), ..fiche(65942, 12, 133_000_000_000_000_000) };
        assert_eq!(Fiche::lire(&f.ligne()).unwrap(), Fiche { classe: "Avec des signes".into(), ..f });
        for l in ["", "12", "a\t1\t2\t3\tx", "1\t2\t3\t4"] {
            assert_eq!(Fiche::lire(l), None, "{l:?}");
        }
    }
    #[test]
    fn seulement_les_notres() {
        // 1 : marquée. 2 : notée, sa marque a disparu. 3 : son numéro est à un autre programme. 4 : à un autre exemplaire. 5 : cachée par son programme. 6 : fermée.
        let notees = [fiche(1, 10, 1), fiche(2, 20, 2), fiche(3, 30, 3), fiche(4, 40, 4), fiche(6, 60, 6)];
        let la = |f| match f {
            1 | 2 => Some(fiche(f, f as u32 * 10, f as u64)),
            3 => Some(fiche(3, 31, 3)),
            4 => Some(fiche(4, 40, 5)),
            _ => None,
        };
        assert_eq!(a_remontrer(&[5, 4, 1, 3, 2], |f| f == 1, &notees, la), [1, 2]);
        assert_eq!(a_remontrer(&[9, 8, 7], |f| f != 8, &[], |_| None), [7, 9], "sans le fichier, la marque suffit ; la plus haute en dernier");
    }
    #[test]
    fn liste_ecrite_d_un_coup() {
        let d = std::env::temp_dir().join(format!("om-bureaux-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let ou = d.join("bureaux-1.tsv");
        assert!(noter_dans(&ou, &[fiche(1, 2, 3), fiche(4, 5, 6)]));
        assert_eq!(std::fs::read_to_string(&ou).unwrap().lines().filter_map(Fiche::lire).count(), 2);
        assert!(noter_dans(&ou, &[fiche(1, 2, 3)]) && std::fs::read_dir(&d).unwrap().count() == 1, "rien ne traîne à côté");
        assert!(noter_dans(&ou, &[]) && !ou.exists() && noter_dans(&ou, &[]));
        assert!(!noter_dans(&d.join("absent").join("x.tsv"), &[fiche(1, 2, 3)]), "un dossier qui manque se dit");
        std::fs::remove_dir_all(&d).unwrap();
    }
}
