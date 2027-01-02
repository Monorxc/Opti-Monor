//! Où s'ouvre la recherche : à la place du menu Démarrer d'où l'on tape, ou là où la personne l'a laissée.
use super::{CHOIX, HAUT, LARGE, MARGE, SEUL};
use crate::donnees::Dossier;
use serde_json::{json, Value};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::HiDpi::*;

/// Dans `recherche.json`.
pub const CLE: &str = "Place";
/// Entre le verre et le bord de l'écran.
const BORD: f32 = 8.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Ecran {
    /// Le même d'un démarrage à l'autre.
    pub id: String,
    /// La place laissée aux fenêtres.
    pub travail: RECT,
    pub k: f32,
}
impl Ecran {
    pub fn de(m: HMONITOR) -> Ecran {
        let mut i = MONITORINFOEXW { monitorInfo: MONITORINFO { cbSize: size_of::<MONITORINFOEXW>() as u32, ..Default::default() }, ..Default::default() };
        let mut a = DISPLAY_DEVICEW { cb: size_of::<DISPLAY_DEVICEW>() as u32, ..Default::default() };
        let (mut dx, mut dy) = (96, 96);
        unsafe {
            let _ = GetMonitorInfoW(m, &mut i.monitorInfo);
            const NOM_COMPLET: u32 = 1;
            let _ = EnumDisplayDevicesW(PCWSTR(i.szDevice.as_ptr()), 0, &mut a, NOM_COMPLET);
            let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        }
        let texte = |t: &[u16]| String::from_utf16_lossy(t.split(|c| *c == 0).next().unwrap_or_default());
        let id = Some(texte(&a.DeviceID)).filter(|s| !s.is_empty()).unwrap_or_else(|| texte(&i.szDevice));
        Ecran { id, travail: i.monitorInfo.rcWork, k: dx as f32 / 96.0 }
    }
    pub fn tous() -> Vec<Ecran> {
        extern "system" fn un(m: HMONITOR, _: HDC, _: *mut RECT, v: LPARAM) -> BOOL {
            unsafe { &mut *(v.0 as *mut Vec<Ecran>) }.push(Ecran::de(m));
            true.into()
        }
        let mut v: Vec<Ecran> = vec![];
        let _ = unsafe { EnumDisplayMonitors(None, None, Some(un), LPARAM(&mut v as *mut _ as isize)) };
        v
    }
}

/// Choisie en faisant glisser la fenêtre : le milieu du haut du verre, en part de l'écran. Elle va ainsi sur un écran d'une autre taille.
#[derive(Clone, Debug, PartialEq)]
pub struct Gardee {
    pub x: f32,
    pub y: f32,
    /// Seulement si elle a été posée sur un autre écran que celui où elle s'était ouverte : elle y retourne à chaque fois.
    pub ecran: Option<String>,
}
impl Gardee {
    pub fn lire(v: &Value) -> Option<Gardee> {
        let n = |c: &str| v[c].as_f64().map(|n| n as f32).filter(|n| (0.0..=1.0).contains(n));
        Some(Gardee { x: n("X")?, y: n("Y")?, ecran: v["Ecran"].as_str().filter(|s| !s.is_empty()).map(String::from) })
    }
    pub fn json(&self) -> Value {
        let rond = |n: f32| (n as f64 * 10_000.0).round() / 10_000.0;
        json!({ "X": rond(self.x), "Y": rond(self.y), "Ecran": self.ecran })
    }
    pub fn nouvelle(haut: (f32, f32), e: &Ecran, ouverte_sur: &str) -> Gardee {
        let r = e.travail;
        let part = |n: f32, a: i32, b: i32| ((n - a as f32) / (b - a).max(1) as f32).clamp(0.0, 1.0);
        Gardee { x: part(haut.0, r.left, r.right), y: part(haut.1, r.top, r.bottom), ecran: (e.id != ouverte_sur).then(|| e.id.clone()) }
    }
    pub fn haut(&self, r: RECT) -> (f32, f32) {
        (r.left as f32 + self.x * (r.right - r.left) as f32, r.top as f32 + self.y * (r.bottom - r.top) as f32)
    }
}

