//! Les boutons de Windows dans une barre des tâches, et la place des logos entre eux. Tout en coordonnées de l'écran.
//! Sous Windows 11 ce ne sont pas des fenêtres : on les demande à l'accessibilité.
use crate::win::{h, place, Fen};
use windows::core::Interface;
use windows::Win32::Foundation::RECT;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::UI::Accessibility::*;

/// Loin : rien de connu.
pub const LOIN: i32 = i32::MAX;
pub const JAMAIS: i32 = i32::MIN;
#[derive(Clone, Debug, PartialEq)]
pub struct Reperes {
    pub horloge: i32,
    /// Du bouton Démarrer au dernier programme.
    pub debut: i32,
    pub fin: i32,
    pub widgets: i32,
    pub demarrer: Option<(i32, i32)>,
    /// Les widgets, quand Windows les met à côté de l'horloge.
    pub meteo: i32,
    /// Où était la barre.
    pub barre: RECT,
    /// Où il y a un bouton : gauche, droite.
    pub prises: Vec<(i32, i32)>,
}
impl Default for Reperes {
    fn default() -> Self {
        Reperes { horloge: LOIN, debut: LOIN, fin: JAMAIS, widgets: JAMAIS, demarrer: None, meteo: LOIN, barre: RECT::default(), prises: vec![] }
    }
}
impl Reperes {
    fn ajouter(&mut self, classe: &str, nom: &str, gauche: i32, droite: i32, milieu: i32) {
        if droite <= gauche {
            return;
        }
        if classe.starts_with("SystemTray.") && !classe.ends_with("Frame") || classe == "ClockButton" {
            self.horloge = self.horloge.min(gauche);
        } else if nom == "WidgetsButton" {
            if droite < milieu { self.widgets = droite } else { self.meteo = gauche }
        } else if classe == "ToggleButton" || classe.starts_with("Taskbar.") && nom != "TaskbarFrame" {
            self.debut = self.debut.min(gauche);
            self.fin = self.fin.max(droite);
        } else {
            return;
        }
        if nom == "StartButton" {
            self.demarrer = Some((gauche, droite));
        }
        self.prises.push((gauche, droite));
    }
    /// Les mêmes boutons au même endroit.
    pub fn pareil(&self, r: &Reperes) -> bool {
        self.horloge == r.horloge && self.widgets == r.widgets && self.meteo == r.meteo && self.demarrer.map(|d| d.0) == r.demarrer.map(|d| d.0) && self.prises == r.prises
    }
    /// Démarrer est au bout de la barre : un programme de plus ne le déplace pas.
    pub fn au_bord(&self) -> bool {
        self.demarrer.is_none_or(|(g, d)| g - self.barre.left < d - g || self.barre.right - d < d - g)
    }
    /// Menu Démarrer ouvert, Windows répond que la barre n'a plus aucun bouton. Tant qu'elle n'a pas bougé, ils sont là où on les a vus :
    /// sinon les logos partiraient près de l'horloge, puis reviendraient à la fermeture du menu.
    pub fn garder(self, avant: Option<&Reperes>) -> Reperes {
        match avant {
            Some(a) if a.barre == self.barre && self.prises.is_empty() => a.clone(),
            _ => self,
        }
    }
}
/// Quelques boutons d'une barre et leur place : Démarrer, le dernier programme, les widgets et la première icône près de l'horloge.
/// Ajouter, retirer ou élargir un programme déplace au moins l'un d'eux, sauf si Démarrer est au bout de la barre. Les regarder coûte trente fois moins que de redemander toute la barre.
#[derive(Default)]
pub struct Temoins(Vec<(IUIAutomationElement, i32, i32)>);
impl Temoins {
    /// Aucun bouton n'a été vu, par exemple parce que le menu Démarrer est ouvert.
    pub fn aucun(&self) -> bool {
        self.0.is_empty()
    }
}
/// Les places à surveiller parmi tous les boutons vus.
fn temoins(r: &Reperes) -> Vec<usize> {
    let un = |f: &dyn Fn(&(i32, i32)) -> bool| r.prises.iter().position(f);
    let mut v: Vec<usize> = [un(&|p| Some(*p) == r.demarrer), un(&|p| p.0 == r.debut), un(&|p| p.1 == r.fin), un(&|p| p.0 == r.horloge), un(&|p| p.0 == r.meteo), un(&|p| p.1 == r.widgets)].into_iter().flatten().collect();
    v.sort_unstable();
    v.dedup();
    v
}
/// Demande les boutons d'une barre à Windows. Un seul par fil : il le garde.
pub struct Lecteur {
    a: IUIAutomation,
    demande: IUIAutomationCacheRequest,
    place: IUIAutomationCacheRequest,
    tout: IUIAutomationCondition,
}
impl Lecteur {
    pub fn neuf() -> windows::core::Result<Lecteur> {
        unsafe {
            let a: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            // Un Explorateur bloqué ne doit pas bloquer la suite.
            if let Ok(b) = a.cast::<IUIAutomation2>() {
                let _ = b.SetConnectionTimeout(3000);
                let _ = b.SetTransactionTimeout(5000);
            }
            let (demande, place) = (a.CreateCacheRequest()?, a.CreateCacheRequest()?);
            place.AddProperty(UIA_BoundingRectanglePropertyId)?;
            for p in [UIA_ClassNamePropertyId, UIA_AutomationIdPropertyId, UIA_BoundingRectanglePropertyId] {
                demande.AddProperty(p)?;
            }
            let tout = a.CreateTrueCondition()?;
            Ok(Lecteur { a, demande, place, tout })
        }
    }
    pub fn lire(&self, barre: Fen) -> windows::core::Result<(Reperes, Temoins)> {
        let b = place(barre).unwrap_or_default();
        let mut r = Reperes { barre: b, ..Default::default() };
        let mut boutons = vec![]; // un par place prise
        unsafe {
            let tous = self.a.ElementFromHandle(h(barre))?.FindAllBuildCache(TreeScope_Descendants, &self.tout, &self.demande)?;
            for i in 0..tous.Length()? {
                let e = tous.GetElement(i)?;
                let p = e.CachedBoundingRectangle()?;
                if p.right > p.left && p.bottom > p.top {
                    r.ajouter(&e.CachedClassName().unwrap_or_default().to_string(), &e.CachedAutomationId().unwrap_or_default().to_string(), p.left, p.right, (b.left + b.right) / 2);
                    if r.prises.len() > boutons.len() {
                        boutons.push(e);
                    }
                }
            }
        }
        let t = temoins(&r).into_iter().map(|i| (boutons[i].clone(), r.prises[i].0, r.prises[i].1)).collect();
        Ok((r, Temoins(t)))
    }
    /// Ces boutons sont-ils encore là où on les a vus ? Non si Windows ne sait plus le dire.
    pub fn immobiles(&self, t: &Temoins) -> bool {
        t.0.iter().all(|(e, gauche, droite)| unsafe { e.BuildUpdatedCache(&self.place).and_then(|e| e.CachedBoundingRectangle()) }.is_ok_and(|p| p.bottom > p.top && (p.left, p.right) == (*gauche, *droite)))
    }
}

