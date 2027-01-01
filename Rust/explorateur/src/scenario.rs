//! Pour les essais : joue une suite d'ordres, une ligne à la fois, dans la vraie fenêtre, sur un bureau que personne ne voit. Jamais dans une version livrée.
//!
//! `touche ctrl+maj+N`, `texte été`, `clic 300 200`, `double 300 200`, `droit 300 200`, `glisser_souris x y x y`, `glisser <nom> x y [ctrl]`, `roulette -3`, `attendre 200`, `calme`, `photo nom`, `noter`, `fin`.
use crate::appli::*;
use crate::fenetre::{avec, finir};
use crate::toile::Image;
use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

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
    JEU.with(|j| *j.borrow_mut() = Some(Jeu { lignes, dossier: ordres.parent().unwrap_or(Path::new(".")).into(), calme: None }));
    unsafe { SetTimer(Some(f), T_SCENARIO, 30, None) };
}
fn noter(d: &Path, s: &str) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(d.join("notes.txt")) {
        let _ = writeln!(f, "{s}");
    }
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
    let remettre = |o: &str| JEU.with(|j| j.borrow_mut().as_mut().map(|j| j.lignes.push(o.into())));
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
        "clic" | "double" | "ctrlclic" | "majclic" => {
            let t: &[VIRTUAL_KEY] = match quoi {
                "ctrlclic" => &[VK_CONTROL],
                "majclic" => &[VK_SHIFT],
                _ => &[],
            };
            tenir(t, true);
            souris(f, WM_MOUSEMOVE, n(0), n(1), 0);
            souris(f, WM_LBUTTONDOWN, n(0), n(1), 1);
            souris(f, WM_LBUTTONUP, n(0), n(1), 0);
            if quoi == "double" {
                souris(f, WM_LBUTTONDBLCLK, n(0), n(1), 1);
                souris(f, WM_LBUTTONUP, n(0), n(1), 0);
            }
            tenir(t, false);
        }
        "droit" => souris(f, WM_RBUTTONUP, n(0), n(1), 0),
        "milieu" => souris(f, WM_MBUTTONUP, n(0), n(1), 0),
        "cadre" => {
            souris(f, WM_LBUTTONDOWN, n(0), n(1), 1);
            souris(f, WM_MOUSEMOVE, n(2), n(3), 1);
            if v.get(4).is_none() {
                souris(f, WM_LBUTTONUP, n(2), n(3), 0);
            }
        }
        "roulette" => {
            let w = ((n(0) * 120.0) as i32) << 16;
            unsafe { SendMessageW(f, WM_MOUSEWHEEL, Some(WPARAM(w as u32 as usize)), Some(LPARAM(0))) };
        }
        "glisser" => {
            let (Some(p), k) = (avec(|a| a.onglet().chemins_choisis()), avec(|a| a.k).unwrap_or(1.0)) else { return };
            let t = if v.get(2) == Some(&"ctrl") { 8 } else { 0 };
            let p: Vec<(PathBuf, u32)> = p.into_iter().map(|p| { let d = p.is_dir(); (p, if d { 16 } else { 32 }) }).collect();
            // Pendant l'attente de la copie, les ordres suivants ne partent pas.
            unsafe { let _ = KillTimer(Some(f), T_SCENARIO); }
            noter(&d, &crate::glisser::simuler(f, &p, (n(0) * k) as i32, (n(1) * k) as i32, t));
            unsafe { SetTimer(Some(f), T_SCENARIO, 30, None); }
        }
        "virtuel" => {
            let k = avec(|a| a.k).unwrap_or(1.0);
            unsafe { let _ = KillTimer(Some(f), T_SCENARIO); }
            noter(&d, &crate::glisser::simuler_virtuel(f, v.get(2).unwrap_or(&"recu.txt"), "écrit par Windows", (n(0) * k) as i32, (n(1) * k) as i32));
            unsafe { SetTimer(Some(f), T_SCENARIO, 30, None); }
        }
        "taille" => unsafe {
            let k = avec(|a| a.k).unwrap_or(1.0);
            let _ = SetWindowPos(f, None, 0, 0, (n(0) * k) as i32, (n(1) * k) as i32, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
        },
        // L'aide tombe, comme si un module d'un autre logiciel l'emportait. Seulement la nôtre, par son numéro.
        "tuer" => {
            if let Some(n) = avec(|a| a.aide.numero()).flatten().filter(|n| *n != 0) {
                unsafe {
                    use windows::Win32::System::Threading::*;
                    if let Ok(h) = OpenProcess(PROCESS_TERMINATE, false, n) {
                        noter(&d, &format!("aide arrêtée : {}", TerminateProcess(h, 1).is_ok()));
                        let _ = CloseHandle(h);
                    }
                }
            }
        }
        // Un autre programme écrit un fichier dans le dossier d'essai.
        "ecrire" => drop(crate::operations::ESSAI.get().map(|e| std::fs::write(e.join(reste), b"venu d'ailleurs"))),
        "echelle" => unsafe {
            let dpi = (n(0) * 96.0) as usize;
            let z = RECT { left: 0, top: 0, right: (1100.0 * n(0)) as i32, bottom: (700.0 * n(0)) as i32 };
            SendMessageW(f, WM_DPICHANGED, Some(WPARAM(dpi | dpi << 16)), Some(LPARAM(&z as *const _ as isize)));
        },
        "theme" => drop(avec(|a| a.faire(Geste::Theme(n(0) as usize)))),
        "vue" => drop(avec(|a| a.faire(Geste::Vue([crate::reglages::Vue::Liste, crate::reglages::Vue::Icones, crate::reglages::Vue::Grandes][n(0) as usize])))),
        "faire" => drop(avec(|a| match reste {
            "options" => a.faire(Geste::Options),
            "apercu" => a.faire(Geste::Apercu),
            "carte" => a.faire(Geste::Carte),
            v => a.verbe(Box::leak(v.to_string().into_boxed_str())),
        })),
        "ouvrir" => drop(avec(|a| a.aller(Lieu::de(Path::new(reste)).unwrap_or(Lieu::Accueil)))),
        "attendre" => {
            unsafe { SetTimer(Some(f), T_SCENARIO, n(0) as u32, None) };
            return;
        }
        // Plus rien à lire, à copier ni à dessiner, depuis un petit moment.
        "calme" => {
            let ok = avec(|a| matches!(a.onglet().etat, Etat::Pret | Etat::Souci(_)) && !a.images.attend() && !a.menu_attend() && !a.operations_en_cours()) == Some(true);
            let depuis = JEU.with(|j| {
                let mut j = j.borrow_mut();
                let c = &mut j.as_mut()?.calme;
                if ok { Some(c.get_or_insert_with(Instant::now).elapsed()) } else { c.take(); None }
            });
            if depuis.is_none_or(|d| d < Duration::from_millis(350)) {
                remettre("calme");
            } else {
                JEU.with(|j| j.borrow_mut().as_mut().map(|j| j.calme = None));
            }
        }
        "photo" => {
            if let Some(i) = avec(photographier).flatten() {
                en_bmp(&i, &d.join(format!("{reste}.bmp")));
            }
        }
        // Ce que le menu montre, en mots : un niveau par ligne.
        "menu" => {
            let s = avec(|a| a.menu.as_ref().map(|m| m.niveaux.iter().map(|n| {
                let l: Vec<String> = n.lignes.iter().enumerate().map(|(i, l)| format!("{}{}{}{}{}", if n.sur == Some(i) { ">" } else { "" }, if l.permis { "" } else { "~" }, if l.coche { "v " } else { "" }, if l.texte.is_empty() { "--" } else { &l.texte }, if matches!(l.sous, crate::menu::Sous::Non) { "" } else { " +" })).collect();
                format!("\n    {:?} {}", &n.place[2..], l.join(" | "))
            }).collect::<String>())).flatten();
            noter(&d, &format!("{reste} menu : {}", s.unwrap_or("fermé".into())));
        }
        "clavier" => {
            unsafe { SendMessageW(f, WM_CONTEXTMENU, Some(WPARAM(0)), Some(LPARAM(-1))) };
        }
        "majdroit" => {
            tenir(&[VK_SHIFT], true);
            souris(f, WM_RBUTTONUP, n(0), n(1), 0);
            tenir(&[VK_SHIFT], false);
        }
        // Ce que la fenêtre montre, en mots.
        "noter" => {
            let s = avec(|a| {
                let o = a.onglet();
                let v: Vec<String> = o.choisis().iter().take(12).map(|i| o.liste.nom(*i).into_owned()).collect();
                let etat = match &o.etat { Etat::Souci(s) => format!("{s:?}"), Etat::Lecture(_) => "lecture".into(), Etat::Pret => "prêt".into() };
                format!("{reste} | {} onglets, {} | corbeille {:?} | {etat} | {} éléments, choisis {:?} | défile {:.0} | {:?} | {:?}", a.onglets.len(), o.lieu.nom(), a.corbeille.map(|c| c.1.n), o.ordre.len(), v, o.defile, a.bulle.as_ref().map(|b| &b.texte), a.question.as_ref().map(|q| &q.texte))
            });
            noter(&d, &s.unwrap_or_default());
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
            noter(&d, &format!("{reste} dessin : {:?}", v[7]));
        }
        "fin" => unsafe {
            let _ = KillTimer(Some(f), T_SCENARIO);
            let _ = PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0));
            return;
        },
        x => noter(&d, &format!("ordre inconnu : {x}")),
    }
    finir(f);
    if quoi != "glisser" {
        unsafe { SetTimer(Some(f), T_SCENARIO, 30, None) };
    }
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
