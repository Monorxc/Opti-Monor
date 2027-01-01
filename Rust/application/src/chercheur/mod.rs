//! La recherche d'Opti Monor, à la place de celle de Windows. Un programme à part, qui s'ouvre quand on tape dans le menu Démarrer ou avec le raccourci, et qui se ferme aussitôt après : fermée, elle ne prend aucune mémoire.
//! Vide : les applications les plus ouvertes. Dès qu'on tape : applications, réglages, fichiers, calculs, et de quoi chercher ailleurs.
//! Batteries.exe la lance et lui donne ce qui a été tapé en l'attendant (voir chercheur.rs de son côté).
#[cfg(feature = "scenario")]
mod essai;
pub mod index;
mod lecteur;
pub mod place;
use crate::donnees::{effet, Dossier};
use crate::langue::t;
use crate::{fenetre, pc, systeme};
use index::*;
use place::{Ecran, Gardee};
use smooth_compose::parts::Caret;
use smooth_compose::*;
use smooth_motion::Motion;
use smooth_shapes::color::{Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::Controls::WM_MOUSELEAVE;
use windows::Win32::UI::HiDpi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::ContainerVisual;

pub const TEXTES: &[(&str, &str)] = &[
    ("Applications, réglages, fichiers, calculs…", "Apps, settings, files, calculations…"),
    ("Tes applications", "Your apps"),
    ("Résultats", "Results"),
    ("Je lis tes applications…", "Reading your apps…"),
    ("Entrée : ouvrir", "Enter: open"),
    ("Entrée : ouvrir   ·   Ctrl + Entrée : en administrateur", "Enter: open   ·   Ctrl + Enter: as administrator"),
    ("Entrée : ouvrir   ·   Ctrl + Entrée : montrer dans son dossier", "Enter: open   ·   Ctrl + Enter: show in its folder"),
    ("Entrée : copier", "Enter: copy"),
];
/// Combien de fois chaque chose a été ouverte d'ici ; les applications vues la dernière fois ; le choix du moteur.
pub const USAGES: &str = "recherche.tsv";
pub const LISTE: &str = "recherche-applications.tsv";
pub const CHOIX: &str = "recherche.json";

const CLASSE: PCWSTR = w!("OptiMonor.Recherche");
/// Dit à Batteries.exe que la fenêtre est prête à recevoir le clavier.
const VOILA: u32 = 0x8004;
const M_LISTE: u32 = WM_APP + 21;
const M_IMAGES: u32 = WM_APP + 22;
const T_FIN: usize = 1;
const T_FRAPPES: usize = 2;

const LARGE: f32 = 620.0;
/// Assez pour ce qu'il peut y avoir de plus haut.
const HAUT: f32 = 480.0;
/// Autour du verre, pour son ombre.
const MARGE: f32 = 40.0;
const B: f32 = 18.0;
const CHAMP: Rect = Rect { x: B, y: 16.0, w: LARGE - 2.0 * B, h: 46.0 };
const MAX: usize = 6;
const RANG: f32 = 44.0;
const PETIT: f32 = 34.0;
const COLONNES: usize = 6;
const CASE: f32 = 104.0;
const PIED: f32 = 34.0;
/// Le verre avec la seule ligne où l'on écrit.
const SEUL: f32 = CHAMP.y + CHAMP.h + 16.0;

/// La fenêtre tenue par la souris : où étaient la souris et la fenêtre, et si elle a vraiment bougé.
struct Prise {
    souris: (i32, i32),
    coin: (i32, i32),
    bouge: bool,
}
/// Ce que les autres fils ont lu.
type Arrivee = Arc<Mutex<Option<Vec<Chose>>>>;

struct Chercheur {
    f: HWND,
    k: f32,
    gfx: Rc<Gfx>,
    _cible: DesktopWindowTarget,
    verre: Glass,
    boite: ContainerVisual,
    calque: Layer,
    barre: Caret,
    pal: Palette,
    m: Motion,
    d: Option<Dossier>,
    moteur: usize,
    texte: Vec<char>,
    curseur: usize,
    tout: bool,
    /// On a déjà tapé dans le menu Démarrer : le début du texte arrive.
    tape: bool,
    lignes: Vec<Trouve>,
    choisi: usize,
    zones: Vec<Rect>,
    appui: Option<usize>,
    prise: Option<Prise>,
    /// L'écran où elle s'est ouverte, et de combien le verre commence plus bas que la fenêtre.
    ecran: String,
    decale: f32,
    choses: Vec<Chose>,
    lue: bool,
    arrivee: Arrivee,
    images: Images,
    demandees: HashSet<String>,
    icones: HashMap<String, Option<Rc<Bitmap>>>,
    usages: HashMap<String, u32>,
    habitudes: HashMap<String, u32>,
    /// Les flèches parcourent les résultats, au lieu d'écrire. Et quelque chose a changé à l'écran : pour les lecteurs d'écran.
    parcourt: bool,
    change: bool,
    /// Elle a bien reçu le clavier : si une autre fenêtre passe devant, elle se ferme.
    active: bool,
    ferme: bool,
}
thread_local! { static ICI: RefCell<Option<Chercheur>> = const { RefCell::new(None) }; }
fn avec(f: impl FnOnce(&mut Chercheur) -> Result<()>) {
    let r = ICI.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().map(f)));
    if let Some(Err(e)) = r {
        fenetre::noter(&format!("recherche : {e}"));
    }
}