/// Bord gauche des logos : contre l'horloge (`droite`), ou là où c'est demandé si la place est libre.
/// `decalage` : de combien ils s'en éloignent, sans jamais passer sur un bouton.
pub fn position(barre: RECT, r: &Reperes, droite: i32, largeur: i32, marge: i32, place: &str, decalage: i32) -> i32 {
    let horloge = droite - largeur - marge;
    if place == "debut" && r.debut != LOIN {
        let (debut, fin) = (barre.left.max(r.widgets) + 2 * marge, r.debut - marge - largeur);
        if debut <= fin {
            return debut.saturating_add(decalage).min(fin);
        }
    }
    if place == "demarrer" {
        if let Some(x) = contre_demarrer(barre, r, droite, largeur, marge, decalage) {
            return x;
        }
    }
    if place != "horloge" {
        return horloge; // pas de place là où c'est demandé
    }
    let libre = r.prises.iter().filter(|p| p.0 < horloge + largeur).map(|p| p.1).chain([barre.left]).max().unwrap_or_default() + marge;
    horloge.saturating_sub(decalage).max(horloge.min(libre))
}
/// La place libre la plus proche du bouton Démarrer : à sa gauche, ou, s'il est au bord de l'écran, après la dernière application (avant elle s'il est tout à droite).
fn contre_demarrer(barre: RECT, r: &Reperes, droite: i32, largeur: i32, marge: i32, decalage: i32) -> Option<i32> {
    let (g, d) = r.demarrer.unwrap_or((r.debut, r.debut));
    if g == LOIN {
        return None;
    }
    // Dans une langue écrite de droite à gauche, l'horloge est de l'autre côté.
    let fin = if droite > g { droite } else { barre.right };
    let mut prises: Vec<(i32, i32)> = r.prises.iter().filter(|p| p.0 < fin && p.1 > barre.left).copied().collect();
    prises.sort_by_key(|p| p.0);
    prises.push((fin, fin));
    let (mut libre, mut mieux) = (barre.left, None::<(i32, i32)>);
    for (apres, bout) in prises {
        let avant = libre;
        libre = libre.max(bout);
        if apres - avant < largeur + 2 * marge {
            continue;
        }
        let a_gauche = apres <= g;
        let loin = if a_gauche { g - apres } else { avant - d };
        if loin < 0 || mieux.is_some_and(|m| loin >= m.0) {
            continue;
        }
        mieux = Some((loin, if a_gauche { (apres - marge - largeur).saturating_sub(decalage).max(avant + marge) } else { (avant + marge).saturating_add(decalage).min(apres - marge - largeur) }));
    }
    mieux.map(|m| m.1)
}
/// Bord gauche de la zone de l'horloge. `zone` : ce que Windows annonce. Sur certains PC, ses icônes dépassent à gauche, surtout avec une barre plus
/// haute ou des icônes écartées : on s'arrête à la première qu'on voit. Rien de connu : la place d'une horloge.
pub fn bord(barre: RECT, zone: i32, premiere: i32, secours: i32) -> i32 {
    let dedans = |x: &i32| *x > barre.left && *x < barre.right;
    [zone, premiere].into_iter().filter(dedans).min().unwrap_or(barre.right - secours)
}

