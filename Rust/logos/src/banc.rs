//! Les logos devant un faux Explorateur, dans son propre programme et sur un bureau invisible, avec de vrais noms d'accessibilité. Il compte ce qu'on lui demande.
//! Un seul scénario à la fois : `Batteries.exe` refuse d'être ouvert deux fois.
//! `OPTI_EXES` : les programmes à comparer (nom=chemin;nom=chemin). Une barre qui bouge sans prévenir, un menu ouvert, une barre de plus, un Explorateur gelé ou relancé.
use crate::base::{large, maintenant, p};
use crate::systeme::attendre;
use crate::win::{dedans, h, n, place, visible, Fen};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};
use windows::core::{implement, w, IUnknown, PWSTR, Result as R};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::CreateSolidBrush;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::StationsAndDesktops::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static NOMS: AtomicU32 = AtomicU32::new(0); // demandes de nom à l'horloge : une par mesure entière
static PLACES: AtomicU32 = AtomicU32::new(0); // demandes de place, tous boutons
static BARRE: AtomicU32 = AtomicU32::new(0);
const C_NOMS: u32 = 0x9001;
const C_PLACES: u32 = 0x9002;
const C_BARRE: u32 = 0x9003;
const C_GELER: u32 = 0x9004;
const C_POSER: u32 = 0x9005; // sorte, x | l << 16
const C_OTER: u32 = 0x9006;
const C_BARRE2: u32 = 0x9007;

#[implement(IRawElementProviderSimple)]
struct Bouton(isize);
impl IRawElementProviderSimple_Impl for Bouton_Impl {
    fn ProviderOptions(&self) -> R<ProviderOptions> {
        Ok(ProviderOptions_ServerSideProvider)
    }
    fn GetPatternProvider(&self, _: UIA_PATTERN_ID) -> R<IUnknown> {
        Err(windows::core::Error::empty())
    }
    fn GetPropertyValue(&self, id: UIA_PROPERTY_ID) -> R<VARIANT> {
        let sorte = unsafe { GetDlgCtrlID(h(self.0)) };
        if id == UIA_AutomationIdPropertyId {
            if sorte == 3 {
                NOMS.fetch_add(1, Relaxed);
            }
            return Ok(VARIANT::from(match sorte { 1 => "StartButton", 4 => "WidgetsButton", _ => "bouton" }));
        }
        if id == UIA_BoundingRectanglePropertyId {
            PLACES.fetch_add(1, Relaxed);
        }
        Ok(VARIANT::default())
    }
    fn HostRawElementProvider(&self) -> R<IRawElementProviderSimple> {
        unsafe { UiaHostProviderFromHwnd(h(self.0)) }
    }
}
const SORTES: [&str; 5] = ["", "ToggleButton", "Taskbar.Bouton", "SystemTray.NormalButton", "ToggleButton"];
unsafe extern "system" fn proc(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_GETOBJECT if l.0 as i32 == UiaRootObjectId => {
            if GetDlgCtrlID(f) > 0 && !GetParent(f).unwrap_or_default().is_invalid() {
                let b: IRawElementProviderSimple = Bouton(n(f)).into();
                return UiaReturnRawElementProvider(f, w, l, &b);
            }
            BARRE.fetch_add(1, Relaxed);
            DefWindowProcW(f, m, w, l)
        }
        C_NOMS => LRESULT(NOMS.load(Relaxed) as isize),
        C_PLACES => LRESULT(PLACES.load(Relaxed) as isize),
        C_BARRE => LRESULT(BARRE.load(Relaxed) as isize),
        C_GELER => {
            std::thread::sleep(Duration::from_millis(w.0 as u64));
            LRESULT(1)
        }
        C_POSER => LRESULT(fen(SORTES[w.0], Some(n(f)), (l.0 & 0xFFFF) as i32, 0, (l.0 >> 16) as i32, 48, w.0 as isize)),
        C_OTER => {
            let _ = DestroyWindow(h(w.0 as isize));
            LRESULT(1)
        }
        C_BARRE2 => {
            let b = fen("Shell_SecondaryTrayWnd", None, 0, l.0 as i32, w.0 as i32, 48, 0);
            for (s, x, l) in [(1, 800, 45), (2, 845, 44), (3, w.0 as i32 - 200, 200)] {
                fen(SORTES[s], Some(b), x, 0, l, 48, s as isize);
            }
            LRESULT(b)
        }
        WM_COPYDATA => LRESULT(1),
        _ => DefWindowProcW(f, m, w, l),
    }
}
fn fen(classe: &str, parent: Option<Fen>, x: i32, y: i32, l: i32, t: i32, sorte: isize) -> Fen {
    unsafe {
        let c = large(classe);
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(proc), hInstance: GetModuleHandleW(None).unwrap().into(), hbrBackground: CreateSolidBrush(COLORREF(0x1C1C1C)), lpszClassName: p(&c), ..Default::default() });
        let style = if parent.is_some() { WS_CHILD } else { WS_POPUP } | WS_VISIBLE;
        n(CreateWindowExW(WS_EX_TOOLWINDOW, p(&c), w!(""), style, x, y, l, t, parent.map(h), (sorte > 0).then(|| HMENU(sorte as _)), Some(GetModuleHandleW(None).unwrap().into()), None).unwrap())
    }
}
/// Le faux Explorateur : seulement lancé par `banc`, sur le bureau invisible.
#[test]
#[ignore]
fn faux_explorateur() {
    let Ok(plan) = std::env::var("OPTI_FAUX") else { return };
    crate::barre::net();
    unsafe {
        let (l, t) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let f = fen("Shell_TrayWnd", None, 0, t - 48, l, 48, 0);
        for b in plan.split(' ').filter(|b| !b.is_empty()) {
            let v: Vec<i32> = b.split(',').map(|x| x.parse().unwrap()).collect();
            let x = if v[1] < 0 { l + v[1] } else { v[1] };
            if v[0] == 0 { fen("TrayNotifyWnd", Some(f), x, 0, v[2], 48, 0) } else { fen(SORTES[v[0] as usize], Some(f), x, 0, v[2], 48, v[0] as isize) };
        }
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).0 > 0 {
            DispatchMessageW(&m);
        }
    }
}