// Ce qui est tapé pendant que la fenêtre se dessine : rien ne se perd, et l'ordre est gardé.
thread_local! { static FRAPPES: RefCell<std::collections::VecDeque<(char, VIRTUAL_KEY, bool, bool)>> = const { RefCell::new(std::collections::VecDeque::new()) }; }
fn frapper(f: HWND) {
    while ICI.with(|c| c.try_borrow_mut().is_ok()) {
        let Some((lettre, touche, ctrl, maj)) = FRAPPES.with(|v| v.borrow_mut().pop_front()) else { return };
        avec(|c| if lettre == '\0' { c.touche(touche, ctrl, maj) } else { c.inserer(&lettre.to_string()) });
    }
    unsafe { SetTimer(Some(f), T_FRAPPES, 10, None) };
}
/// Le programme a été lancé pour ça : rend vrai une fois la fenêtre refermée.
pub fn executer(args: &[String]) -> bool {
    let Some(n) = args.iter().position(|a| a == "--recherche") else { return false };
    if let Err(e) = lancer(args.get(n + 1).and_then(|x| x.parse().ok()).unwrap_or(0), args) {
        fenetre::noter(&format!("la recherche n'a pas pu s'ouvrir : {e}"));
    }
    true
}

fn lancer(ecoute: isize, args: &[String]) -> Result<()> {
    let apres = |nom: &str| args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1));
    let derriere = args.iter().any(|a| a == "--derriere");
    if args.iter().any(|a| a == "--a-blanc") {
        crate::donnees::A_BLANC.store(true, std::sync::atomic::Ordering::Relaxed);
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let d = apres("--dossier").map(|d| Dossier(d.into())).filter(Dossier::complet).or_else(|| Dossier::trouver(&exe));
    crate::langue::charger(d.as_ref().map(|d| d.0.as_path()).unwrap_or(&exe));
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        // Déjà ouverte : une seule à la fois.
        if !derriere {
            if let Ok(f) = FindWindowW(CLASSE, None) {
                let _ = PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0));
                return Ok(());
            }
        }
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let _file = CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_NONE })?;
        let i: HINSTANCE = GetModuleHandleW(None)?.into();
        RegisterClassExW(&WNDCLASSEXW { cbSize: size_of::<WNDCLASSEXW>() as u32, lpfnWndProc: Some(messages), hInstance: i, lpszClassName: CLASSE, hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        // Sur l'écran où l'on travaille : celui du menu Démarrer qui vient de s'ouvrir, ou de la fenêtre de devant.
        let ecran = Ecran::de(MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY));
        let gardee = d.as_ref().and_then(|d| Gardee::lire(&d.lire(CHOIX)[place::CLE]));
        let a_gauche = pc::lire_nombre("HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Advanced", "TaskbarAl") == Some(0);
        let p = place::choisir(&ecran, Ecran::tous, gardee, apres("--menu").and_then(|m| place::menu(m)), a_gauche);
        let place::Pose { x, y, l, h, .. } = p;
        let f = CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | if derriere { WS_EX_NOACTIVATE } else { WS_EX_TOPMOST }, CLASSE, &HSTRING::from("Opti Monor"), WS_POPUP, x, y, l, h, None, None, Some(i), None)?;
        let c = Chercheur::nouveau(f, p, ecran.id, d, args.iter().any(|a| a == "tape"))?;
        ICI.set(Some(c));
        avec(|c| c.montrer());
        let _ = if derriere { SetWindowPos(f, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW) } else { ShowWindow(f, SW_SHOWNOACTIVATE).ok().or(Ok(())) };
        // Le clavier : Batteries.exe a reçu la dernière touche, lui seul peut le donner.
        if ecoute == 0 || PostMessageW(Some(HWND(ecoute as _)), VOILA, WPARAM(f.0 as usize), LPARAM(0)).is_err() {
            if !derriere {
                let _ = SetForegroundWindow(f);
            }
        }
        #[cfg(feature = "scenario")]
        essai::preparer(f, apres("--ordres"));
        let mut m = MSG::default();
        while GetMessageW(&mut m, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        ICI.take();
        Ok(())
    }
}
/// Les couleurs du verre, avec celle du thème choisi dans l'application. Toujours plus clair qu'un fond noir, et assez teinté pour que le texte se lise même devant une page blanche.
fn couleurs(sombre: bool, accent: Color) -> Palette {
    let p = Palette::new(sombre, accent, 0.8);
    if !sombre {
        return p;
    }
    let (h, _, _) = accent.hsl();
    Palette { tint: (Color::from_hsl(h, 0.26, 0.165).alpha(0.80), Color::from_hsl(h, 0.28, 0.135).alpha(0.82)), solid: Color::from_hsl(h, 0.22, 0.16), dim: Color::WHITE.alpha(0.80), rim: Color::WHITE.alpha(0.22), ..p }
}
fn moi(cle: &str, nom: &str, defaut: i64) -> i64 {
    pc::lire_nombre(&format!("HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\{cle}"), nom).unwrap_or(defaut)
}

