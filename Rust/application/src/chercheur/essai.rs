//! Le banc d'essai de la fenêtre de recherche : une suite d'ordres, et des photos d'elle seule. Rien ne passe par le clavier ni la souris de la personne.
use super::*;
use std::fmt::Write;
use std::path::{Path, PathBuf};

pub const MINUTERIE: usize = 9;
struct Jeu {
    ordres: Vec<String>,
    sortie: PathBuf,
    note: String,
}
thread_local! { static JEU: RefCell<Option<Jeu>> = const { RefCell::new(None) }; }

pub fn preparer(f: HWND, ordres: Option<&String>) {
    let Some(p) = ordres.map(PathBuf::from) else { return };
    let ordres = std::fs::read_to_string(&p).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).rev().map(String::from).collect();
    JEU.set(Some(Jeu { ordres, sortie: p.parent().unwrap_or(Path::new("")).into(), note: String::new() }));
    unsafe { SetTimer(Some(f), MINUTERIE, 500, None) };
}
/// La fenêtre se ferme, à la fin des ordres ou parce qu'un résultat a été ouvert.
pub fn finir() {
    let faits = std::mem::take(&mut *crate::donnees::NOTES.lock().unwrap_or_else(|e| e.into_inner()));
    let manque = std::mem::take(&mut *crate::langue::MANQUANTS.lock().unwrap_or_else(|e| e.into_inner()));
    if let Some(j) = JEU.take() {
        let _ = std::fs::write(j.sortie.join("notes.txt"), format!("{}fait : {faits:?}\nsans traduction : {manque:?}\n", j.note));
    }
}
pub fn etape(f: HWND) {
    let Some((ordre, sortie)) = JEU.with(|j| j.borrow_mut().as_mut().and_then(|j| Some((j.ordres.pop()?, j.sortie.clone())))) else { return };
    let (quoi, reste) = ordre.split_once(' ').unwrap_or((&ordre, ""));
    let mut dit = String::new();
    match quoi {
        "taper" => reste.chars().for_each(|x| avec(|c| c.inserer(&x.to_string()))),
        "touche" => {
            let (ctrl, nom) = reste.strip_prefix("Ctrl+").map_or((false, reste), |n| (true, n));
            let v = match nom {
                "Bas" => VK_DOWN,
                "Haut" => VK_UP,
                "Droite" => VK_RIGHT,
                "Entree" => VK_RETURN,
                "Echap" => VK_ESCAPE,
                "Retour" => VK_BACK,
                "Tout" => VK_A,
                _ => return,
            };
            avec(|c| c.touche(v, ctrl, false));
        }
        "clic" => avec(|c| {
            let Some(z) = reste.parse::<usize>().ok().and_then(|n| c.zones.get(n).copied()) else { return Ok(()) };
            let v = c.verre.target().rect;
            let (x, y) = (v.x + z.cx() * c.k, v.y + z.cy() * c.k);
            c.souris(x, y, (0, 0))?;
            c.appuyer(x, y, (0, 0))?;
            c.relacher(x, y, false)
        }),
        // Prise par la ligne où l'on écrit, tirée en dix pas, puis lâchée.
        "tirer" => avec(|c| {
            let mut n = reste.split(' ').map(|n| n.parse::<i32>().unwrap_or(0));
            let (dx, dy) = (n.next().unwrap_or(0), n.next().unwrap_or(0));
            let v = c.verre.target().rect;
            let (x, y) = (v.x + 200.0 * c.k, v.y + 30.0 * c.k);
            c.appuyer(x, y, (0, 0))?;
            for i in 1..=10 {
                c.souris(x, y, (dx * i / 10, dy * i / 10))?;
            }
            c.relacher(x, y, false)
        }),
        "place" => avec(|c| {
            let (v, mut r) = (c.verre.target().rect, RECT::default());
            unsafe { GetWindowRect(c.f, &mut r)? };
            let _ = writeln!(dit, "verre {},{} {}x{}, décalé de {}, fenêtre {},{} {}x{}", r.left as f32 + v.x, r.top as f32 + v.y, v.w, v.h, c.decale, r.left, r.top, r.right - r.left, r.bottom - r.top);
            Ok(())
        }),
        "lignes" => avec(|c| {
            let _ = writeln!(dit, "« {} », choisi {}, {} choses", c.question(), c.choisi, c.choses.len());
            c.lignes.iter().for_each(|l| _ = writeln!(dit, "  {:?} | {} | {} | {}", l.sorte, l.nom, l.detail, l.ouvrir));
            Ok(())
        }),
        "photo" => _ = crate::scenario::photographier(f, &sortie.join(format!("{reste}.bmp"))),
        "attendre" => _ = writeln!(dit, "attendu"),
        "fin" => return drop(unsafe { DestroyWindow(f) }),
        _ => _ = writeln!(dit, "ordre inconnu : {ordre}"),
    }
    JEU.with(|j| j.borrow_mut().as_mut().map(|j| j.note += &dit));
}