#[cfg(test)]
mod essais {
    use super::*;
    const BOUTON: &str = "Taskbar.TaskListButtonAutomationPeer";
    type B = (&'static str, &'static str, i32, i32);
    const CADRE: [B; 6] = [("Taskbar.TaskbarFrameAutomationPeer", "TaskbarFrame", 0, 1920), ("SystemTray.OmniButton", "", 1830, 1908), ("SystemTray.NormalButton", "", 1442, 1500), ("ToggleButton", "StartButton", 458, 503), (BOUTON, "a", 503, 547), (BOUTON, "b", 547, 1384)];
    const ECRAN: RECT = RECT { left: 0, top: 1032, right: 1920, bottom: 1080 };
    fn r(b: &[B]) -> Reperes {
        let mut r = Reperes::default();
        for x in b {
            r.ajouter(x.0, x.1, x.2, x.3, 960);
        }
        r
    }
    fn plus(b: B) -> Reperes {
        r(&[&CADRE[..], &[b]].concat())
    }
    fn ou(r: &Reperes, place: &str, decalage: i32) -> i32 {
        position(ECRAN, r, 1442, 132, 4, place, decalage)
    }
    fn demarrer(g: i32, d: i32, reste: &[(i32, i32)]) -> Reperes {
        let mut r = Reperes::default();
        r.ajouter("ToggleButton", "StartButton", g, d, 960);
        for b in reste {
            r.ajouter(BOUTON, "a", b.0, b.1, 960);
        }
        r
    }
    /// Une barre centrée avec n applications : Démarrer part vers la gauche à chaque nouvelle fenêtre.
    fn centree(n: i32) -> Reperes {
        let x = (960.0 - (45 + 44 * n) as f64 / 2.0).round_ties_even() as i32;
        let mut r = demarrer(x, x + 45, &(0..n).map(|i| (x + 45 + 44 * i, x + 89 + 44 * i)).collect::<Vec<_>>());
        r.ajouter("SystemTray.OmniButton", "", 1442, 1908, 960);
        r
    }
    #[test]
    fn boutons() {
        let l = r(&CADRE);
        assert_eq!((l.debut, l.fin, l.horloge), (458, 1384, 1442));
        assert_eq!(plus(("SystemTray.SystemTrayFrame", "", 10, 1908)).horloge, 1442, "le cadre de toute la zone n'est pas une icône");
        let b = |z, p| bord(ECRAN, z, p, 100);
        assert_eq!([b(1442, 1380), b(1442, 1442), b(1442, 1500), b(1442, LOIN), b(0, 1380), b(0, LOIN)], [1380, 1442, 1442, 1442, 1380, 1820]);
        // Menu Démarrer ouvert : Windows ne montre plus aucun bouton.
        let en = |mut r: Reperes, left| {
            r.barre = RECT { left, right: 1920, ..Default::default() };
            r
        };
        let vus = en(r(&CADRE), 0);
        assert_eq!(en(r(&[]), 0).garder(Some(&vus)), vus);
        assert!(en(r(&[]), 5).garder(Some(&vus)).prises.is_empty() && en(r(&[]), 0).garder(None).prises.is_empty());
        assert!(centree(3).pareil(&centree(3)) && !centree(3).pareil(&centree(4)));
        let m = plus(("ToggleButton", "WidgetsButton", 1392, 1440));
        assert_eq!((m.meteo, m.widgets, m.fin), (1392, JAMAIS, 1384), "la météo près de l'horloge");
    }
    #[test]
    fn coup_d_oeil() {
        let vus = |r: &Reperes| temoins(r).into_iter().map(|i| r.prises[i]).collect::<Vec<_>>();
        assert_eq!(vus(&r(&CADRE)), [(1442, 1500), (458, 503), (547, 1384)], "l'horloge, Démarrer et le dernier programme");
        assert_eq!(vus(&plus(("ToggleButton", "WidgetsButton", 1392, 1440))).last(), Some(&(1392, 1440)), "et la météo");
        assert!(vus(&r(&[])).is_empty() && Temoins::default().aucun());
        // Barre centrée : un programme de plus ou de moins déplace Démarrer. Au bout de la barre, il ne bouge pas : il faut tout remesurer plus souvent.
        for n in 0..=20 {
            assert!(vus(&centree(n)).contains(&centree(n).demarrer.unwrap()) && centree(n).demarrer != centree(n + 1).demarrer, "{n}");
        }
        let en = |mut r: Reperes| {
            r.barre = ECRAN;
            r.au_bord()
        };
        assert_eq!([en(centree(5)), en(demarrer(6, 50, &[(50, 700)])), en(demarrer(1870, 1915, &[])), en(r(&[]))], [false, true, true, true]);
    }
    #[test]
    fn places() {
        let (libre, meteo, calee) = (r(&CADRE), plus(("ToggleButton", "WidgetsButton", 0, 150)), demarrer(6, 50, &[(50, 700)]));
        assert_eq!([ou(&libre, "horloge", 0), ou(&libre, "debut", 0), ou(&meteo, "debut", 0)], [1306, 8, 158]);
        assert_eq!([ou(&calee, "debut", 0), position(ECRAN, &libre, 1442, 460, 4, "debut", 0), ou(&r(&[]), "debut", 0)], [1306, 978, 1306], "pas de place à gauche");
        for n in 0..=20 {
            let c = centree(n);
            assert_eq!(c.demarrer.unwrap().0 - ou(&c, "demarrer", 0) - 132, 4, "toujours collés à Démarrer, avec {n} applications");
        }
        assert_eq!([ou(&demarrer(60, 105, &[(105, 1250)]), "demarrer", 0), ou(&demarrer(60, 105, &[(105, 1400)]), "demarrer", 0)], [1254, 1306], "barre pleine");
        assert_eq!([ou(&calee, "demarrer", 0), ou(&demarrer(6, 50, &[(50, 744)]), "demarrer", 0), ou(&demarrer(6, 50, &[]), "demarrer", 0)], [704, 748, 54], "Démarrer à gauche");
        let droitier = r(&[("SystemTray.OmniButton", "", 12, 400), (BOUTON, "a", 1200, 1244), (BOUTON, "b", 1244, 1870), ("ToggleButton", "StartButton", 1870, 1915)]);
        assert_eq!([0, 100].map(|d| position(ECRAN, &droitier, 12, 132, 4, "demarrer", d)), [1064, 964], "horloge à gauche");
        assert_eq!(ou(&demarrer(900, 945, &[(700, 900), (945, 1000)]), "demarrer", 0), 1004);
        assert_eq!([ou(&r(&[("ToggleButton", "", 458, 503), (BOUTON, "a", 503, 900)]), "demarrer", 0), ou(&r(&[]), "demarrer", 0)], [322, 1306], "sans son nom");
        assert_eq!([ou(&libre, "demarrer", 50), ou(&meteo, "demarrer", 5000), ou(&libre, "demarrer", 5000)], [272, 154, 4]);
        assert_eq!([ou(&libre, "debut", 60), ou(&libre, "debut", 5000)], [68, 322]);
        let peu = centree(5);
        assert_eq!([ou(&peu, "horloge", 40), ou(&peu, "horloge", 5000), ou(&libre, "horloge", 40)], [1266, peu.fin + 4, 1306]);
        assert_eq!([ou(&calee, "debut", 90), ou(&r(&[]), "demarrer", 90)], [1306, 1306], "pas la place demandée : le déplacement ne compte pas");
    }
    #[test]
    fn jamais_sur_un_bouton() {
        for n in 0..=24 {
            let c = centree(n);
            for p in ["debut", "demarrer", "horloge"] {
                for d in [0, 7, 60, 333, 900, i32::MAX] {
                    for l in [44, 132, 300] {
                        let x = position(ECRAN, &c, 1442, l, 4, p, d);
                        let touche = c.prises.iter().any(|b| x < b.1 && x + l > b.0);
                        assert!(x >= 0 && x + l <= 1442 && (!touche || x == 1442 - l - 4), "{n} {p} {d} {l} : {x}");
                    }
                }
            }
        }
    }
}