impl Chercheur {
    fn nouveau(f: HWND, p: place::Pose, ecran: String, d: Option<Dossier>, tape: bool) -> Result<Chercheur> {
        let k = p.k;
        let gfx = Gfx::new()?;
        let oui = BOOL(1);
        let _ = unsafe { DwmSetWindowAttribute(f, DWMWA_USE_HOSTBACKDROPBRUSH, &oui as *const _ as _, 4) };
        let cible = unsafe { gfx.compositor.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(f, false)? };
        let theme = crate::etat::Prefs::lire(&std::env::current_exe().unwrap_or_default().with_file_name("reglages-rust.json"), d.as_ref()).couleurs();
        let pal = couleurs(theme.sombre, theme.accent);
        let verre = Glass::new(&gfx, (p.l as f32, p.h as f32))?;
        // Ce qu'il y a derrière la fenêtre, flouté par Windows. Ses effets de transparence coupés : une couleur unie.
        let fond = if moi("Personalize", "EnableTransparency", 1) != 0 { Backdrop::Live } else { Backdrop::Solid };
        verre.style(&GlassStyle::new(&gfx, fond, k, 0.42)?, &pal)?;
        let (boite, calque) = (gfx.compositor.CreateContainerVisual()?, gfx.layer()?);
        let barre = Caret::new(&gfx, pal.text)?;
        boite.Children()?.InsertAtTop(&calque.visual)?;
        boite.Children()?.InsertAtTop(&barre.visual)?;
        verre.content.Children()?.InsertAtTop(&boite)?;
        cible.SetRoot(&verre.root)?;
        let anime = windows::UI::ViewManagement::UISettings::new().and_then(|u| u.AnimationsEnabled()).unwrap_or(true);
        let donnee = |nom: &str| d.as_ref().map(|d| d.donnee(nom)).unwrap_or_default();
        // Les applications de la dernière fois sont là tout de suite ; la vraie liste, puis les fichiers, arrivent d'un autre fil.
        let liste = donnee(LISTE);
        let mut choses = lire_liste(&liste);
        choses.extend(reglages());
        let arrivee = Arrivee::default();
        lire_tout(f, liste, arrivee.clone());
        Ok(Chercheur {
            f,
            k,
            _cible: cible,
            verre,
            boite,
            calque,
            barre,
            pal,
            m: Motion { reduced: !anime, ..Default::default() },
            moteur: d.as_ref().map_or(0, |d| d.lire(CHOIX)["Moteur"].as_u64().unwrap_or(0) as usize).min(MOTEURS.len() - 1),
            texte: vec![],
            curseur: 0,
            tout: false,
            tape,
            lignes: vec![],
            choisi: 0,
            zones: vec![],
            appui: None,
            prise: None,
            ecran,
            decale: p.decale,
            lue: choses.iter().any(|c| c.ouvrir.starts_with(APPLICATIONS)),
            choses,
            arrivee,
            images: Images::suivre(f.0 as isize, M_IMAGES),
            demandees: HashSet::new(),
            icones: HashMap::new(),
            usages: lire_usages(&donnee(USAGES)),
            habitudes: habitudes(),
            parcourt: false,
            change: true,
            active: false,
            ferme: false,
            d,
            gfx,
        })
    }
    fn question(&self) -> String {
        self.texte.iter().collect()
    }
    /// Le verre s'arrête sous la dernière ligne. En unités de la fenêtre.
    fn forme(&self, haut: f32) -> Shape {
        let k = self.k;
        Shape { rect: rect((MARGE * k).round(), (MARGE * k).round() + self.decale, (LARGE * k).round(), (haut * k).round()), radius: 24.0 * k }
    }
    fn montrer(&mut self) -> Result<()> {
        self.verre.set_anchor(0.5, 0.0)?;
        self.verre.pin(&self.boite, (LARGE * self.k).round(), (HAUT * self.k).round())?;
        self.verre.show()?;
        self.proposer();
        self.peindre(false)?;
        let r = self.verre.target().rect;
        self.verre.pop_in((r.cx(), r.y), self.m.popover())
    }
    fn fermer(&mut self) -> Result<()> {
        if !std::mem::replace(&mut self.ferme, true) {
            self.verre.pop_out(self.m.popover())?;
            unsafe { SetTimer(Some(self.f), T_FIN, self.m.popover().as_millis() as u32 + 10, None) };
        }
        Ok(())
    }

    // ------------------------------------------------------------ Ce qu'on trouve ------

