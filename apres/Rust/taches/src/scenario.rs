//! Pour les essais : joue une suite d'ordres, une ligne à la fois, dans la vraie fenêtre, sur un bureau que personne ne voit. Jamais dans une version livrée.
//!
//! `touche ctrl+maj+N`, `texte été`, `clic 300 200`, `double`, `droit`, `tirer x y vers [tenir]`, `lacher x y`, `survol`, `roulette -3`, `choisir <nom>`, `page services`, `attendre 200`, `calme`, `photo nom`, `noter`, `menu`, `chrono`, `theme 5`, `taille 900 600`, `echelle 1.5`, `faire <quoi>`, `question`, `quitter`, `fin`.
//! Ce qui changerait le PC est seulement noté, et seuls les programmes rangés dans le dossier `--essai` peuvent être touchés.
use crate::appli::*;
use crate::fenetre::{avec, finir};
use crate::toile::Image;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

static ESSAI: OnceLock<PathBuf> = OnceLock::new();
static NOTES: OnceLock<PathBuf> = OnceLock::new();
static FAUX: AtomicBool = AtomicBool::new(false);
pub fn dossier(d: PathBuf) {
    let _ = ESSAI.set(d);
}
/// Une liste inventée à la place des vrais programmes.
pub fn inventer() {
    FAUX.store(true, Ordering::Relaxed);
}
pub fn invente() -> bool {
    FAUX.load(Ordering::Relaxed)
}
/// Seulement un programme rangé dans le dossier d'essai.
pub fn permis(chemin: Option<&Path>) -> bool {
    let bas = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\");
    match (chemin, ESSAI.get()) {
        (Some(c), Some(d)) => bas(c).starts_with(&format!("{}\\", bas(d).trim_end_matches('\\'))),
        _ => cfg!(test),
    }
}
/// À la place de ce qui changerait le PC.
pub fn noter(s: &str) {
    use std::io::Write;
    let Some(d) = NOTES.get() else { return };
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("notes.txt")) {
        let _ = writeln!(f, "{s}");
    }
}
struct Jeu {
    lignes: Vec<String>,
    dossier: PathBuf,
    calme: Option<Instant>,
}
thread_local! {
    static JEU: RefCell<Option<Jeu>> = const { RefCell::new(None) };
}
pub fn commencer(f: HWND, ordres: &Path) {
    let s = std::fs::read_to_string(ordres).unwrap_or_default();
    let mut lignes: Vec<String> = s.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
    lignes.reverse();
    let dossier: PathBuf = ordres.parent().unwrap_or(Path::new(".")).into();
    let _ = NOTES.set(dossier.clone());
    JEU.with(|j| *j.borrow_mut() = Some(Jeu { lignes, dossier, calme: None }));
    unsafe { SetTimer(Some(f), T_SCENARIO, 30, None) };
}
fn tenir(v: &[VIRTUAL_KEY], oui: bool) {
    // Seulement pour ce fil : le clavier de la personne n'est pas touché.
    unsafe {
        let mut e = [0u8; 256];
        let _ = GetKeyboardState(&mut e);
        v.iter().for_each(|k| e[k.0 as usize] = if oui { 0x80 } else { 0 });
        let _ = SetKeyboardState(&e);
    }
}
fn touche(f: HWND, s: &str) {
    let mut avec_ = vec![];
    let mut k = VIRTUAL_KEY(0);
    for m in s.split('+') {
        match m.to_lowercase().as_str() {
            "ctrl" => avec_.push(VK_CONTROL),
            "maj" => avec_.push(VK_SHIFT),
            "alt" => avec_.push(VK_MENU),
            "entree" => k = VK_RETURN,
            "echap" => k = VK_ESCAPE,
            "haut" => k = VK_UP,
            "bas" => k = VK_DOWN,
            "gauche" => k = VK_LEFT,
            "droite" => k = VK_RIGHT,
            "debut" => k = VK_HOME,
            "fin" => k = VK_END,
            "tab" => k = VK_TAB,
            "suppr" => k = VK_DELETE,
            "retour" => k = VK_BACK,
            "espace" => k = VK_SPACE,
            "pagebas" => k = VK_NEXT,
            x if x.starts_with('f') && x.len() > 1 => k = VIRTUAL_KEY(VK_F1.0 + x[1..].parse::<u16>().unwrap_or(1) - 1),
            x => k = VIRTUAL_KEY(x.to_uppercase().bytes().next().unwrap_or(0) as u16),
        }
    }
    tenir(&avec_, true);
    unsafe {
        let ou = avec(|a| a.champ.as_ref().map(|c| c.fenetre)).flatten().unwrap_or(f);
        SendMessageW(ou, if avec_.contains(&VK_MENU) { WM_SYSKEYDOWN } else { WM_KEYDOWN }, Some(WPARAM(k.0 as usize)), Some(LPARAM(1)));
    }
    tenir(&avec_, false);
}
fn souris(f: HWND, m: u32, x: f32, y: f32, w: usize) {
    let k = avec(|a| a.k).unwrap_or(1.0);
    let l = ((y * k) as i32) << 16 | ((x * k) as i32 & 0xffff);
    unsafe { SendMessageW(f, m, Some(WPARAM(w)), Some(LPARAM(l as isize))) };
}
pub fn suivant(f: HWND) {
    let Some((ordre, d)) = JEU.with(|j| {
        let mut j = j.borrow_mut();
        let j = j.as_mut()?;
        Some((j.lignes.pop().unwrap_or("fin".into()), j.dossier.clone()))
    }) else { return };
    let (quoi, reste) = ordre.split_once(' ').unwrap_or((&ordre, ""));
    let v: Vec<&str> = reste.split_whitespace().collect();
    let n = |i: usize| v.get(i).and_then(|x| x.parse::<f32>().ok()).unwrap_or(0.0);
    match quoi {
        "touche" => touche(f, reste),
        "texte" => {
            let ou = avec(|a| a.champ.as_ref().map(|c| c.fenetre)).flatten().unwrap_or(f);
            for c in reste.encode_utf16() {
                unsafe { SendMessageW(ou, WM_CHAR, Some(WPARAM(c as usize)), Some(LPARAM(1))) };
            }
        }
        "survol" => souris(f, WM_MOUSEMOVE, n(0), n(1), 0),
        "clic" | "double" => {
            souris(f, WM_MOUSEMOVE, n(0), n(1), 0);
            souris(f, WM_LBUTTONDOWN, n(0), n(1), 1);
            souris(f, WM_LBUTTONUP, n(0), n(1), 0);
            if quoi == "double" {
                souris(f, WM_LBUTTONDBLCLK, n(0), n(1), 1);
                souris(f, WM_LBUTTONUP, n(0), n(1), 0);
            }
        }
        "tirer" => {
            // Par petits pas, comme une vraie main.
            souris(f, WM_MOUSEMOVE, n(0), n(1), 0);
            souris(f, WM_LBUTTONDOWN, n(0), n(1), 1);
            (1..=8).for_each(|i| souris(f, WM_MOUSEMOVE, n(0) + (n(2) - n(0)) * i as f32 / 8.0, n(1), 1));
            if v.len() < 4 {
                souris(f, WM_LBUTTONUP, n(2), n(1), 0);
            }
        }
        "lacher" => souris(f, WM_LBUTTONUP, n(0), n(1), 0),
        "droit" => souris(f, WM_RBUTTONUP, n(0), n(1), 0),
        "roulette" => {
            let w = ((n(0) * 120.0) as i32) << 16;
            unsafe { SendMessageW(f, WM_MOUSEWHEEL, Some(WPARAM(w as u32 as usize)), Some(LPARAM(0))) };
        }
        "page" => drop(avec(|a| if let Some(p) = Page::de(reste) { a.faire(Geste::Page(p)) })),
        // La première ligne dont le nom commence ainsi.
        "choisir" => drop(avec(|a| {
            let id = a.rangs.iter().find(|r| plat(&r.nom).starts_with(&plat(reste))).map(|r| r.id.clone());
            a.choisir(id);
            a.montrer_choix();
        })),
        "volet" => drop(avec(|a| if let Some(v) = a.volets().get(n(0) as usize) { a.faire(Geste::Volet(v.cle.clone())) })),
        "faire" => drop(avec(|a| match reste {
            "fin" => a.faire(Geste::Fin),
            "force" => a.faire(Geste::FinDeForce),
            "arbre" => a.faire(Geste::FinArbre),
            "coeurs" => a.faire(Geste::Affinite),
            "executer" => a.faire(Geste::Executer),
            "options" => a.faire(Geste::Options),
            "remplacer" => a.faire(Geste::Remplacer),
            "explorateur" => a.faire(Geste::Explorateur),
            "arreter" => a.faire(Geste::Service(crate::services::Ordre::Arreter)),
            "basse" => a.faire(Geste::Priorite(5)),
            "elever" => a.faire(Geste::Elever),
            "windows" => a.faire(Geste::CeluiDeWindows),
            x => noter(&format!("geste inconnu : {x}")),
        })),
        // Attend que la question se laisse répondre.
        "repondre" => {
            if avec(|a| a.question.as_ref().is_none_or(|q| q.prete())) == Some(false) {
                JEU.with(|j| j.borrow_mut().as_mut().map(|j| j.lignes.push(ordre.clone())));
            } else {
                avec(|a| a.faire(Geste::Reponse(reste == "oui")));
            }
        }
        "taille" => unsafe {
            let k = avec(|a| a.k).unwrap_or(1.0);
            let _ = SetWindowPos(f, None, 0, 0, (n(0) * k) as i32, (n(1) * k) as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        },
        "echelle" => unsafe {
            let dpi = (n(0) * 96.0) as usize;
            let z = RECT { left: 0, top: 0, right: (1100.0 * n(0)) as i32, bottom: (700.0 * n(0)) as i32 };
            SendMessageW(f, WM_DPICHANGED, Some(WPARAM(dpi | dpi << 16)), Some(LPARAM(&z as *const _ as isize)));
        },
        "theme" => drop(avec(|a| a.faire(Geste::Theme(n(0) as usize)))),
        "clavier" => {
            unsafe { SendMessageW(f, WM_CONTEXTMENU, Some(WPARAM(0)), Some(LPARAM(-1))) };
        }
        "attendre" => {
            unsafe { SetTimer(Some(f), T_SCENARIO, n(0) as u32, None) };
            return;
        }
        // Tout est lu et rien n'est en route, depuis un petit moment.
        "calme" => {
            let ok = avec(|a| a.releves > 1 && !a.fiches.attend() && a.en_route.is_empty() && (a.page != Page::Services || a.services.is_some()) && (a.page != Page::Demarrage || a.entrees.is_some())) == Some(true);
            let depuis = JEU.with(|j| {
                let mut j = j.borrow_mut();
                let c = &mut j.as_mut()?.calme;
                if ok { Some(c.get_or_insert_with(Instant::now).elapsed()) } else { c.take(); None }
            });
            JEU.with(|j| j.borrow_mut().as_mut().map(|j| if depuis.is_none_or(|d| d < Duration::from_millis(350)) { j.lignes.push("calme".into()) } else { j.calme = None }));
        }
        "photo" => {
            if let Some(i) = avec(photographier).flatten() {
                en_bmp(&i, &d.join(format!("{reste}.bmp")));
            }
        }
        "menu" => {
            let s = avec(|a| a.menu.as_ref().map(|m| m.niveaux.iter().map(|n| {
                let l: Vec<String> = n.lignes.iter().enumerate().map(|(i, l)| format!("{}{}{}{}{}", if n.sur == Some(i) { ">" } else { "" }, if l.permis { "" } else { "~" }, if l.coche { "v " } else { "" }, if l.texte.is_empty() { "--" } else { &l.texte }, if l.sous.is_empty() { "" } else { " +" })).collect();
                format!("\n    {}", l.join(" | "))
            }).collect::<String>())).flatten();
            noter(&format!("{reste} menu : {}", s.unwrap_or("fermé".into())));
        }
        // Ce que la fenêtre montre, en mots.
        "noter" => {
            let s = avec(|a| {
                let choix = a.rang_choisi().map(|r| a.rangs[r].nom.clone());
                format!("{reste} | {} | {} lignes, choix {choix:?} | figée {} | {:?} | {:?} | panneau {}", a.page.mot(), a.rangs.len(), a.fige, a.bulle, a.question.as_ref().map(|q| format!("{} / {} [{}]", q.titre, q.texte, q.oui)), a.panneau.is_some())
            });
            noter(&s.unwrap_or_default());
        }
        // Les nombres du programme choisi.
        "mesures" => {
            let s = avec(|a| match &a.choix {
                Some(Id::Groupe(c) | Id::Proc(c)) => a.par_cle.get(c).map(|n| {
                    let p = &a.procs[*n];
                    format!("{reste} pid {} | processeur {:.2} | mémoire {:.1} Mo | disque {:.2} Mo/s | réseau {:?} Mo/s | carte {:.1} | ligne {} | chemin {}", p.cle.pid, p.cpu, p.memoire as f64 / 1048576.0, p.disque / 1048576.0, p.reseau.map(|r| (r / 10485.76).round() / 100.0), p.gpu, p.ligne.is_some(), p.chemin.is_some())
                }),
                _ => None,
            }).flatten();
            noter(&s.unwrap_or(format!("{reste} : rien de choisi")));
        }
        // Ce que tout le PC fait, et combien de programmes disent leur réseau.
        "tout" => {
            let s = avec(|a| format!("{reste} processeur {:.1}, {} cœurs, mémoire {} sur {}, {} disques, {} réseaux, {} cartes, {} programmes, {} avec réseau, {} avec ligne, admin {}", a.perf.cpu, a.perf.coeurs.len(), a.perf.pris >> 20, a.perf.total >> 20, a.perf.disques.len(), a.perf.reseaux.len(), a.perf.cartes.len(), a.procs.len(), a.procs.iter().filter(|p| p.reseau.is_some()).count(), a.procs.iter().filter(|p| p.ligne.is_some()).count(), a.admin));
            noter(&s.unwrap_or_default());
        }
        // Les premières lignes, dans l'ordre.
        "lignes" => {
            let s = avec(|a| a.rangs.iter().take(n(0) as usize).map(|r| format!("{}{}", if r.n.is_none() { "(parti) " } else { "" }, if r.nom.is_empty() { format!("{:?}", r.id) } else { r.nom.clone() })).collect::<Vec<_>>().join(" | "));
            noter(&s.unwrap_or_default());
        }
        // Le temps d'un dessin entier, au milieu de plusieurs.
        "chrono" => {
            let mut v = vec![];
            for _ in 0..15 {
                let c = Instant::now();
                avec(photographier);
                v.push(c.elapsed());
            }
            v.sort();
            noter(&format!("{reste} dessin : {:?}", v[7]));
        }
        // Ce que « --quitter » envoie.
        "quitter" => unsafe {
            let _ = KillTimer(Some(f), T_SCENARIO);
            noter("quitter");
            let _ = PostMessageW(Some(f), crate::fenetre::M_QUITTER, WPARAM(0), LPARAM(0));
            return;
        },
        "fin" => unsafe {
            let _ = KillTimer(Some(f), T_SCENARIO);
            let _ = PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0));
            return;
        },
        x => noter(&format!("ordre inconnu : {x}")),
    }
    finir(f);
    unsafe { SetTimer(Some(f), T_SCENARIO, 30, None) };
}
/// Toute la fenêtre, telle qu'elle se peint, avec le champ de Windows s'il y en a un.
fn photographier(a: &mut Appli) -> Option<Image> {
    let (w, h) = ((a.taille.0 * a.k).round() as i32, (a.taille.1 * a.k).round() as i32);
    a.peindre(RECT { left: 0, top: 0, right: w, bottom: h }).ok()?;
    let mut i = a.toile.as_ref()?.copie(w, h)?;
    if let Some(c) = &a.champ {
        unsafe {
            let mut z = RECT::default();
            let _ = GetWindowRect(c.fenetre, &mut z);
            let mut p = [POINT { x: z.left, y: z.top }];
            let _ = ScreenToClient(a.f, &mut p[0]);
            let (cw, ch) = (z.right - z.left, z.bottom - z.top);
            let e = GetDC(None);
            let (dc, b) = (CreateCompatibleDC(Some(e)), CreateCompatibleBitmap(e, cw, ch));
            let avant = SelectObject(dc, b.into());
            // Il demande ses couleurs à la fenêtre, qui est occupée ici : elles lui sont données après, à la main.
            SendMessageW(c.fenetre, WM_PRINT, Some(WPARAM(dc.0 as usize)), Some(LPARAM((PRF_CLIENT | PRF_ERASEBKGND) as isize)));
            SelectObject(dc, avant);
            let mut m = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: cw, biHeight: -ch, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut o = vec![0u32; (cw * ch) as usize];
            GetDIBits(dc, b, 0, ch as u32, Some(o.as_mut_ptr().cast()), &mut m, DIB_RGB_COLORS);
            let _ = DeleteDC(dc);
            let _ = DeleteObject(b.into());
            ReleaseDC(None, e);
            for y in 0..ch {
                for x in 0..cw {
                    let (px, py) = (p[0].x + x, p[0].y + y);
                    if (0..w).contains(&px) && (0..h).contains(&py) {
                        i.px[(py * w + px) as usize] = o[(y * cw + x) as usize] | 0xff00_0000;
                    }
                }
            }
        }
    }
    // Le menu, par-dessus, à sa place.
    let mut coin = POINT::default();
    unsafe { let _ = ClientToScreen(a.f, &mut coin); }
    let places: Vec<[i32; 4]> = a.menu.iter().flat_map(|m| m.niveaux.iter().filter(|n| !n.lignes.is_empty()).map(|n| n.place)).collect();
    for (n, p) in places.into_iter().enumerate() {
        let z = a.peindre_menu(n).ok()?;
        let p = [p[0] + z.left, p[1] + z.top, z.right - z.left, z.bottom - z.top];
        let b = a.toile.as_ref()?.copie_brute(p[2], p[3])?;
        for y in 0..p[3] {
            for x in 0..p[2] {
                let (px, py) = (p[0] - coin.x + x, p[1] - coin.y + y);
                if (0..w).contains(&px) && (0..h).contains(&py) {
                    let (s, o) = (b.px[(y * p[2] + x) as usize], &mut i.px[(py * w + px) as usize]);
                    let m = |d: u32| (s >> d & 255) + ((*o >> d & 255) * (255 - (s >> 24)) + 127) / 255;
                    *o = 0xff00_0000 | m(16) << 16 | m(8) << 8 | m(0);
                }
            }
        }
    }
    Some(i)
}
fn en_bmp(i: &Image, f: &Path) {
    let mut o: Vec<u8> = vec![0x42, 0x4d];
    let n = i.px.len() as u32 * 4;
    for x in [54 + n, 0, 54, 40, i.w, (-(i.h as i32)) as u32, 1 | 32 << 16, 0, n, 2835, 2835, 0, 0] {
        o.extend(x.to_le_bytes());
    }
    o.extend(i.px.iter().flat_map(|p| p.to_le_bytes()));
    let _ = std::fs::write(f, o);
}