struct Banc {
    nom: String,
    racine: PathBuf,
    exp: PROCESS_INFORMATION,
    bat: PROCESS_INFORMATION,
    barre: Fen,
    debut: Instant,
}
fn lancer(nom: &str, mots: &str) -> PROCESS_INFORMATION {
    let (mut ici, mut mots) = (large(nom), large(mots));
    let d = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, lpDesktop: PWSTR(ici.as_mut_ptr()), ..Default::default() };
    let mut l = PROCESS_INFORMATION::default();
    unsafe { CreateProcessW(None, Some(PWSTR(mots.as_mut_ptr())), None, None, false, CREATE_NO_WINDOW, None, None, &d, &mut l).unwrap() };
    l
}
fn explorateur(nom: &str, plan: &str) -> (PROCESS_INFORMATION, Fen) {
    std::env::set_var("OPTI_FAUX", plan);
    let l = lancer(nom, &format!("\"{}\" banc::faux_explorateur --exact --ignored", std::env::current_exe().unwrap().display()));
    std::env::remove_var("OPTI_FAUX");
    assert!(attendre(5000, || dedans(None, 0, "Shell_TrayWnd").is_some()), "faux Explorateur");
    std::thread::sleep(Duration::from_millis(200));
    (l, dedans(None, 0, "Shell_TrayWnd").unwrap())
}
impl Banc {
    fn neuf(exe: &str, plan: &str, ou: &str) -> Banc {
        static N: AtomicU32 = AtomicU32::new(0);
        let nom = format!("OptiBanc{}x{}", std::process::id(), N.fetch_add(1, Relaxed));
        let racine = std::env::temp_dir().join(&nom);
        let (lanceur, donnees) = (racine.join("Application\\Lanceur"), racine.join("Application\\Donnees"));
        std::fs::create_dir_all(&lanceur).unwrap();
        std::fs::create_dir_all(&donnees).unwrap();
        std::fs::copy(exe, lanceur.join("Batteries.exe")).unwrap();
        let t = maintenant() / 1000;
        std::fs::write(donnees.join("batteries.tsv"), format!("Souris d'essai\tsouris\t92\t0\t{t}\tOpti Monor\t.\nCasque d'essai\tcasque\t60\t0\t{t}\tOpti Monor\t.\nManette d'essai\tmanette\t79\t0\t{t}\tOpti Monor\t.\n")).unwrap();
        unsafe {
            let b = CreateDesktopW(p(&large(&nom)), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None).unwrap();
            SetThreadDesktop(b).unwrap();
        }
        let (exp, barre) = explorateur(&nom, plan);
        let ecran = crate::cachees::ecran_de(barre);
        std::fs::write(donnees.join("batteries.json"), serde_json::json!({ "Actif": true, "Taille": 20, "Raccourcis": false, "Prevenir": false, "Places": { ecran: ou } }).to_string()).unwrap();
        let bat = lancer(&nom, &format!("\"{}\" reglages \"{}\" memoire", lanceur.join("Batteries.exe").display(), donnees.join("batteries.json").display()));
        let s = Banc { nom, racine, exp, bat, barre, debut: Instant::now() };
        assert!(attendre(6000, || s.logos().is_some()), "les logos sont là");
        s
    }
    fn logos(&self) -> Option<Fen> {
        dedans(Some(h(self.barre)), 0, "OptiMonor.Logos").filter(|f| visible(*f))
    }
    fn ou(&self) -> (i32, i32) {
        self.logos().and_then(place).map_or((0, 0), |r| (r.left, r.right))
    }
    fn boutons(&self) -> Vec<Fen> {
        let b = self.barre;
        ["ToggleButton", "Taskbar.Bouton", "SystemTray.NormalButton"].iter().flat_map(|c| std::iter::successors(dedans(Some(h(b)), 0, c), |f| dedans(Some(h(b)), *f, c))).collect()
    }
    fn programmes(&self) -> Vec<Fen> {
        self.boutons().into_iter().filter(|f| unsafe { GetDlgCtrlID(h(*f)) } < 3).collect()
    }
    fn dessus(&self) -> bool {
        let (g, d) = self.ou();
        d > g && self.boutons().iter().filter(|f| visible(**f)).filter_map(|f| place(*f)).any(|r| r.left < d && r.right > g)
    }
    fn dire(&self, m: u32, w: usize, l: isize) -> isize {
        unsafe { SendMessageW(h(self.barre), m, Some(WPARAM(w)), Some(LPARAM(l))) }.0
    }
    fn poser(&self, sorte: usize, x: i32, l: i32) -> Fen {
        self.dire(C_POSER, sorte, (x | l << 16) as isize)
    }
    fn lectures(&self) -> isize {
        self.dire(C_NOMS, 0, 0)
    }
    fn glisser(&self, de: i32) {
        for f in self.programmes() {
            let r = place(f).unwrap();
            unsafe { SetWindowPos(h(f), None, r.left + de, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap() };
        }
    }
    /// Combien de temps avant que ce soit vrai, en secondes ; -1 : pas en `max`.
    fn delai(&self, max: u64, f: impl FnMut() -> bool) -> f64 {
        let d = Instant::now();
        if attendre(max * 1000, f) { d.elapsed().as_secs_f64() } else { -1.0 }
    }
    fn etat(&self) -> String {
        let mesure = |p: HANDLE| unsafe {
            let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
            GetProcessMemoryInfo(p, &mut m as *mut _ as *mut _, m.cb).unwrap();
            let mut poignees = 0;
            GetProcessHandleCount(p, &mut poignees).unwrap();
            let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u).unwrap();
            let ms = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e4;
            format!("{:.2} Mo, {poignees} poignées, {:.0} ms de calcul", m.PrivateUsage as f64 / 1048576.0, ms(k) + ms(u))
        };
        format!("[{:.0} s] Batteries {} | faux Explorateur {} | mesures {} places {} barre {}", self.debut.elapsed().as_secs_f64(), mesure(self.bat.hProcess), mesure(self.exp.hProcess), self.lectures(), self.dire(C_PLACES, 0, 0), self.dire(C_BARRE, 0, 0))
    }
}
impl Drop for Banc {
    fn drop(&mut self) {
        unsafe {
            let _ = TerminateProcess(self.bat.hProcess, 1);
            let _ = TerminateProcess(self.exp.hProcess, 1);
            WaitForSingleObject(self.bat.hProcess, 3000);
        }
        std::thread::sleep(Duration::from_millis(200));
        let _ = std::fs::remove_dir_all(&self.racine);
    }
}
fn dormir(ms: u64) {
    std::thread::sleep(Duration::from_millis(ms));
}
const CENTREE: &str = "0,-300,300 3,-300,300 1,800,45 2,845,44 2,889,44 2,933,44";
const GAUCHE: &str = "0,-300,300 3,-300,300 1,6,45 2,51,44 2,95,44 2,139,44";