    fn proposer(&mut self) {
        let q = self.question();
        // Les essais lisent là ce qui est écrit.
        #[cfg(feature = "scenario")]
        let _ = unsafe { SetWindowTextW(self.f, &HSTRING::from(format!("Opti Monor : {q}"))) };
        self.lignes = if q.trim().is_empty() {
            if self.tape { vec![] } else { mes_applications(&self.choses, &self.usages, &self.habitudes) }
        } else {
            let mut v = chercher(&self.choses, &q, &self.usages, &self.habitudes, MAX);
            v.extend(ailleurs(&q, self.moteur));
            v
        };
        self.choisi = self.choisi.min(self.lignes.len().saturating_sub(1));
        for l in &self.lignes {
            if matches!(l.sorte, Sorte::Application | Sorte::Dossier | Sorte::Fichier) && self.demandees.insert(l.ouvrir.clone()) {
                self.images.demander(&l.ouvrir);
            }
        }
    }
    fn liste_prete(&mut self) -> Result<()> {
        let neuve = self.arrivee.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(v) = neuve {
            (self.choses, self.lue) = (v, true);
            // La ligne choisie reste la même si elle est encore là.
            let garde = self.lignes.get(self.choisi).map(|l| l.ouvrir.clone());
            self.proposer();
            if let Some(n) = self.lignes.iter().position(|l| Some(&l.ouvrir) == garde.as_ref()).filter(|_| self.choisi > 0) {
                self.choisi = n;
            }
            self.peindre(true)?;
        }
        Ok(())
    }
    fn images_pretes(&mut self) -> Result<()> {
        let neuves: Vec<_> = self.images.pretes.lock().unwrap_or_else(|e| e.into_inner()).drain().collect();
        if neuves.is_empty() {
            return Ok(());
        }
        self.icones.extend(neuves.into_iter().map(|(q, i)| (q, i.map(|(l, h, px)| Bitmap::new(l, h, px)))));
        self.peindre(true)
    }

    // -------------------------------------------------------------- Clavier ------

    fn ecrit(&mut self) -> Result<()> {
        (self.choisi, self.tape, self.parcourt) = (0, false, false);
        self.proposer();
        self.peindre(true)
    }
    fn effacer_choix(&mut self) {
        if std::mem::take(&mut self.tout) {
            self.texte.clear();
            self.curseur = 0;
        }
    }
    fn inserer(&mut self, t: &str) -> Result<()> {
        self.effacer_choix();
        for c in t.chars().filter(|c| !c.is_control()) {
            if self.texte.len() < 200 {
                self.texte.insert(self.curseur, c);
                self.curseur += 1;
            }
        }
        self.ecrit()
    }
    fn touche(&mut self, t: VIRTUAL_KEY, ctrl: bool, maj: bool) -> Result<()> {
        let vide = self.question().trim().is_empty();
        let n = self.lignes.len();
        let max = n.saturating_sub(1);
        match t {
            VK_ESCAPE if self.texte.is_empty() => return self.fermer(),
            VK_ESCAPE => {
                self.texte.clear();
                (self.curseur, self.tout) = (0, false);
                return self.ecrit();
            }
            VK_RETURN => return self.ouvrir_ligne(self.choisi, ctrl),
            VK_DOWN => self.choisi = if vide { (self.choisi + COLONNES).min(max) } else { (self.choisi + 1) % n.max(1) },
            VK_UP => self.choisi = if vide { self.choisi.checked_sub(COLONNES).unwrap_or(self.choisi) } else { (self.choisi + n.max(1) - 1) % n.max(1) },
            VK_TAB if n > 0 => self.choisi = (self.choisi + if maj { n - 1 } else { 1 }) % n,
            VK_LEFT if vide => self.choisi = self.choisi.saturating_sub(1),
            VK_RIGHT if vide => self.choisi = (self.choisi + 1).min(max),
            VK_LEFT => (self.curseur, self.tout) = (if self.tout { 0 } else { self.curseur.saturating_sub(1) }, false),
            VK_RIGHT => (self.curseur, self.tout) = ((self.curseur + 1).min(self.texte.len()), false),
            VK_HOME => (self.curseur, self.tout) = (0, false),
            VK_END => (self.curseur, self.tout) = (self.texte.len(), false),
            VK_A if ctrl => self.tout = !self.texte.is_empty(),
            VK_V if ctrl => {
                let t = fenetre::papier(self.f);
                return self.inserer(t.lines().next().unwrap_or(""));
            }
            VK_BACK | VK_DELETE if self.tout => {
                self.effacer_choix();
                return self.ecrit();
            }
            VK_BACK if ctrl => {
                // Le mot d'avant.
                let d = mot_avant(&self.texte, self.curseur);
                self.texte.drain(d..self.curseur);
                self.curseur = d;
                return self.ecrit();
            }
            VK_BACK if self.curseur > 0 => {
                self.curseur -= 1;
                self.texte.remove(self.curseur);
                return self.ecrit();
            }
            VK_DELETE if self.curseur < self.texte.len() => {
                self.texte.remove(self.curseur);
                return self.ecrit();
            }
            _ => return Ok(()),
        }
        self.parcourt = matches!(t, VK_DOWN | VK_UP | VK_TAB) || vide && matches!(t, VK_LEFT | VK_RIGHT);
        self.peindre(true)
    }
    /// `autrement` : en administrateur pour une application, dans son dossier pour un fichier.
    fn ouvrir_ligne(&mut self, n: usize, autrement: bool) -> Result<()> {
        let Some(l) = self.lignes.get(n).cloned() else { return Ok(()) };
        match l.sorte {
            Sorte::Calcul => _ = fenetre::copier(self.f, &l.ouvrir),
            Sorte::Web | Sorte::Explorateur => {}
            _ => {
                *self.usages.entry(l.ouvrir.clone()).or_default() += 1;
                if let Some(d) = &self.d {
                    let _ = effet("habitudes de recherche", || garder_usages(&d.donnee(USAGES), &self.usages));
                }
            }
        }
        // D'abord ouvrir, tant que le clavier est à nous : Windows laisse alors le programme passer devant.
        let r = match l.sorte {
            Sorte::Calcul => Ok(()),
            Sorte::Application if autrement => effet(&format!("ouvrir en administrateur {}", l.ouvrir), || systeme::ouvrir_en_administrateur(&l.ouvrir)),
            Sorte::Fichier | Sorte::Dossier if autrement => effet(&format!("montrer {}", l.ouvrir), || systeme::ouvrir("explorer.exe", &format!("/select,\"{}\"", l.ouvrir))),
            _ => effet(&format!("ouvrir {}", l.ouvrir), || systeme::ouvrir(&l.ouvrir, "")),
        };
        if let Err(e) = r {
            fenetre::noter(&format!("recherche, {} : {e}", l.nom));
        }
        self.fermer()
    }