/// Un choix de `recherche.json`, sans toucher aux autres.
pub fn choix(d: &Dossier, cle: &str, v: Option<Value>) -> std::io::Result<()> {
    let mut tout = d.lire(CHOIX).as_object().cloned().unwrap_or_default();
    match v {
        Some(v) => _ = tout.insert(cle.into(), v),
        None => _ = tout.remove(cle),
    }
    d.ecrire(CHOIX, &Value::Object(tout))
}
/// Rien : de nouveau à la place du menu Démarrer.
pub fn garder(d: &Dossier, g: Option<&Gardee>) -> std::io::Result<()> {
    choix(d, CLE, g.map(Gardee::json))
}

/// Le cadre du menu Démarrer, mesuré par Batteries.exe pendant qu'il était ouvert : gauche, haut, droite.
pub fn menu(t: &str) -> Option<[i32; 3]> {
    let v: Vec<i32> = t.split(',').map_while(|n| n.trim().parse().ok()).collect();
    v.try_into().ok().filter(|m: &[i32; 3]| m[2] > m[0])
}

/// La fenêtre, en pixels, et l'échelle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub x: i32,
    pub y: i32,
    pub l: i32,
    pub h: i32,
    pub k: f32,
    /// Tout en bas de l'écran, la fenêtre s'arrête au bord et le verre commence plus bas dedans : il remonte quand les résultats ont besoin de place.
    pub decale: f32,
}
/// Le menu Démarrer de Windows 11 tant qu'il n'a pas été mesuré : posé 12 points au-dessus de la barre, haut de 866 quand l'écran le permet.
fn devine(r: RECT, k: f32, a_gauche: bool) -> (f32, f32) {
    let (bord, demi) = (12.0 * k, 417.0 * k);
    let x = if a_gauche { r.left as f32 + bord + demi } else { (r.left + r.right) as f32 / 2.0 };
    (x, (r.bottom as f32 - bord - 866.0 * k).max(r.top as f32 + bord))
}
/// `haut` : le milieu du haut du verre.
/// Sur un petit écran, tout rapetisse plutôt que de dépasser.
pub fn poser(r: RECT, k: f32, (cx, y): (f32, f32)) -> Pose {
    let (el, eh) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
    let k = k.min(el / (LARGE + 24.0)).min(eh / (HAUT + 24.0));
    let (l, h) = ((LARGE + 2.0 * MARGE) * k, (HAUT + 2.0 * MARGE) * k);
    let (demi, bord) = (LARGE * k / 2.0, BORD * k);
    let cx = cx.clamp(r.left as f32 + demi + bord, r.right as f32 - demi - bord);
    // Au moins la ligne où l'on écrit reste sur l'écran.
    let y = y.clamp(r.top as f32 + bord, r.bottom as f32 - SEUL * k - bord);
    let fen = y.min(r.bottom as f32 - HAUT * k - bord);
    Pose { x: (cx - l / 2.0).round() as i32, y: (fen - MARGE * k).round() as i32, l: l.round() as i32, h: h.round() as i32, k, decale: (y - fen).round() }
}
/// Où elle s'ouvre, et sur quel écran.
pub fn choisir(ici: &Ecran, tous: impl FnOnce() -> Vec<Ecran>, gardee: Option<Gardee>, menu: Option<[i32; 3]>, a_gauche: bool) -> Pose {
    if let Some(g) = gardee {
        // Débranché : elle s'ouvre ici, au même endroit.
        let e = g.ecran.as_ref().filter(|id| **id != ici.id).and_then(|id| tous().into_iter().find(|e| e.id == *id)).unwrap_or_else(|| ici.clone());
        return poser(e.travail, e.k, g.haut(e.travail));
    }
    let r = ici.travail;
    let menu = menu.map(|[g, h, d]| ((g + d) as f32 / 2.0, h as f32)).filter(|(x, y)| (r.left as f32..r.right as f32).contains(x) && (r.top as f32..r.bottom as f32).contains(y));
    poser(r, ici.k, menu.unwrap_or_else(|| devine(r, ici.k, a_gauche)))
}

