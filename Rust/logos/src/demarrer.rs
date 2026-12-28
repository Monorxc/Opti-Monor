//! Où est le cadre du menu Démarrer. Sa fenêtre couvre tout l'écran : on demande à l'accessibilité où est ce qu'on y voit, pendant qu'il est ouvert.
//! La recherche s'ouvre alors à la même place. Retenu par écran, pour les fois où l'on tape avant que Windows ait répondu.
use crate::win::{self, h, n, Fen};
use std::path::{Path, PathBuf};
use std::sync::{Condvar, Mutex};
use std::time::Duration;
use windows::core::{Interface, BSTR};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;

const FICHIER: &str = "recherche-menu.tsv";
/// Gauche, haut, droite.
pub type Cadre = [i32; 3];
#[derive(Clone, Debug, PartialEq)]
struct Vu {
    ecran: String,
    /// La place des fenêtres sur cet écran, ce jour-là : si elle a changé, le menu aussi.
    travail: [i32; 4],
    cadre: Cadre,
}
static VUS: Mutex<Option<Vec<Vu>>> = Mutex::new(None);
static ARRIVE: Condvar = Condvar::new();
/// Une seule mesure à la fois.
static OCCUPE: Mutex<bool> = Mutex::new(false);

fn lire(t: &str) -> Vec<Vu> {
    let une = |l: &str| {
        let (ecran, reste) = l.split_once('\t')?;
        let v: Vec<i32> = reste.split('\t').map_while(|x| x.trim().parse().ok()).collect();
        let v: [i32; 7] = v.try_into().ok()?;
        Some(Vu { ecran: ecran.into(), travail: [v[0], v[1], v[2], v[3]], cadre: [v[4], v[5], v[6]] })
    };
    t.lines().filter_map(une).collect()
}
fn ecrire(v: &[Vu]) -> String {
    v.iter().map(|v| format!("{}\t{}\r\n", v.ecran, v.travail.iter().chain(&v.cadre).map(|n| n.to_string()).collect::<Vec<_>>().join("\t"))).collect()
}
/// Vrai si ça a changé.
fn retenir(tous: &mut Vec<Vu>, neuf: Vu) -> bool {
    if tous.contains(&neuf) {
        return false;
    }
    tous.retain(|v| v.ecran != neuf.ecran);
    tous.push(neuf);
    true
}
fn trouver(tous: &[Vu], ecran: &str, travail: [i32; 4]) -> Option<Cadre> {
    tous.iter().find(|v| v.ecran == ecran && v.travail == travail).map(|v| v.cadre)
}
fn ici(f: Fen) -> Option<(String, [i32; 4])> {
    let m = win::moniteur(f);
    let t = win::ecran(m)?.1;
    Some((win::nom_ecran(m), [t.left, t.top, t.right, t.bottom]))
}

/// D'après ce que Windows dit du menu : ses grands morceaux, et le titre de sa première liste.
/// `ligne` : la hauteur de la ligne de recherche. Elle reste vide quand Windows a coupé la sienne, et n'est pas toujours comptée dans les morceaux.
fn cadre(fenetre: RECT, morceaux: &[RECT], titre: Option<RECT>, ligne: i32) -> Option<Cadre> {
    let dedans = |r: &&RECT| r.right > r.left && r.bottom > r.top && (r.right - r.left) < (fenetre.right - fenetre.left) * 19 / 20;
    let grands: Vec<&RECT> = morceaux.iter().filter(dedans).filter(|r| r.right - r.left > ligne * 4).collect();
    let (g, d) = (grands.iter().map(|r| r.left).min()?, grands.iter().map(|r| r.right).max()?);
    let mut haut = grands.iter().map(|r| r.top).min()?;
    if let Some(t) = titre.filter(|t| t.bottom > t.top) {
        // Le titre est juste sous la ligne de recherche : collé au haut des morceaux, c'est qu'elle n'y est pas.
        if (t.top + t.bottom) / 2 - haut < ligne * 9 / 8 {
            haut -= ligne;
        }
    }
    let haut = haut.max(fenetre.top);
    (haut < fenetre.bottom).then_some([g, haut, d])
}