    // --------------------------------------------------------------- Souris ------

    /// Le point, en unités du verre, et la ligne qui est dessous.
    fn sous(&self, x: f32, y: f32) -> (bool, Option<usize>) {
        let r = self.verre.target().rect;
        let (x, y) = ((x - r.x) / self.k, (y - r.y) / self.k);
        (rect(0.0, 0.0, r.w / self.k, r.h / self.k).contains(x, y), self.zones.iter().position(|z| z.contains(x, y)))
    }
    /// `ici` : la souris sur l'écran. La fenêtre, elle, bouge.
    fn souris(&mut self, x: f32, y: f32, ici: (i32, i32)) -> Result<()> {
        if let Some(p) = &mut self.prise {
            let (dx, dy) = (ici.0 - p.souris.0, ici.1 - p.souris.1);
            // Un clic qui tremble un peu reste un clic.
            if !p.bouge && dx.abs().max(dy.abs()) as f32 <= 5.0 * self.k {
                return Ok(());
            }
            (p.bouge, self.appui) = (true, None);
            return unsafe { SetWindowPos(self.f, None, p.coin.0 + dx, p.coin.1 + dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
        }
        if let Some(n) = self.sous(x, y).1.filter(|n| *n != self.choisi) {
            self.choisi = n;
            return self.peindre(true);
        }
        Ok(())
    }
    fn appuyer(&mut self, x: f32, y: f32, ici: (i32, i32)) -> Result<()> {
        let (dedans, n) = self.sous(x, y);
        self.appui = n;
        // À côté du verre : comme un clic ailleurs.
        if !dedans {
            return self.fermer();
        }
        // N'importe où sur le verre : la fenêtre se laisse prendre.
        let mut r = RECT::default();
        unsafe { GetWindowRect(self.f, &mut r)? };
        self.prise = Some(Prise { souris: ici, coin: (r.left, r.top), bouge: false });
        Ok(())
    }
    /// La souris la lâche : elle reste là, entière sur l'écran, et s'y rouvrira.
    fn lacher(&mut self) -> Result<()> {
        if !self.prise.take().is_some_and(|p| p.bouge) {
            return Ok(());
        }
        let v = self.verre.target().rect;
        let mut r = RECT::default();
        let e = unsafe {
            GetWindowRect(self.f, &mut r)?;
            Ecran::de(MonitorFromPoint(POINT { x: r.left + v.cx() as i32, y: r.top + v.y as i32 + 20 }, MONITOR_DEFAULTTONEAREST))
        };
        // Les tailles ne changent pas en route, même sur un écran agrandi autrement : ce sera pour la prochaine ouverture.
        let p = place::poser(e.travail, self.k, (r.left as f32 + v.cx(), r.top as f32 + v.y));
        let haut = (p.x as f32 + p.l as f32 / 2.0, p.y as f32 + (MARGE * p.k).round() + p.decale);
        unsafe { SetWindowPos(self.f, None, p.x, p.y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)? };
        self.decale = p.decale;
        // Le verre ne bouge pas à l'écran, puis il remonte si les résultats débordent.
        self.verre.move_to(self.forme(v.h / self.k), None)?;
        if let Some(d) = &self.d {
            let g = Gardee::nouvelle(haut, &e, &self.ecran);
            if let Err(e) = effet("place de la recherche", || place::garder(d, Some(&g))) {
                fenetre::noter(&format!("recherche, place : {e}"));
            }
        }
        self.peindre(true)
    }
    fn relacher(&mut self, x: f32, y: f32, ctrl: bool) -> Result<()> {
        self.lacher()?;
        match self.appui.take().filter(|n| self.sous(x, y).1 == Some(*n)) {
            Some(n) => self.ouvrir_ligne(n, ctrl),
            None => Ok(()),
        }
    }

    // --------------------------------------------------------------- Dessin ------

    fn peindre(&mut self, doux: bool) -> Result<()> {
        let pal = self.pal;
        let (q, vide) = (self.question(), self.texte.is_empty());
        let grille = q.trim().is_empty();
        let avant: String = self.texte[..self.curseur].iter().collect();
        let x_curseur = self.gfx.shared.measure(&avant, 16.0, 500, None).0;
        let champ = rect(CHAMP.x + 46.0, CHAMP.y, CHAMP.w - 62.0, CHAMP.h);
        // Un texte trop long glisse pour que l'endroit où l'on écrit reste visible.
        let decale = (x_curseur - champ.w + 4.0).max(0.0);
        let s = |size, weight, color, align| TextStyle { size, weight, align, color, wrap: false };
        let mut zones = vec![];
        let mut bas = CHAMP.bottom() + 12.0;
        self.calque.paint(LARGE, HAUT, self.k, |p| {
            // De quoi la prendre, au milieu du bord.
            p.fill(rect(LARGE / 2.0 - 17.0, 6.5, 34.0, 3.5), 1.75, pal.dim.alpha(pal.dim.a * 0.5));
            p.fill(CHAMP, 23.0, pal.track);
            p.icon('\u{E721}', rect(CHAMP.x + 15.0, CHAMP.y, 20.0, CHAMP.h), 16.0, pal.dim);
            if vide {
                p.text(&t("Applications, réglages, fichiers, calculs…"), champ, s(16.0, 400, pal.dim, Align::Left));
            } else {
                p.clip(champ);
                let l = p.measure(&q, 16.0, 500);
                if self.tout {
                    p.fill(rect(champ.x - decale, champ.y + 11.0, l, 24.0), 4.0, pal.accent.alpha(0.45));
                }
                p.text(&q, rect(champ.x - decale, champ.y, l + 20.0, champ.h), s(16.0, 500, pal.text, Align::Left));
                p.unclip();
            }
            if grille && self.tape {
                return;
            }
            if grille {
                p.text(&t(if self.lignes.is_empty() && !self.lue { "Je lis tes applications…" } else { "Tes applications" }), rect(B + 6.0, bas, 300.0, 20.0), s(12.0, 600, pal.dim, Align::Left));
                bas += 26.0;
                let large = (LARGE - 2.0 * B) / COLONNES as f32;
                for (n, l) in self.lignes.iter().enumerate() {
                    let z = rect(B + (n % COLONNES) as f32 * large, bas + (n / COLONNES) as f32 * CASE, large, CASE - 4.0).inset(2.0, 0.0);
                    if n == self.choisi {
                        p.fill(z, 14.0, pal.raised);
                    }
                    image(p, self.icones.get(&l.ouvrir), l, rect(z.cx() - 20.0, z.y + 14.0, 40.0, 40.0), pal.dim);
                    // Deux lignes au plus : les noms du menu Démarrer sont parfois longs.
                    let court = raccourcir(p, &l.nom, z.w - 10.0);
                    let haut = p.height(&court, 11.5, 500, z.w - 10.0);
                    p.text(&court, rect(z.x + 5.0, z.y + 60.0, z.w - 10.0, haut), TextStyle { size: 11.5, weight: 500, align: Align::Center, color: pal.text, wrap: true });
                    zones.push(z);
                }
                bas += self.lignes.len().div_ceil(COLONNES) as f32 * CASE;
            } else {
                for (n, l) in self.lignes.iter().enumerate() {
                    let plus = matches!(l.sorte, Sorte::Web | Sorte::Explorateur);
                    // Un petit trait avant « chercher ailleurs ».
                    if l.sorte == Sorte::Web && n > 0 {
                        p.fill(rect(B + 10.0, bas + 5.0, LARGE - 2.0 * B - 20.0, 1.0), 0.5, pal.line);
                        bas += 11.0;
                    }
                    let h = if plus { PETIT } else { RANG };
                    let z = rect(B - 6.0, bas, LARGE - 2.0 * B + 12.0, h);
                    let ici = n == self.choisi;
                    if ici {
                        p.fill(z, 12.0, pal.raised);
                    }
                    let i = if plus { rect(z.x + 16.0, z.y, 20.0, h) } else { rect(z.x + 12.0, z.y + 8.0, 28.0, 28.0) };
                    image(p, self.icones.get(&l.ouvrir), l, i, if l.sorte == Sorte::Calcul { pal.accent } else { pal.dim });
                    let (x, w) = (z.x + 52.0, z.w - 66.0);
                    if plus {
                        let d = if l.detail.is_empty() { 0.0 } else { p.measure(&l.detail, 11.5, 500) + 2.0 };
                        p.text(&l.nom, rect(x, z.y, w - d - 12.0, h), s(13.0, 500, pal.text, Align::Left));
                        p.text(&l.detail, rect(z.right() - 14.0 - d, z.y, d, h), s(11.5, 500, pal.dim, Align::Right));
                    } else {
                        p.text(&l.nom, rect(x, z.y + 4.0, w, 20.0), s(if l.sorte == Sorte::Calcul { 15.5 } else { 13.5 }, 600, pal.text, Align::Left));
                        p.text(&l.detail, rect(x, z.y + 23.0, w, 16.0), s(11.5, 400, pal.dim, Align::Left));
                    }
                    zones.push(z);
                    bas += h;
                }
            }
            let quoi = match self.lignes.get(self.choisi).map(|l| l.sorte) {
                Some(Sorte::Application) => "Entrée : ouvrir   ·   Ctrl + Entrée : en administrateur",
                Some(Sorte::Fichier | Sorte::Dossier) => "Entrée : ouvrir   ·   Ctrl + Entrée : montrer dans son dossier",
                Some(Sorte::Calcul) => "Entrée : copier",
                Some(_) => "Entrée : ouvrir",
                None => return,
            };
            p.text(&t(quoi), rect(B + 6.0, bas + 6.0, LARGE - 2.0 * B - 12.0, PIED - 10.0), s(11.5, 400, pal.dim, Align::Left));
            bas += PIED;
        })?;
        (self.zones, self.change) = (zones, true);
        self.barre.place(rect(champ.x - decale + x_curseur, champ.y + 12.0, 1.4, 22.0).scale(self.k))?;
        let haut = if self.tape { SEUL } else { (bas + 4.0).min(HAUT) };
        // Une fois remonté, le verre ne redescend plus à chaque lettre.
        self.decale = self.decale.min(((HAUT - haut) * self.k).floor());
        let but = self.forme(haut);
        self.verre.move_to(but, if doux { self.m.follow() } else { None })
    }
}

/// Les plus ouvertes, d'ici puis de partout, et de quoi remplir trois rangées par ordre alphabétique.
fn mes_applications(choses: &[Chose], usages: &HashMap<String, u32>, habitudes: &HashMap<String, u32>) -> Vec<Trouve> {
    let mut v: Vec<(u32, String, &Chose)> = choses.iter().filter(|c| c.ouvrir.starts_with(APPLICATIONS)).map(|c| (usages.get(&c.ouvrir).map_or(0, |n| n * 5) + habitudes.get(&c.ouvrir).copied().unwrap_or(0), simplifier(&c.nom), c)).collect();
    v.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut vus = HashSet::new();
    v.retain(|c| vus.insert(c.1.clone())); // le même programme, installé de deux façons
    v.into_iter().take(COLONNES * 3).map(|(_, _, c)| Trouve { sorte: Sorte::Application, nom: c.nom.clone(), detail: String::new(), ouvrir: c.ouvrir.clone() }).collect()
}
fn mot_avant(t: &[char], curseur: usize) -> usize {
    let mut d = curseur;
    while d > 0 && t[d - 1] == ' ' {
        d -= 1;
    }
    while d > 0 && t[d - 1] != ' ' {
        d -= 1;
    }
    d
}
/// Les applications tout de suite, puis les fichiers, sans gêner personne.
fn lire_tout(f: HWND, liste: std::path::PathBuf, arrivee: Arrivee) {
    let f = f.0 as isize;
    std::thread::spawn(move || {
        let _ = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) };
        let dire = |v: Vec<Chose>| {
            *arrivee.lock().unwrap_or_else(|e| e.into_inner()) = Some(v);
            let _ = unsafe { PostMessageW(Some(HWND(f as _)), M_LISTE, WPARAM(0), LPARAM(0)) };
        };
        let mut v = applications();
        let _ = effet("applications de la recherche", || {
            garder_liste(&liste, &v);
            Ok::<(), String>(())
        });
        v.extend(reglages());
        dire(v.clone());
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL) };
        v.extend(fichiers());
        dire(v);
    });
}