#[cfg(test)]
mod essais {
    use super::*;
    fn ecran(id: &str, l: i32, t: i32, r: i32, b: i32, k: f32) -> Ecran {
        Ecran { id: id.into(), travail: RECT { left: l, top: t, right: r, bottom: b }, k }
    }
    /// Le haut du verre, sur l'écran.
    fn verre(p: Pose) -> (i32, i32) {
        (p.x + p.l / 2, p.y + (MARGE * p.k).round() as i32 + p.decale as i32)
    }
    #[test]
    fn sans_rien_savoir() {
        let sans = |e: &Ecran, a_gauche| choisir(e, Vec::new, None, None, a_gauche);
        // Le menu Démarrer mesuré sur une photo d'écran : 866 de haut, une barre de 40.
        assert_eq!(verre(sans(&ecran("A", 0, 0, 2560, 1400, 1.0), false)), (1280, 522));
        assert_eq!(verre(sans(&ecran("A", 0, 0, 2560, 1400, 1.0), true)), (429, 522));
        let p = sans(&ecran("A", 1920, 0, 1920 + 3840, 2100, 1.5), false);
        assert_eq!((p.k, p.l, p.h, p.decale), (1.5, 1050, 840, 0.0));
        assert_eq!(verre(p), (1920 + 1920, 783));
        // Un petit écran : le verre tient dedans, seule l'ombre peut dépasser.
        let p = sans(&ecran("A", 0, 0, 800, 480, 1.0), false);
        assert!(p.k < 1.0 && p.y as f32 + MARGE * p.k >= -1.0 && (p.y + p.h) as f32 - MARGE * p.k <= 481.0);
    }
    #[test]
    fn a_la_place_du_menu_demarrer() {
        let e = ecran("A", 0, 0, 2560, 1400, 1.0);
        let rien = || panic!("les autres écrans ne servent à rien ici");
        assert_eq!(verre(choisir(&e, rien, None, menu("863,520,1697"), false)), (1280, 520));
        // Une barre à gauche : le menu aussi. La fenêtre suit, sans sortir de l'écran.
        assert_eq!(verre(choisir(&e, rien, None, menu("12,520,846"), false)), (429, 520));
        assert_eq!(verre(choisir(&e, rien, None, menu("0,520,300"), false)).0, 318);
        // Mesuré sur un autre écran, ou illisible : deviné.
        let devinee = choisir(&e, rien, None, None, false);
        for t in ["-1500,300,-700", "863,520", "", "a,b,c", "900,520,900"] {
            assert_eq!(choisir(&e, rien, None, menu(t), false), devinee, "{t}");
        }
    }
    #[test]
    fn la_ou_elle_a_ete_laissee() {
        let (a, b) = (ecran("A", 0, 0, 2560, 1400, 1.0), ecran("B", -1920, 0, 0, 1032, 1.0));
        let tous = || vec![a.clone(), b.clone()];
        let g = Gardee::nouvelle((640.0, 140.0), &a, "A");
        assert_eq!(g.ecran, None);
        assert_eq!(Gardee::lire(&g.json()), Some(g.clone()));
        assert_eq!(verre(choisir(&a, tous, Some(g.clone()), menu("863,520,1697"), false)), (640, 140), "le menu Démarrer ne compte plus");
        assert_eq!(verre(choisir(&b, tous, Some(g), None, false)), (-1920 + 480, 103), "au même endroit de l'autre écran");
        // Posée sur l'autre écran : elle y retourne, et s'ouvre ici s'il est débranché.
        let g = Gardee::nouvelle((-960.0, 516.0), &b, "A");
        assert_eq!(g.ecran.as_deref(), Some("B"));
        assert_eq!(verre(choisir(&a, tous, Some(g.clone()), None, false)).0, -960);
        assert_eq!(verre(choisir(&a, || vec![a.clone()], Some(g), None, false)), (1280, 700));
        // Un fichier abîmé ne compte pas.
        for v in [json!(null), json!({"X": 0.5}), json!({"X": 7, "Y": 0.2}), json!("x")] {
            assert_eq!(Gardee::lire(&v), None);
        }
    }
    #[test]
    fn tout_en_bas_et_dehors() {
        let r = RECT { left: 0, top: 0, right: 2560, bottom: 1400 };
        let p = poser(r, 1.0, (1280.0, 1390.0));
        assert_eq!(verre(p).1, 1400 - SEUL as i32 - 8, "la ligne où l'on écrit reste visible");
        assert_eq!(p.y + p.h - MARGE as i32, 1400 - 8, "la fenêtre entière tient au-dessus du bord");
        assert!(p.decale > 0.0 && p.decale <= HAUT - SEUL);
        assert_eq!(verre(poser(r, 1.0, (-900.0, -50.0))), (318, 8));
        assert_eq!(verre(poser(r, 1.0, (9000.0, 300.0))), (2560 - 318, 300));
    }
    #[test]
    fn vrais_ecrans() {
        let v = Ecran::tous();
        assert!(v.iter().all(|e| !e.id.is_empty() && e.travail.right > e.travail.left && e.k >= 1.0), "{v:?}");
    }
}