fn voile(f: Fen) -> bool {
    let mut v = 0u32;
    unsafe { DwmGetWindowAttribute(h(f), DWMWA_CLOAKED, &mut v as *mut _ as _, 4) }.is_ok() && v != 0
}
fn mesurer(f: Fen) -> windows::core::Result<Option<Cadre>> {
    unsafe {
        let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        if let Ok(b) = a.cast::<IUIAutomation2>() {
            let _ = b.SetConnectionTimeout(1000);
            let _ = b.SetTransactionTimeout(1000);
        }
        let demande = a.CreateCacheRequest()?;
        demande.SetAutomationElementMode(AutomationElementMode_None)?;
        demande.AddProperty(UIA_BoundingRectanglePropertyId)?;
        let e = a.ElementFromHandle(h(f))?;
        let tous = e.FindAllBuildCache(TreeScope_Children, &a.CreateTrueCondition()?, &demande)?;
        let morceaux: Vec<RECT> = (0..tous.Length()?).filter_map(|i| tous.GetElement(i).and_then(|x| x.CachedBoundingRectangle()).ok()).collect();
        let nomme = |nom: &str| {
            let c = a.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from(BSTR::from(nom))).ok()?;
            e.FindFirstBuildCache(TreeScope_Descendants, &c, &demande).ok()?.CachedBoundingRectangle().ok()
        };
        let fenetre = win::place(f).unwrap_or_default();
        let k = GetDpiForWindow(h(f)).max(96) as i32;
        Ok(cadre(fenetre, &morceaux, nomme("PinnedListHeaderText"), 64 * k / 96))
    }
}
/// Le menu Démarrer vient de passer devant : sa place est lue à part, sans le faire attendre.
pub fn regarder(donnees: &Path) {
    let f = n(unsafe { GetForegroundWindow() });
    if f == 0 || std::mem::replace(&mut *OCCUPE.lock().unwrap_or_else(|e| e.into_inner()), true) {
        return;
    }
    let fichier = donnees.join(FICHIER);
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        let _ = std::panic::catch_unwind(|| suivre(f, &fichier));
        *OCCUPE.lock().unwrap_or_else(|e| e.into_inner()) = false;
        ARRIVE.notify_all();
    });
}
fn suivre(f: Fen, fichier: &PathBuf) {
    let Some((ecran, travail)) = ici(f) else { return };
    let connu = {
        let mut v = VUS.lock().unwrap_or_else(|e| e.into_inner());
        trouver(v.get_or_insert_with(|| lire(&crate::base::lire_texte(fichier, 0).unwrap_or_default())), &ecran, travail).is_some()
    };
    // Déjà connu : on le laisse d'abord s'ouvrir. Sinon tout de suite, puis une fois en place.
    let attentes: &[u64] = if connu { &[450] } else { &[0, 30, 60, 120, 240, 450] };
    for a in attentes {
        std::thread::sleep(Duration::from_millis(*a));
        if voile(f) || n(unsafe { GetForegroundWindow() }) != f {
            return;
        }
        let Ok(Some(c)) = mesurer(f) else { continue };
        // Refermé pendant la mesure : elle ne vaut rien.
        if voile(f) {
            return;
        }
        let mut v = VUS.lock().unwrap_or_else(|e| e.into_inner());
        let tous = v.get_or_insert_with(Vec::new);
        if retenir(tous, Vu { ecran: ecran.clone(), travail, cadre: c }) {
            let _ = crate::base::poser(fichier, ecrire(tous).as_bytes());
        }
        drop(v);
        ARRIVE.notify_all();
    }
}
/// Le cadre du menu sur l'écran de cette fenêtre. Jamais vu : une mesure en route a un court instant pour finir.
pub fn place(f: HWND, donnees: &Path) -> Option<Cadre> {
    let (ecran, travail) = ici(n(f))?;
    let v = VUS.lock().unwrap_or_else(|e| e.into_inner());
    let en_route = || *OCCUPE.lock().unwrap_or_else(|e| e.into_inner());
    let absent = |v: &mut Option<Vec<Vu>>| {
        let tous = v.get_or_insert_with(|| lire(&crate::base::lire_texte(&donnees.join(FICHIER), 0).unwrap_or_default()));
        trouver(tous, &ecran, travail).is_none() && en_route()
    };
    let (v, _) = ARRIVE.wait_timeout_while(v, Duration::from_millis(120), absent).unwrap_or_else(|e| e.into_inner());
    trouver(v.as_ref()?, &ecran, travail)
}