/// L'image du programme ou du fichier, sinon un dessin qui dit ce que c'est.
fn image(p: &Painter, i: Option<&Option<Rc<Bitmap>>>, l: &Trouve, r: Rect, ton: Color) {
    if let Some(Some(b)) = i {
        return p.image_fit(b, r, 1.0);
    }
    let g = match l.sorte {
        Sorte::Application => '\u{ECAA}',
        Sorte::Reglage => '\u{E713}',
        Sorte::Dossier | Sorte::Explorateur => '\u{E8B7}',
        Sorte::Fichier => '\u{E8A5}',
        Sorte::Calcul => '\u{E8EF}',
        Sorte::Web => '\u{E774}',
    };
    p.icon(g, r, (r.w.min(r.h) * 0.62).clamp(14.0, 26.0), ton);
}
/// Coupe un nom qui prendrait plus de deux lignes.
fn raccourcir(p: &Painter, t: &str, l: f32) -> String {
    let deux = p.height("a\na", 11.5, 500, l) + 1.0;
    if p.height(t, 11.5, 500, l) <= deux {
        return t.to_string();
    }
    let mut c: Vec<char> = t.chars().collect();
    while c.len() > 4 {
        c.pop();
        let essai = format!("{}…", c.iter().collect::<String>().trim_end());
        if p.height(&essai, 11.5, 500, l) <= deux {
            return essai;
        }
    }
    t.chars().take(4).collect()
}