/// Chaque scénario sur son fil (un bureau par fil), pour chaque programme de `OPTI_EXES` (nom=chemin;...).
fn pour(f: impl Fn(&str, &str) + Send + Sync + Copy + 'static) {
    let mut rates = 0;
    for x in std::env::var("OPTI_EXES").expect("OPTI_EXES").split(';') {
        let (nom, exe) = x.split_once('=').map(|(a, b)| (a.to_string(), b.to_string())).unwrap();
        let r = std::thread::spawn(move || f(&nom, &exe)).join();
        rates += r.is_err() as i32;
    }
    assert_eq!(rates, 0, "programmes en échec");
}

/// Le chemin « une demi-minute » : barre centrée avec un vrai Démarrer, au calme 65 s, puis glissement.
#[test]
#[ignore]
fn banc_centree() {
    pour(|v, exe| {
        let b = Banc::neuf(exe, CENTREE, "demarrer");
        dormir(4000);
        let (a, t) = (b.lectures(), Instant::now());
        println!("{v} centrée : départ {:?} dessus={}", b.ou(), b.dessus());
        dormir(35_000);
        let mesures = b.lectures() - a;
        println!("{v} centrée : {mesures} mesures en {:.0} s de calme", t.elapsed().as_secs_f64());
        assert!(mesures <= 2, "au calme, un coup d'œil suffit");
        for i in 0..4 {
            b.glisser(if i % 2 == 0 { -40 } else { 40 });
            let d = b.delai(40, || { let d = b.programmes().iter().filter_map(|f| place(*f)).map(|r| r.left).min().unwrap(); b.ou().1 <= d && d - b.ou().1 < 10 });
            println!("{v} centrée : glissement suivi en {d:.1} s");
            assert!((0.0..4.5).contains(&d));
            dormir(700 * (i + 1));
        }
        // Un programme du milieu s'élargit de 60 (son nom affiché) : tout se recentre de 30.
        let p = b.programmes();
        b.glisser(-30);
        for f in &p[2..] {
            let r = place(*f).unwrap();
            unsafe { SetWindowPos(h(*f), None, r.left + 60, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE).unwrap() };
        }
        println!("{v} centrée : élargi suivi en {:.1} s", b.delai(40, || !b.dessus()));
        println!("{v} {}", b.etat());
    });
}
/// Un programme de plus au bout, barre à gauche : il arrive sous les logos.
#[test]
#[ignore]
fn banc_gauche() {
    pour(|v, exe| {
        let b = Banc::neuf(exe, GAUCHE, "demarrer");
        dormir(5000);
        println!("{v} gauche : départ {:?} dessus={}", b.ou(), b.dessus());
        for i in 0..5 {
            b.poser(2, 183 + 44 * i, 44);
            assert!(b.dessus());
            println!("{v} gauche : programme de plus, logos dessus pendant {:.1} s", b.delai(40, || !b.dessus()));
            dormir(300 + 800 * i as u64);
        }
        println!("{v} {}", b.etat());
    });
}
/// Les programmes arrivent après l'horloge, sans rien dire : comme pendant l'ouverture de session.
#[test]
#[ignore]
fn banc_tardive() {
    pour(|v, exe| {
        for (sorte, debut) in [("centrée", 800), ("gauche", 6)] {
            let b = Banc::neuf(exe, "0,-300,300 3,-300,300", "demarrer");
            dormir(5000);
            println!("{v} tardive {sorte} : départ {:?}", b.ou());
            b.poser(1, debut, 45);
            b.poser(2, debut + 45, 44);
            let voulu = |x: (i32, i32)| if debut == 800 { x.1 <= 800 && x.1 > 780 } else { x.0 >= 95 && x.0 < 110 };
            println!("{v} tardive {sorte} : Démarrer trouvé en {:.1} s", b.delai(40, || voulu(b.ou())));
        }
    });
}
/// Menu Démarrer ouvert : plus aucun bouton. Pendant ce temps la barre change.
#[test]
#[ignore]
fn banc_menu() {
    pour(|v, exe| {
        for long in [4000, 75_000] {
            let b = Banc::neuf(exe, CENTREE, "demarrer");
            dormir(4000);
            let (tous, avant) = (b.boutons(), b.ou());
            for f in &tous { unsafe { _ = ShowWindowAsync(h(*f), SW_HIDE) }; }
            let (a, t) = (b.dire(C_BARRE, 0, 0), Instant::now());
            dormir(long);
            println!("{v} menu : resté {} ; {} mesures en {:.0} s", b.ou() == avant, b.dire(C_BARRE, 0, 0) - a, t.elapsed().as_secs_f64());
            b.glisser(-44);
            for f in &tous { unsafe { _ = ShowWindowAsync(h(*f), SW_SHOWNOACTIVATE) }; }
            println!("{v} menu ouvert {long} ms puis fermé, barre changée : suivi en {:.1} s", b.delai(40, || !b.dessus()));
        }
    });
}
/// Une deuxième barre apparaît, part, revient ; puis l'Explorateur est tué et revient.
#[test]
#[ignore]
fn banc_barres() {
    pour(|v, exe| {
        let mut b = Banc::neuf(exe, CENTREE, "demarrer");
        dormir(4000);
        println!("{v} barres : {}", b.etat());
        let large_ = place(b.barre).unwrap().right;
        for i in 0..3 {
            let b2 = b.dire(C_BARRE2, large_ as usize, 0);
            let l2 = || dedans(Some(h(b2)), 0, "OptiMonor.Logos").filter(|f| visible(*f)).and_then(place).map(|r| r.right);
            println!("{v} barres : 2e barre {i}, logos contre Démarrer en {:.1} s ({:?})", b.delai(40, || l2().is_some_and(|x| x <= 800 && x > 780)), l2());
            dormir(3000);
            b.dire(C_OTER, b2 as usize, 0);
            dormir(1500);
        }
        // Une icône de plus sans que la zone bouge.
        println!("{v} barres : {}", b.etat());
        for i in 0..3 {
            unsafe { TerminateProcess(b.exp.hProcess, 1).unwrap() };
            dormir(1500);
            (b.exp, b.barre) = explorateur(&b.nom, CENTREE);
            println!("{v} barres : Explorateur relancé {i}, logos en place en {:.1} s", b.delai(40, || b.ou().1 <= 800 && b.ou().1 > 780));
            dormir(3500);
        }
        b.glisser(-40);
        println!("{v} barres : glissement après relance suivi en {:.1} s", b.delai(40, || !b.dessus()));
        println!("{v} barres : {}", b.etat());
    });
}
/// L'Explorateur ne répond plus pendant 20 s, et la barre a bougé entre-temps.
#[test]
#[ignore]
fn banc_gele() {
    pour(|v, exe| {
        let b = Banc::neuf(exe, CENTREE, "demarrer");
        dormir(6000);
        unsafe { PostMessageW(Some(h(b.barre)), C_GELER, WPARAM(20_000), LPARAM(0)).unwrap() };
        dormir(200);
        let t = Instant::now();
        b.lectures();
        println!("{v} gelé : répond de nouveau après {:.1} s", t.elapsed().as_secs_f64());
        dormir(1000);
        println!("{v} gelé : logos {:?} dessus={}", b.ou(), b.dessus());
        b.glisser(-40);
        println!("{v} gelé : glissement suivi en {:.1} s ; {}", b.delai(60, || !b.dessus()), b.etat());
    });
}
/// Une icône de plus près de l'horloge, la zone annoncée ne bouge pas ; la place des logos est entre le dernier programme et l'horloge.
#[test]
#[ignore]
fn banc_icone() {
    pour(|v, exe| {
        let l = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        // Démarrer à 100 : pas la place à sa gauche, pas au bord non plus. 160 px libres avant l'horloge.
        let fin = l - 300 - 144;
        let b = Banc::neuf(exe, &format!("0,-300,300 3,-300,300 1,100,45 2,145,{}", fin - 145), "demarrer");
        dormir(5000);
        println!("{v} icône : départ {:?} dessus={}", b.ou(), b.dessus());
        let avant = b.ou();
        b.poser(3, l - 324, 24);
        println!("{v} icône : une de plus, logos déplacés après {:.1} s ; {avant:?} → {:?}", b.delai(45, || b.ou() != avant), b.ou());
    });
}
/// Combien de mesures entières en une minute. À lancer avec des programmes modifiés pour croire au plein écran.
#[test]
#[ignore]
fn banc_compte() {
    pour(|v, exe| {
        for (sorte, plan) in [("centrée", CENTREE), ("gauche", GAUCHE), ("icônes qui dépassent", "0,-300,300 3,-324,324 1,800,45 2,845,44")] {
            let b = Banc::neuf(exe, plan, "demarrer");
            dormir(5000);
            let (a, pl, t) = (b.lectures(), b.dire(C_PLACES, 0, 0), Instant::now());
            dormir(60_000);
            println!("{v} compte {sorte} : {} mesures entières, {} demandes de place en {:.0} s", b.lectures() - a, b.dire(C_PLACES, 0, 0) - pl, t.elapsed().as_secs_f64());
        }
        let b = Banc::neuf(exe, CENTREE, "demarrer");
        dormir(4000);
        for f in b.boutons() { unsafe { _ = ShowWindowAsync(h(f), SW_HIDE) }; }
        dormir(1000);
        let (a, t) = (b.dire(C_BARRE, 0, 0), Instant::now());
        dormir(60_000);
        println!("{v} compte sans bouton : {} mesures entières en {:.0} s", b.dire(C_BARRE, 0, 0) - a, t.elapsed().as_secs_f64());
    });
}
/// Fuites et coût : à lancer avec des programmes modifiés pour mesurer sans arrêt.
#[test]
#[ignore]
fn banc_fuites() {
    pour(|v, exe| {
        let plan = format!("{CENTREE} {}", (0..12).map(|i| format!("2,{},20", 977 + 20 * i)).collect::<Vec<_>>().join(" "));
        let b = Banc::neuf(exe, &plan, "demarrer");
        dormir(5000);
        println!("{v} fuites : {}", b.etat());
        for _ in 0..3 {
            dormir(20_000);
            println!("{v} fuites : {}", b.etat());
        }
    });
}

/// Logos contre l'horloge, sur un PC où les icônes dépassent de la zone annoncée : une icône de plus, sans que la zone bouge.
#[test]
#[ignore]
fn banc_depasse() {
    pour(|v, exe| {
        let l = unsafe { GetSystemMetrics(SM_CXSCREEN) };
        let b = Banc::neuf(exe, "0,-300,300 3,-324,24 3,-300,300 1,800,45 2,845,44", "horloge");
        dormir(33_000); // la première mesure d'une demi-minute est passée : il sait que les icônes dépassent
        println!("{v} dépasse : départ {:?} dessus={}", b.ou(), b.dessus());
        for i in 0..5 {
            b.poser(3, l - 348 - 24 * i, 24);
            println!("{v} dépasse : icône de plus, logos dessus={} pendant {:.1} s", b.dessus(), b.delai(45, || !b.dessus()));
            dormir(300 + 800 * i as u64);
        }
    });
}