#[cfg(test)]
mod essais {
    use super::*;
    fn r(left: i32, top: i32, right: i32, bottom: i32) -> RECT {
        RECT { left, top, right, bottom }
    }
    #[test]
    fn cadre_du_menu() {
        let f = r(0, 0, 2560, 1400);
        // La ligne de recherche vide n'est pas comptée : la première liste commence juste sous elle.
        assert_eq!(cadre(f, &[r(864, 590, 1696, 1326), r(864, 1326, 1696, 1388), r(0, 0, 0, 0)], Some(r(928, 620, 980, 640)), 64), Some([864, 526, 1696]));
        // Elle y est, ou l'on ne sait pas.
        assert_eq!(cadre(f, &[r(864, 526, 1696, 1388)], Some(r(928, 620, 980, 640)), 64), Some([864, 526, 1696]));
        assert_eq!(cadre(f, &[r(864, 526, 1696, 1388)], None, 64), Some([864, 526, 1696]));
        // Le bouton qui le ferme couvre tout l'écran, et un petit bouton ne dit rien.
        assert_eq!(cadre(f, &[f, r(20, 20, 60, 60), r(864, 526, 1696, 1388)], None, 64), Some([864, 526, 1696]));
        // Pas encore ouvert.
        assert_eq!(cadre(f, &[r(0, 0, 0, 0), f], None, 64), None);
    }
    #[test]
    fn retenu_par_ecran() {
        let v = |e: &str, haut: i32| Vu { ecran: e.into(), travail: [0, 0, 2560, 1400], cadre: [864, haut, 1696] };
        let mut tous = vec![];
        assert!(retenir(&mut tous, v("A", 526)) && retenir(&mut tous, v("B", 300)));
        assert!(!retenir(&mut tous, v("A", 526)), "rien de neuf à écrire");
        assert!(retenir(&mut tous, v("A", 500)));
        assert_eq!(lire(&ecrire(&tous)), tous);
        assert_eq!(trouver(&tous, "A", [0, 0, 2560, 1400]), Some([864, 500, 1696]));
        assert_eq!(trouver(&tous, "A", [0, 0, 1920, 1032]), None, "la taille de l'écran a changé");
        assert!(lire("abîmé\n\tA\t1\t2").is_empty());
    }
    /// Lit la place du vrai menu Démarrer, s'il est ouvert. Rien n'est ouvert ni changé.
    #[test]
    #[ignore]
    fn vrai_menu() {
        let d = std::env::temp_dir().join("opti-essai-menu.tsv");
        for _ in 0..200 {
            let f = n(unsafe { GetForegroundWindow() });
            let mut nom = 0;
            unsafe { windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId(h(f), Some(&mut nom)) };
            if crate::systeme::chemin_de(nom).is_some_and(|c| c.to_lowercase().ends_with("startmenuexperiencehost.exe")) {
                suivre(f, &d);
                println!("{:?}", crate::base::lire_texte(&d, 0));
                return;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        println!("personne ne l'a ouvert");
    }
}