fn point(l: LPARAM) -> (f32, f32) {
    (l.0 as i16 as f32, (l.0 >> 16) as i16 as f32)
}
fn sur_l_ecran() -> (i32, i32) {
    let mut p = POINT::default();
    let _ = unsafe { GetCursorPos(&mut p) };
    (p.x, p.y)
}
fn appuyee(v: VIRTUAL_KEY) -> bool {
    unsafe { GetKeyState(v.0 as i32) < 0 }
}
extern "system" fn messages(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_GETOBJECT {
        return lecteur::demande(f, w, l).unwrap_or_else(|| unsafe { DefWindowProcW(f, m, w, l) });
    }
    match m {
        M_LISTE => avec(|c| c.liste_prete()),
        M_IMAGES => avec(|c| c.images_pretes()),
        lecteur::M_ACCES => avec(lecteur::obeir),
        WM_ERASEBKGND => return LRESULT(1),
        WM_ACTIVATE => {
            lecteur::activer(w.0 & 0xffff != 0);
            avec(|c| {
            if w.0 & 0xffff != 0 {
                c.active = true;
                Ok(())
            } else if c.active {
                c.fermer()
            } else {
                Ok(())
            }
            })
        }
        WM_CHAR | WM_KEYDOWN => {
            // Donnée par Batteries.exe : ce qui a été tapé dans le menu Démarrer, sans regarder l'état du clavier à cet instant.
            const DONNEE: isize = 1;
            let (ctrl, maj, alt) = if l.0 == DONNEE { (false, false, false) } else { (appuyee(VK_CONTROL), appuyee(VK_SHIFT), appuyee(VK_MENU)) };
            let x = if m == WM_KEYDOWN { Some(('\0', VIRTUAL_KEY(w.0 as u16))) } else { char::from_u32(w.0 as u32).filter(|x| !x.is_control() && !(ctrl && !alt)).map(|x| (x, VIRTUAL_KEY(0))) };
            if let Some((x, t)) = x {
                FRAPPES.with(|v| v.borrow_mut().push_back((x, t, ctrl, maj)));
                frapper(f);
            }
        }
        WM_MOUSEMOVE => {
            let (x, y) = point(l);
            avec(|c| c.souris(x, y, sur_l_ecran()));
        }
        WM_MOUSELEAVE => {}
        WM_LBUTTONDOWN => {
            let (x, y) = point(l);
            avec(|c| c.appuyer(x, y, sur_l_ecran()));
            // Même quand la souris va plus vite que la fenêtre.
            unsafe { SetCapture(f) };
        }
        WM_LBUTTONUP => {
            let (x, y) = point(l);
            avec(|c| c.relacher(x, y, appuyee(VK_CONTROL)));
            let _ = unsafe { ReleaseCapture() };
        }
        // Prise par une autre fenêtre.
        WM_CAPTURECHANGED => avec(|c| c.lacher()),
        WM_CLOSE => avec(|c| c.fermer()),
        WM_TIMER if w.0 == T_FIN => {
            let _ = unsafe { DestroyWindow(f) };
        }
        WM_TIMER if w.0 == T_FRAPPES => {
            let _ = unsafe { KillTimer(Some(f), T_FRAPPES) };
            frapper(f);
        }
        #[cfg(feature = "scenario")]
        WM_TIMER if w.0 == essai::MINUTERIE => essai::etape(f),
        WM_DESTROY => {
            lecteur::fermer();
            #[cfg(feature = "scenario")]
            essai::finir();
            unsafe { PostQuitMessage(0) }
        }
        _ => return unsafe { DefWindowProcW(f, m, w, l) },
    }
    lecteur::dire();
    LRESULT(0)
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Le texte pâle se lit même devant une page blanche, et sur du noir en thème clair.
    #[test]
    fn texte_lisible() {
        let themes = crate::themes::FICHES.iter().flat_map(|x| [true, false].map(|sombre| (sombre, crate::couleurs::Theme::nouveau(sombre, x.ambiance).accent)));
        for (sombre, accent) in themes {
            let p = couleurs(sombre, accent);
            for (derriere, teinte) in [Color::WHITE, Color::BLACK].into_iter().flat_map(|d| [(d, p.tint.0), (d, p.tint.1)]) {
                let fond = derriere.mix(teinte.alpha(1.0), teinte.a);
                let vu = |c: Color| fond.mix(c.alpha(1.0), c.a);
                let (texte, pale) = (vu(p.text).contrast(fond), vu(p.dim).contrast(fond));
                assert!(texte >= 6.0 && pale >= 4.5, "{sombre} {accent:?} devant {derriere:?} : {texte} {pale}");
            }
            if sombre {
                let [r, g, b] = [p.tint.0.r, p.tint.0.g, p.tint.0.b].map(|x| x * p.tint.0.a);
                assert!(r.max(g).max(b) > 0.11, "le verre reste plus clair qu'un fond noir");
            }
        }
    }
    #[test]
    fn mots() {
        let t: Vec<char> = "bonjour le  monde ".chars().collect();
        assert_eq!([mot_avant(&t, 18), mot_avant(&t, 12), mot_avant(&t, 7), mot_avant(&t, 0)], [12, 8, 0, 0]);
    }
    #[test]
    fn les_plus_ouvertes_d_abord() {
        let c = |n: &str, id: &str| Chose::nouvelle(Sorte::Application, n.into(), "", format!("{APPLICATIONS}{id}"));
        let v = [c("Zoom", "z"), c("Paint", "p"), c("Écran", "e"), c("Steam", "s"), c("steam", "s2"), Chose::nouvelle(Sorte::Reglage, "Son".into(), "", "ms-settings:sound".into())];
        let k = |id: &str| format!("{APPLICATIONS}{id}");
        let r = mes_applications(&v, &HashMap::from([(k("p"), 2)]), &HashMap::from([(k("s"), 8), (k("ailleurs"), 90)]));
        assert_eq!(r.iter().map(|t| t.nom.as_str()).collect::<Vec<_>>(), ["Paint", "Steam", "Écran", "Zoom"]);
    }
}
