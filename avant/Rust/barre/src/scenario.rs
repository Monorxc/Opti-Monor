//! La barre se met elle-même dans chaque situation et note ce qui se passe, sans toucher à la vraie souris, au vrai clavier,
//! aux vraies fenêtres ni à la musique. Compilé seulement avec `--features scenario`.
use super::*;
use crate::widgets::Widget;
use crate::avis::Avis;
use crate::depart_panneau::Geste;
use crate::fenetres::Programme;
use crate::musique::Piste;
use crate::panneau::{Action, ONGLETS};
use crate::reglages::Cote;
use crate::recherche::{Bouton, Energie};
use smooth_shapes::Rect;
use std::cell::Cell;
use std::sync::Arc;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_CLOAK};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};

pub const MINUTERIE: usize = 50;
pub const PHOTOS: usize = 51;
pub const GLISSER: usize = 52;
pub const REMPLACE: usize = 53;
pub const EXPOSER: usize = 54;
pub const ALLURES: usize = 55;
pub const MEMOIRE: usize = 56;
pub const DUREE: usize = 57;
pub const LENTE: usize = 58;
pub const DISPOSITIONS: usize = 59;
pub const LARGEURS: usize = 60;
pub const REPLI: usize = 61;
/// Remplace l'écran et son échelle.
pub static ECRAN: std::sync::Mutex<Option<(RECT, f32)>> = std::sync::Mutex::new(None);
pub const CARTES: usize = 62;
/// Tout reste sous les autres fenêtres.
pub static SOUS: AtomicBool = AtomicBool::new(false);
/// Alt est tenu, pour la liste d'Alt + Tab.
pub static ALT: AtomicBool = AtomicBool::new(false);
thread_local! {
    static ATTENDU: Cell<u32> = const { Cell::new(0) };
    static PAS: Cell<usize> = const { Cell::new(0) };
    static JEU: Cell<isize> = const { Cell::new(0) };
    /// Ce que la barre aurait ouvert ou tapé.
    static FAIT: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
    static FAUX: RefCell<Vec<Programme>> = const { RefCell::new(vec![]) };
}
/// Combien de bureaux virtuels montrer (dizaines), et lequel est à l'écran (unités) ; zéro : les vrais.
static BUREAUX: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub fn bureaux() -> Option<(usize, usize)> {
    let n = BUREAUX.load(Ordering::Relaxed);
    (n > 0).then_some((n / 10, n % 10))
}
pub fn noter_touche(t: u16) {
    noter_ouverture(&format!("touche {t:x}"));
}
pub fn noter_ouverture(quoi: &str) {
    FAIT.with(|f| f.borrow_mut().push(quoi.to_string()));
}
fn faits() -> Vec<String> {
    FAIT.with(|f| std::mem::take(&mut *f.borrow_mut()))
}
fn dire(ok: bool, quoi: &str, vu: String) {
    use std::io::Write;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(journal().with_file_name("scenario.txt")) {
        let _ = writeln!(f, "{} {quoi} [{vu}]", if ok { "OK    " } else { "ECHEC " });
    }
}

// ------------------------------------------------------- Fausses fenêtres ------

/// Un son inventé, pour le panneau.
pub fn faux_son() -> crate::son::Son {
    use crate::son::{Son, Sortie, Voix, SYSTEME};
    let sortie = |id: &str, nom: &str, choisie| Sortie { id: id.into(), nom: nom.into(), choisie };
    let voix = |chemin: &str, volume, muette| Voix { cle: chemin.to_lowercase(), chemin: chemin.into(), volume, muette };
    let en = langue::anglais();
    Son {
        volume: Some((0.45, false)),
        micro: Some((0.8, false)),
        sorties: vec![sortie("1", if en { "Headphones" } else { "Casque" }, true), sortie("2", if en { "Speakers" } else { "Haut-parleurs" }, false)],
        voix: vec![voix(&systeme32("explorer.exe"), 0.8, false), voix(&systeme32("System32\\notepad.exe"), 0.5, true), voix(SYSTEME, 1.0, false)],
    }
}

extern "system" fn fausse(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_PAINT {
        unsafe {
            let mut p = PAINTSTRUCT::default();
            let dc = BeginPaint(f, &mut p);
            let mut r = RECT::default();
            let _ = GetClientRect(f, &mut r);
            let n = (f.0 as usize / 2) % 6;
            let c = [0x00f0e8e0, 0x00403830, 0x00e8f4ff, 0x00302420, 0x00e0f0e4, 0x00503020][n];
            let bloc = |a: i32, b: i32, c2: i32, d: i32, coul: u32| {
                let br = CreateSolidBrush(COLORREF(coul));
                FillRect(dc, &RECT { left: a, top: b, right: c2, bottom: d }, br);
                let _ = DeleteObject(br.into());
            };
            bloc(0, 0, r.right, r.bottom, c);
            bloc(0, 0, r.right / 5, r.bottom, c ^ 0x00181818);
            for i in 0..9 {
                bloc(r.right / 4, 60 + i * 70, r.right / 4 + (r.right / 3) + (i * 97) % (r.right / 4).max(1), 90 + i * 70, c ^ 0x00606060);
            }
            let _ = EndPaint(f, &p);
        }
        return LRESULT(0);
    }
    unsafe { DefWindowProcW(f, m, w, l) }
}
/// `cachee` : Windows la garde et la peint, mais ne la montre nulle part. Ses images en direct marchent quand même.
fn fausse_fenetre(titre: &str, l: i32, h: i32, cachee: bool) -> isize {
    unsafe {
        let module = GetModuleHandleW(None).map(|m| m.into()).ok();
        let c = WNDCLASSW { lpfnWndProc: Some(fausse), hInstance: module.unwrap_or_default(), lpszClassName: w!("OptiMonor.Fausse"), ..Default::default() };
        RegisterClassW(&c);
        let ex = if cachee { WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW } else { WINDOW_EX_STYLE(0) };
        let Ok(f) = CreateWindowExW(ex, w!("OptiMonor.Fausse"), &HSTRING::from(titre), WS_OVERLAPPEDWINDOW, 200, 120, l, h, None, None, module, None) else { return 0 };
        if cachee {
            let oui = BOOL(1);
            if DwmSetWindowAttribute(f, DWMWA_CLOAK, &oui as *const _ as _, 4).is_err() {
                let _ = DestroyWindow(f);
                return 0;
            }
        }
        let _ = SetWindowPos(f, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
        let _ = UpdateWindow(f);
        f.0 as isize
    }
}
fn systeme32(nom: &str) -> String {
    format!("C:\\Windows\\{nom}")
}
fn faux_programmes(cachees: bool) -> Vec<Programme> {
    let p = |exe: &str, f: &[(&str, i32, i32)]| {
        let chemin = systeme32(exe);
        Programme { cle: chemin.to_lowercase(), chemin, fenetres: f.iter().map(|(t, l, h)| fausse_fenetre(t, *l, *h, cachees)).collect() }
    };
    vec![
        p("explorer.exe", &[("Téléchargements", 1100, 700), ("Images de vacances", 1000, 720), ("Ce PC", 900, 620)]),
        p("System32\\notepad.exe", &[("Liste de courses.txt - Bloc-notes", 700, 900)]),
        p("System32\\cmd.exe", &[("Invite de commandes", 980, 512), ("Sauvegarde du dimanche", 980, 512)]),
        p("regedit.exe", &[("Éditeur du Registre", 1200, 700)]),
        p("System32\\charmap.exe", &[("Table des caractères", 480, 560)]),
    ]
}
/// Beaucoup de programmes, sans vraie fenêtre.
fn foule(n: usize) -> Vec<Programme> {
    let base = FAUX.with(|f| f.borrow().clone());
    let noms = ["System32\\mspaint.exe", "System32\\calc.exe", "System32\\dxdiag.exe", "System32\\mmc.exe", "System32\\Taskmgr.exe", "System32\\perfmon.exe", "System32\\cleanmgr.exe", "System32\\msinfo32.exe", "System32\\SnippingTool.exe", "System32\\osk.exe"];
    (0..n).map(|i| base.get(i).cloned().unwrap_or_else(|| Programme { cle: format!("faux{i}"), chemin: systeme32(noms[i % noms.len()]), fenetres: vec![base[i % base.len()].fenetres[0]] })).collect()
}

/// Avant que la barre ne s'installe : elle ne verra jamais les vrais programmes.
pub fn preparer(b: &mut Barre, args: &[String]) -> Result<()> {
    let sous = SOUS.load(Ordering::Relaxed);
    if !args.iter().any(|a| ["--photos", "--scenario", "--glisser", "--remplace", "--vitrine", "--allures", "--dispositions", "--largeurs", "--repli", "--cartes", "--memoire", "--duree", "--duree-lente"].contains(&a.as_str())) {
        return Ok(());
    }
    // « --bureaux 42 » avec l'un des autres : le repère de quatre bureaux, le troisième à l'écran.
    BUREAUX.store(crate::apres(args, "--bureaux").and_then(|n| n.parse().ok()).unwrap_or(0), Ordering::Relaxed);
    VITRINE.store(args.iter().any(|a| a == "--vitrine" || a == "--allures" || a == "--dispositions" || a == "--cartes" || a == "--largeurs" || a == "--repli"), Ordering::Relaxed);
    FOND.store(args.iter().any(|a| a == "--allures" || a == "--dispositions" || a == "--cartes" || a == "--largeurs" || a == "--repli") as usize, Ordering::Relaxed);
    let p = if VITRINE.load(Ordering::Relaxed) { programmes_de_windows() } else { faux_programmes(sous) };
    FAUX.with(|f| *f.borrow_mut() = p.clone());
    b.faux.0 = Some((-5000.0, -5000.0));
    b.faux.1 = p[0].fenetres.last().copied();
    b.faux.2 = Some(vec![]);
    b.faux.3 = Some(p);
    b.reglages.epingles = Some(vec![]);
    if b.opti.is_none() || VITRINE.load(Ordering::Relaxed) {
        b.opti = None;
        let une = |nom: &str, genre: &str, pourcent, charge| donnees::Batterie { nom: nom.into(), genre: genre.into(), pourcent, charge, mesure: maintenant() - 4000 };
        b.batteries = vec![une("Souris", "souris", 82, false), une("Casque", "casque", 46, true), une("Manette", "manette", 12, false)];
    }
    Ok(())
}

// --------------------------------------------------------------- Photos ------

/// Une de nos fenêtres, seule : rien d'autre de l'écran n'est photographié.
fn portrait(f: HWND) -> Option<(RECT, Vec<u8>)> {
    unsafe {
        let mut r = RECT::default();
        GetWindowRect(f, &mut r).ok()?;
        let (l, h) = (r.right - r.left, r.bottom - r.top);
        let ecran = GetDC(None);
        let m = CreateCompatibleDC(Some(ecran));
        let e = BITMAPINFOHEADER { biSize: 40, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut px = std::ptr::null_mut();
        let i = CreateDIBSection(None, &BITMAPINFO { bmiHeader: e, ..Default::default() }, DIB_RGB_COLORS, &mut px, None, 0).ok()?;
        let avant = SelectObject(m, i.into());
        let _ = PrintWindow(f, m, PRINT_WINDOW_FLAGS(3));
        let _ = GdiFlush();
        let v = std::slice::from_raw_parts(px as *const u8, (l * h * 4) as usize).to_vec();
        SelectObject(m, avant);
        let _ = (DeleteObject(i.into()), DeleteDC(m));
        ReleaseDC(None, ecran);
        Some((r, v))
    }
}
/// La barre et ce qui est ouvert, posés sur le fond d'écran. `large` : de quel x à quel x, en part de l'écran.
/// La clarté des fausses fenêtres sur les photos, plus un ; zéro : blanches, et seulement dans la vitrine.
static TEINTE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
fn photo(b: &Barre, nom: &str, large: (f32, f32)) {
    let k = b.k;
    let tout = b.ecran.right - b.ecran.left;
    let (x0, x1) = ((tout as f32 * large.0) as i32, (tout as f32 * large.1) as i32);
    let ouvert = b.panneau.p.ouverte || b.apercu.p.ouverte || b.recherche.p.ouverte || !crate::notifications::a_l_ecran().is_empty();
    let (l, h) = (x1 - x0, if b.bascule.is_some() { b.ecran.bottom - b.ecran.top } else if ouvert { (660.0 * k) as i32 } else { (if FOND.load(Ordering::Relaxed) > 0 { 130.0 } else { 90.0 } * k) as i32 });
    let y0 = if b.reglages.oui(Champ::Haut) { b.ecran.top } else { b.ecran.bottom - h };
    let papier = std::thread::spawn(|| decor::papiers().unwrap_or_default()).join().unwrap_or_default();
    let papier = papier.iter().find(|p| p.ecran == b.ecran);
    let mut px = vec![0u8; (l * h * 4) as usize];
    for y in 0..h {
        for x in 0..l {
            let c = papier.map_or([60.0; 3], |p| p.image.lire((x + x0) as f32 / 2.0, (y + y0 - b.ecran.top) as f32 / 2.0));
            let o = ((y * l + x) * 4) as usize;
            // Une fenêtre toute blanche, là où il y en a une.
            let (ex, ey) = (b.ecran.left + x0 + x, y0 + y);
            let blanche = (VITRINE.load(Ordering::Relaxed) || TEINTE.load(Ordering::Relaxed) > 0) && b.faux.2.iter().flatten().any(|f| (f.left..f.right).contains(&ex) && (f.top..f.bottom).contains(&ey));
            (0..3).for_each(|i| px[o + i] = if blanche { TEINTE.load(Ordering::Relaxed).wrapping_sub(1) } else { c[i] as u8 });
        }
    }
    for f in [b.s.f, b.panneau.p.s.f, b.apercu.p.s.f, b.recherche.p.s.f].into_iter().chain(b.bascule.as_ref().map(|x| x.p.s.f)).chain(crate::notifications::a_l_ecran()) {
        if !unsafe { IsWindowVisible(f) }.as_bool() {
            continue;
        }
        let Some((r, v)) = portrait(f) else { continue };
        let (large, haute) = (r.right - r.left, r.bottom - r.top);
        // Windows rend ces fenêtres posées sur du noir. Au bord, la part de la plaque dans le pixel se retrouve d'après son voisin le plus clair.
        let clair = |x: i32, y: i32| if x < 0 || y < 0 || x >= large || y >= haute { 0 } else { v[((y * large + x) * 4) as usize..][..3].iter().copied().max().unwrap_or(0) as u32 };
        for (n, p) in v.chunks_exact(4).enumerate() {
            let (x, y) = (r.left - b.ecran.left - x0 + n as i32 % large, r.top - y0 + n as i32 / large);
            // Windows rend du noir là où il n'y a rien.
            if x >= 0 && y >= 0 && x < l && y < h && p[..3] != [0, 0, 0] {
                let o = ((y * l + x) * 4) as usize;
                let (cx, cy) = (n as i32 % large, n as i32 / large);
                let autour = || (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (cx + dx, cy + dy)));
                let part = if autour().any(|a| clair(a.0, a.1) == 0) { clair(cx, cy) * 255 / autour().map(|a| clair(a.0, a.1)).max().unwrap_or(1).max(1) } else { 255 };
                (0..3).for_each(|i| px[o + i] = (p[i] as u32 + px[o + i] as u32 * (255 - p[3] as u32 * part / 255) / 255).min(255) as u8);
            }
        }
    }
    let e = BITMAPINFOHEADER { biSize: 40, biWidth: l, biHeight: -h, biPlanes: 1, biBitCount: 32, ..Default::default() };
    let mut o = b"BM".to_vec();
    o.extend((54 + px.len() as u32).to_le_bytes());
    o.extend([0; 4]);
    o.extend(54u32.to_le_bytes());
    o.extend(unsafe { std::slice::from_raw_parts(&e as *const _ as *const u8, 40) });
    o.extend(px);
    let _ = std::fs::write(journal().with_file_name(format!("{nom}.bmp")), o);
}
/// Ce que ce fil a demandé au processeur, en millisecondes : le reste du temps, il attend quelqu'un.
fn travail() -> u64 {
    use windows::Win32::System::Threading::{GetCurrentThread, GetThreadTimes};
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    let _ = unsafe { GetThreadTimes(GetCurrentThread(), a, b, c, d) };
    (t[2].dwLowDateTime as u64 + t[3].dwLowDateTime as u64) / 10_000
}
/// Ce que la barre a noté, sauf ses lenteurs : un scénario fait exprès cent réglages dans un seul message.
fn notes() -> String {
    std::fs::read_to_string(journal()).unwrap_or_default().lines().filter(|l| !l.contains("n'a pas répondu")).collect::<Vec<_>>().join("\n")
}
/// Chaque réglette tenue jusqu'à ses deux bouts, seule puis avec les autres au plus grand, dans chaque forme (`--glisser` avec `EXTREMES`, l'échelle
/// de l'écran). Ce qui va être fait est noté avant : une barre figée dit où.
fn extremes(b: &mut Barre, n: usize, k: f32) -> Result<()> {
    const TOUTES: [Champ; 6] = [Champ::Hauteur, Champ::Cote, Champ::Serre, Champ::Petites, Champ::Rond, Champ::Jour];
    let note = |t: String| {
        use std::io::Write;
        let _ = std::fs::OpenOptions::new().create(true).append(true).open(journal().with_file_name("extremes.txt")).and_then(|mut f| writeln!(f, "{t}"));
    };
    if n == 0 {
        if k != 1.0 {
            let e = b.ecran;
            *ECRAN.lock().unwrap_or_else(|e| e.into_inner()) = Some((e, k));
        }
        b.ouvrir(Detail::Reglages)?;
        return b.agir(Action::Onglet(panneau::ALLURE));
    }
    // Une seule réglette, secouée sans arrêt près du maximum : ce que fait une main qui hésite.
    if std::env::var_os("SECOUER").is_some() {
        if n > 90 {
            dire(true, "une réglette secouée", String::new());
            unsafe { PostQuitMessage(0) };
            return Ok(());
        }
        let (c, d) = (TOUTES[(n / 9) % 2], travail());
        let mut temps = vec![];
        for x in 0..6 {
            let t = Instant::now();
            b.reglages.mettre(c, panneau::bornes(c).1 - (x % 3) as i32 * 4);
            b.peindre_panneau()?;
            b.appliquer(x == 5)?;
            temps.push(t.elapsed().as_millis());
        }
        note(format!("{n} {c:?} {temps:?}, processeur {} ms ; {}", travail() - d, crate::etapes()));
        return Ok(());
    }
    let (forme, tour) = ((n - 1) / 20, (n - 1) % 20);
    if forme == 4 {
        dire(true, "toutes les réglettes vont jusqu'au bout", String::new());
        unsafe { PostQuitMessage(0) };
        return Ok(());
    }
    if tour == 0 {
        for (c, v) in [(Champ::Colle, (forme & 1) as i32), (Champ::Haut, (forme >> 1) as i32)] {
            b.agir(Action::Regler(c, v))?;
        }
    }
    let (c, part) = (TOUTES[tour % 5], [1.0, 0.0, 1.0, 1.0][tour / 5]);
    let Some(z) = zone(b, |a| *a == Action::Glisser(c)) else { return Ok(()) };
    note(format!("échelle {k}, forme {forme}, {c:?} à {part}"));
    let depart = travail();
    let t = Instant::now();
    let p = b.panneau.p.a_l_ecran();
    let en = |x: f32| (p.x + (z.x + z.w * x) * b.k, p.y + z.cy() * b.k);
    let (debut, fin) = (en(0.5), en(part));
    b.faux.0 = Some(debut);
    b.appuyer_panneau()?;
    let mut temps = vec![t.elapsed().as_millis()];
    for x in [0.6, 0.8, 1.0] {
        b.faux.0 = Some((debut.0 + (fin.0 - debut.0) * x, debut.1));
        b.souris_panneau(false)?;
        temps.push(t.elapsed().as_millis());
        b.relire();
        b.relire_epingles();
        temps.push(t.elapsed().as_millis());
        b.installer()?;
        temps.push(t.elapsed().as_millis());
        b.replacer_panneau()?;
        temps.push(t.elapsed().as_millis());
        b.revoir_les_doubles()?;
        temps.push(t.elapsed().as_millis());
    }
    b.relacher_panneau()?;
    temps.push(t.elapsed().as_millis());
    b.fenetres()?;
    note(format!("    étapes {temps:?}, processeur {} ms ; {} + {} icônes, {} programmes, {} entrées", travail() - depart, b.avis.len(), b.caches.len(), b.programmes.len(), b.entrees.len()));
    let (ms, v) = (t.elapsed().as_millis(), b.reglages.de(c));
    note(format!("    {v} en {ms} ms, fenêtre {:?}, panneau {:?}", b.dim, b.panneau.p.a_l_ecran()));
    if ms > 800 {
        dire(false, "une réglette au bout ne fige pas la barre", format!("{c:?} à {v}, échelle {k}, forme {forme} : {ms} ms"));
    }
    Ok(())
}
/// Une réglette qu'on fait glisser sans s'arrêter, une image toutes les 30 ms, puis plus rien (`--glisser`).
pub fn glisser(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    if let Ok(k) = std::env::var("EXTREMES") {
        return extremes(b, n as usize, k.parse().unwrap_or(1.0));
    }
    if n == 0 {
        b.ouvrir(Detail::Reglages)?;
        b.agir(Action::Onglet(panneau::ALLURE))?;
    } else if n < 200 {
        let x = (n as i32 * 3) % 100;
        let (c, v) = [(Champ::Verre, x), (Champ::Cote, 14 + x / 4), (Champ::Hauteur, 34 + x / 4), (Champ::Rond, 20 + x / 2)][n / 50];
        b.reglages.mettre(c, v);
        let t = Instant::now();
        b.appliquer(false)?;
        FAIT.with(|f| f.borrow_mut().push(format!("{:.1}", t.elapsed().as_secs_f32() * 1000.0)));
    } else if n == 200 {
        let mut v: Vec<f32> = faits().iter().filter_map(|t| t.parse().ok()).collect();
        v.sort_by(f32::total_cmp);
        dire(v[v.len() * 9 / 10] < 30.0, "une réglette glisse sans à-coups", format!("moitié sous {} ms, neuf sur dix sous {} ms, au plus {} ms", v[v.len() / 2], v[v.len() * 9 / 10], v[v.len() - 1]));
        b.fermer_panneau()?;
    }
    Ok(())
}
fn milieu_ecran(r: Rect) -> (f32, f32) {
    (r.cx(), r.cy())
}
fn viser(b: &mut Barre, p: (f32, f32)) -> Result<()> {
    b.faux.0 = Some(p);
    b.souris(false)
}
fn viser_cible(b: &mut Barre, c: Cible) -> Result<()> {
    let p = milieu_ecran(b.place_de(c));
    viser(b, p)
}
fn partir(b: &mut Barre) -> Result<()> {
    b.faux.0 = Some((-5000.0, -5000.0));
    b.souris(true)
}

/// Obéit à un pilote, un mot à la fois, écrit dans `ordre.txt` (`--cartes`) : les notifications viennent de sa fausse base.
pub fn cartes(b: &mut Barre) -> Result<()> {
    if PAS.replace(PAS.get() + 1) == 0 {
        b.musique.pauser(true);
        b.suivi_avis.pauser(true);
        b.suivi = Arc::new(systeme::Suivi::default());
        b.refaire(true)?;
    }
    let ou = journal().with_file_name("ordre.txt");
    let Ok(t) = std::fs::read_to_string(&ou) else { return Ok(()) };
    let _ = std::fs::remove_file(&ou);
    let mut m = t.split_whitespace();
    match (m.next().unwrap_or(""), m.next().unwrap_or("")) {
        ("photo", n) => photo(b, n, (0.0, 1.0)),
        ("lire", _) => crate::notifications::arrivee(),
        ("liste", _) => crate::notifications::basculer(b.s.f),
        ("fond", n) => {
            FOND.store(n.parse().unwrap_or(0), Ordering::Relaxed);
            b.papier_vieux = true;
            b.relire();
            b.installer()?;
        }
        ("faits", _) => dire(true, "faits", faits().join(", ")),
        ("jeu", n) => b.cachee = n == "oui",
        // Une fenêtre sous la barre : elle se replie en trait.
        ("plier", n) => {
            partir(b)?;
            b.agir(Action::Facon(0))?;
            b.faux.2 = Some(if n == "oui" { vec![b.ecran] } else { vec![] });
            b.fenetres()?;
        }
        // Les bureaux : « montrer 42 » en dessine quatre, le troisième à l'écran ; les autres mots agissent sur les vraies fenêtres du bureau invisible.
        ("montrer", n) => {
            BUREAUX.store(n.parse().unwrap_or(0), Ordering::Relaxed);
            b.fenetres()?;
            b.refaire(true)?;
        }
        ("nouveau", _) => crate::bureaux_ici::creer(),
        ("clic", n) => cliquer(b, Cible::Virtuel(n.parse().unwrap_or(0)))?,
        ("survol", n) => viser_cible(b, Cible::Virtuel(n.parse().unwrap_or(0)))?,
        ("partir", _) => partir(b)?,
        ("tout", n) => {
            b.reglages.mettre(Champ::ToutBureau, (n == "oui") as i32);
            crate::bureaux_ici::tout_montrer(n == "oui");
        }
        ("remontrer", _) => crate::bureaux_ici::tout_remontrer(),
        ("bureaux", _) => {
            crate::bureaux_ici::regarder();
            let titres = |f: fn(HWND) -> bool| fenetres::toutes().into_iter().filter(|x| f(fenetres::h(*x))).map(fenetres::titre).collect::<Vec<_>>().join(", ");
            let p = b.place_de(Cible::Virtuels);
            dire(true, "bureaux", format!("{:?} ici : {} ; dans la barre : {} ; large de {:.0}", crate::bureaux_ici::etat(), titres(fenetres::compte), titres(fenetres::listee), p.w));
        }
        ("haut", n) => {
            b.reglages.mettre(Champ::Haut, (n == "oui") as i32);
            b.installer()?;
        }
        ("ecran", n) => mettre_l_ecran(b, match n { "debout" => Some((1080, 1920, 1.0)), "couche" => Some((1920, 1080, 1.0)), _ => None })?,
        // Où en est la barre, et la place des cartes.
        ("ou", _) => dire(true, "ou", format!("repliée {} retirée {} trait {:?} barre {:?} écart {}", b.repliee(), b.retiree, b.repliee().then(|| b.le_trait().rect), b.place_barre(), crate::notifications::ecart(b))),
        _ => {}
    }
    Ok(())
}

// ------------------------------------------------------------- La vitrine ------

/// Deux photos à montrer (`--vitrine`) : fond inventé, musique inventée, programmes livrés avec Windows. Rien de ce PC.
pub static VITRINE: AtomicBool = AtomicBool::new(false);
/// Le fond des photos : celui de la vitrine, puis un très coloré, un clair, un sombre et un damier.
pub static FOND: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// Un ciel du soir, le même quel que soit l'écran.
pub fn degrades() -> Vec<verre::papier::Papier> {
    let mele = |a: [f32; 3], b: [f32; 3], x: f32| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * x);
    let doux = |x: f32| { let x = x.clamp(0.0, 1.0); x * x * (3.0 - 2.0 * x) };
    // Bleu, vert, rouge.
    let (haut, milieu, bas) = ([84.0, 48.0, 32.0], [122.0, 76.0, 66.0], [118.0, 96.0, 128.0]);
    let faux = ECRAN.lock().unwrap_or_else(|e| e.into_inner()).map(|e| e.0);
    let vrais = barre::ecrans().into_iter().map(|m| barre::infos(m).rcMonitor);
    faux.into_iter()
        .chain(vrais.filter(|_| faux.is_none()))
        .map(|r| {
            let (l, h) = (((r.right - r.left) / verre::papier::PAS) as usize, ((r.bottom - r.top) / verre::papier::PAS) as usize);
            let mut image = verre::optique::Image::unie(l, h, [0; 3]);
            for (n, p) in image.px.iter_mut().enumerate() {
                let (x, y) = ((n % l) as f32 / l as f32, (n / l) as f32 / h as f32);
                let lueur = |cx: f32, cy: f32, t: f32| doux(1.0 - ((x - cx).powi(2) + (y - cy).powi(2)).sqrt() / t);
                let autre = match FOND.load(Ordering::Relaxed) {
                    1 => Some([([122.0, 178.0, 255.0], 0.14, 0.18, 0.75), ([255.0, 122.0, 144.0], 0.86, 0.15, 0.7), ([228.0, 138.0, 63.0], 0.98, 1.0, 0.6), ([200.0, 184.0, 32.0], 0.6, 1.1, 0.5)].iter().fold([165.0, 110.0, 215.0], |c, l| mele(c, l.0, lueur(l.1, l.2, l.3)))),
                    2 => Some(mele([250.0, 246.0, 240.0], [240.0, 226.0, 236.0], doux(x))),
                    3 => Some(mele([22.0, 14.0, 12.0], [44.0, 22.0, 30.0], lueur(0.6, 0.9, 0.6))),
                    5 => Some([0.0; 3]),
                    4 => Some(if ((x * 24.0) as i32 + (y * 14.0) as i32) % 2 == 0 { [255.0; 3] } else { [0.0, 0.0, 30.0] }),
                    _ => None,
                };
                if let Some(c) = autre {
                    let grain = ((n * 7 + n / l * 13) % 16) as f32 / 16.0;
                    (0..3).for_each(|k| p[k] = (c[k] + grain).min(255.0) as u8);
                    continue;
                }
                let y = y + 0.05 * (x * 5.0 + 0.6).sin();
                let mut c = if y < 0.55 { mele(haut, milieu, doux(y / 0.55)) } else { mele(milieu, bas, doux((y - 0.55) / 0.45)) };
                // Deux lueurs, une froide et une chaude.
                let lueur = |cx: f32, cy: f32, t: f32| doux(1.0 - ((x - cx).powi(2) + ((y - cy) * 0.7).powi(2)).sqrt() / t);
                c = mele(c, [188.0, 146.0, 62.0], 0.6 * lueur(0.34, 0.98, 0.26));
                c = mele(c, [104.0, 116.0, 226.0], 0.6 * lueur(0.66, 0.98, 0.26));
                // Un grain léger, contre les marches.
                let grain = ((n * 7 + n / l * 13) % 16) as f32 / 16.0;
                (0..3).for_each(|k| p[k] = (c[k] + grain) as u8);
            }
            verre::papier::Papier { ecran: r, image }
        })
        .collect()
}
static POCHETTE: std::sync::OnceLock<(u32, Arc<Vec<u8>>)> = std::sync::OnceLock::new();
/// Une pochette dessinée ici : un soleil sur l'eau.
fn pochette() -> (u32, Arc<Vec<u8>>) {
    const C: u32 = 192;
    let mut v = Vec::with_capacity((C * C * 4) as usize);
    for y in 0..C {
        for x in 0..C {
            let (a, b) = (x as f32 / C as f32 - 0.5, y as f32 / C as f32);
            let soleil = (a * a + (b - 0.42).powi(2)).sqrt() < 0.2 && (b < 0.44 || (b * 34.0) as i32 % 2 == 0);
            let c = if soleil { [120.0, 205.0, 255.0] } else { let t = if b < 0.62 { b / 0.62 } else { 1.0 - (b - 0.62) * 1.9 }; [150.0 - 30.0 * t, 60.0 + 60.0 * t, 90.0 + 150.0 * t] };
            v.extend(c.map(|c: f32| c as u8));
            v.push(255);
        }
    }
    (C, Arc::new(v))
}
/// Une vraie icône chacun, mais des fenêtres vides.
fn programmes_de_windows() -> Vec<Programme> {
    ["Microsoft.Windows.Explorer", "Microsoft.WindowsStore_8wekyb3d8bbwe!App", "Microsoft.WindowsNotepad_8wekyb3d8bbwe!App", "Microsoft.Paint_8wekyb3d8bbwe!App", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Microsoft.Windows.Photos_8wekyb3d8bbwe!App", "windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"]
        .iter()
        .enumerate()
        .map(|(n, c)| Programme { cle: c.to_string(), chemin: String::new(), fenetres: (0..1 + (n % 3 == 0) as usize).map(|_| fausse_fenetre("", 900, 600, true)).collect() })
        .collect()
}
pub fn exposer(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    // Des mesures à part, que personne ne remplit ; pour la musique, le vrai morceau est écrasé à chaque pas.
    b.musique.pauser(true);
    b.suivi_avis.pauser(true);
    if n == 0 {
        b.suivi = Arc::new(systeme::Suivi::default());
        b.reglages.mettre(Champ::Centre, 1);
        b.reglages.mettre(Champ::Morceau, 2);
        b.relire();
        b.installer()?;
    }
    let en = langue::anglais();
    let suite = |a: f32, b: f32| (0..60).map(|i| a + b * ((i as f32 * 0.31).sin() * 0.6 + (i as f32 * 0.83).sin() * 0.4)).collect::<Vec<f32>>();
    *b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()) = systeme::Mesures { cpu: 0.18, gpu: Some(0.27), ram: 0.41, ram_go: (13.1, 32.0), ecrans: vec![("First screen".into(), 165)], suite_cpu: suite(0.2, 0.1), suite_gpu: suite(0.3, 0.12), suite_ram: suite(0.41, 0.01), chaleur: Some(52.0) };
    let p = Piste { titre: if en { "Slow Tide" } else { "Marée lente" }.into(), artiste: if en { "Pier Number 9" } else { "Quai numéro 9" }.into(), joue: true, pochette: Some(POCHETTE.get_or_init(pochette).clone()) };
    if n % 2 == 1 && n > 1 && b.piste.as_ref() != Some(&p) {
        dire(false, "la vitrine ne montre que la musique inventée", String::new());
        return Ok(());
    }
    *b.musique.piste.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
    b.lire_musique()?;
    b.refaire(true)?;
    match n {
        1 => b.ouvrir(Detail::Ilot(Genre::Musique))?,
        3 => {
            photo(b, if en { "vitrine-en" } else { "vitrine-fr" }, (0.0, 1.0));
            b.ouvrir(Detail::Ilot(Genre::Systeme))?;
        }
        5 => {
            photo(b, if en { "vitrine-pc-en" } else { "vitrine-pc-fr" }, (0.0, 1.0));
            b.ouvrir(Detail::Reglages)?;
        }
        7 => {
            photo(b, if en { "vitrine-reglages-en" } else { "vitrine-reglages-fr" }, (0.0, 1.0));
            unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
        }
        _ => {}
    }
    Ok(())
}

/// Pour ces photos, toujours le même morceau, inventé.
pub fn morceau() -> Option<Piste> {
    (FOND.load(Ordering::Relaxed) > 0).then(|| Piste { titre: "Marée lente".into(), artiste: "Quai numéro 9".into(), joue: true, pochette: Some(POCHETTE.get_or_init(pochette).clone()) })
}
/// Les dispositions prêtes sur un fond coloré puis sur un fond sombre, et l'onglet qui les propose (`--dispositions`).
pub fn dispositions(b: &mut Barre) -> Result<()> {
    use crate::dispositions::{Geste, PRETES};
    let n = PAS.replace(PAS.get() + 1);
    b.musique.pauser(true);
    b.suivi_avis.pauser(true);
    if n == 0 {
        b.suivi = Arc::new(systeme::Suivi::default());
    }
    *b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()) = systeme::Mesures { cpu: 0.18, gpu: Some(0.27), ram: 0.41, ram_go: (13.1, 32.0), ecrans: vec![("Écran".into(), 165)], chaleur: Some(52.0), ..Default::default() };
    b.lire_musique()?;
    b.etats.son = Some((0.45, false));
    b.refaire(true)?;
    const NOMS: [&str; 4] = ["ilots", "windows-11", "a-gauche", "fil"];
    let suite = ["onglet", "les-tiennes", "un-nom", "retirer"];
    if n > 0 {
        let nom = if n <= 8 { format!("{}{}", NOMS[(n - 1) % 4], if n > 4 { "-nuit" } else { "" }) } else { suite[n - 9].into() };
        photo(b, &format!("dispo-{n}-{nom}"), (0.0, 1.0));
    }
    match n {
        0..=7 => {
            if n == 0 {
                let mut p = programmes_de_windows();
                p[2].fenetres = vec![fausse_fenetre("Liste de courses - Bloc-notes", 900, 600, true)];
                b.faux.1 = p[2].fenetres.first().copied();
                b.faux.3 = Some(p);
            }
            if n == 4 {
                b.papier_vieux = true;
                FOND.store(3, Ordering::Relaxed);
            }
            b.reglages.prendre_disposition(PRETES[n % 4].1);
            b.relire();
            b.installer()?;
            b.fenetres()?;
            b.refaire(true)?;
        }
        8 => {
            b.agir(Action::Personnaliser)?;
            b.agir(Action::Onglet(panneau::MODELES))?;
        }
        9 => {
            for nom in ["Bureau", "Soirée jeu"] {
                b.agir(Action::Disposition(Geste::Garder))?;
                nom.chars().try_for_each(|c| b.lettre_panneau(c))?;
                b.touche_panneau(VK_RETURN)?;
                b.agir(Action::Disposition(Geste::Prete(1)))?;
            }
            b.agir(Action::Disposition(Geste::Mienne(0)))?;
        }
        10 => b.agir(Action::Disposition(Geste::Garder))?,
        11 => {
            b.touche_panneau(VK_ESCAPE)?;
            b.agir(Action::Disposition(Geste::Retirer(1)))?;
        }
        _ => unsafe {
            SetTimer(Some(b.s.f), T_FIN, 10, None);
        },
    }
    Ok(())
}
/// Un écran de cette taille, à cette échelle, comme si Windows venait de le tourner.
fn mettre_l_ecran(b: &mut Barre, e: Option<(i32, i32, f32)>) -> Result<()> {
    *ECRAN.lock().unwrap_or_else(|e| e.into_inner()) = e.map(|(l, h, k)| (RECT { left: 0, top: 0, right: l, bottom: h }, k));
    b.verifier_ecran()
}
/// Ce qui ne va pas dans la place des îlots : rien ne se touche, rien ne sort, rien n'est perdu.
fn place_ratee(b: &Barre) -> Option<String> {
    let mut v: Vec<(Rect, Vec<Genre>)> = b.iles.iter().filter(|i| !i.genres.is_empty()).map(|i| (i.place, i.genres.clone())).collect();
    v.sort_by(|a, b| a.0.x.total_cmp(&b.0.x));
    if let Some(p) = v.windows(2).find(|p| p[1].0.x < p[0].0.right() + 1.0) {
        return Some(format!("{:?} touche {:?}", p[0], p[1]));
    }
    if let Some(p) = v.iter().find(|p| p.0.x < 0.0 || p.0.right() > b.dim.0) {
        return Some(format!("{p:?} sort de {}", b.dim.0));
    }
    let perdu = b.reglages.ilots.iter().find(|p| !b.contenu(p.genre, false).is_empty() && !v.iter().any(|i| i.1.contains(&p.genre)) && !b.replie(p.genre));
    if let Some(p) = perdu {
        return Some(format!("{:?} n'est nulle part", p.genre));
    }
    if b.reglages.pose(Genre::Programmes).montre && b.cases.len() + b.en_trop() != b.entrees.len() || b.cases.is_empty() {
        return Some(format!("{} cases, {} en trop pour {} programmes", b.cases.len(), b.en_trop(), b.entrees.len()));
    }
    let deborde = !b.tenue.replies.is_empty() || b.en_trop() > 0;
    (deborde != (b.ilot(Genre::Reste).place.w > 0.0)).then(|| "le bouton du reste ne suit pas".into())
}
/// De combien la recherche est plus à droite qu'à gauche, dans l'écran.
fn ecart_de_la_recherche(b: &Barre) -> f32 {
    let r = b.recherche.p.a_l_ecran();
    let e = barre::en_rect(b.ecran);
    (r.x - e.x) - (e.right() - r.right())
}
/// Un film de la barre, pris depuis un autre fil : ce qu'on voit d'un bout à l'autre, toutes les quelques millisecondes.
/// À chaque image : le temps, la part de la bande qui est couverte, et sa clarté moyenne là où elle l'est.
type Film = Vec<(u128, f32, f32)>;
static FILM: std::sync::Mutex<Option<std::thread::JoinHandle<Film>>> = std::sync::Mutex::new(None);
fn filmer(b: &Barre) {
    let (f, haut) = (b.s.f.0 as isize, b.place_barre());
    let coin = b.coin;
    let depart = Instant::now();
    let fil = std::thread::spawn(move || {
        let mut v = vec![];
        while depart.elapsed() < Duration::from_millis(560) {
            let t = depart.elapsed().as_millis();
            if let Some((r, px)) = portrait(HWND(f as _)) {
                let l = (r.right - r.left) as usize;
                let y = ((haut.y + haut.h * 0.75) as i32 - coin.1).clamp(0, r.bottom - r.top - 1) as usize;
                let ligne = &px[y * l * 4..(y + 1) * l * 4];
                let (a, c) = ligne.chunks_exact(4).fold((0.0f32, 0.0f32), |(a, c), p| (a + p[3] as f32, c + (p[0] as f32 + p[1] as f32 + p[2] as f32) / 3.0));
                v.push((t, a / 255.0 / l as f32, if a > 0.0 { c / a } else { 0.0 }));
            }
            std::thread::sleep(Duration::from_millis(3));
        }
        v
    });
    *FILM.lock().unwrap_or_else(|e| e.into_inner()) = Some(fil);
}
fn developper() -> Film {
    FILM.lock().unwrap_or_else(|e| e.into_inner()).take().and_then(|f| f.join().ok()).unwrap_or_default()
}
fn bobine(f: &Film) -> String {
    f.iter().step_by((f.len() / 24).max(1)).map(|(t, a, c)| format!("{t}ms {:.0}% {c:.2}", a * 100.0)).collect::<Vec<_>>().join(" | ")
}

/// Repliée en un trait, puis rouverte de toutes les façons (`--repli`) : des photos, et ce qui ne va pas dans `scenario.txt`.
pub fn replier(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    b.musique.pauser(true);
    b.suivi_avis.pauser(true);
    let moi = b.s.saisie.0 as isize;
    let e = b.ecran;
    // Attendre qu'elle soit repliée, ou rouverte.
    let attendre = |b: &Barre, repliee: bool| {
        let encore = b.repliee() != repliee && ATTENDU.replace(ATTENDU.get() + 1) < 12;
        if encore { PAS.set(n) } else { ATTENDU.set(0) }
        encore
    };
    // À côté de la barre de Windows, le bord est au-dessus d'elle.
    let au_bord = (e.left as f32 + 90.0, b.coin.1 as f32 + b.dim.1 - 1.0);
    let places = |b: &Barre| b.iles.iter().filter(|i| !i.genres.is_empty()).all(|i| i.verre.target().rect == i.place);
    let photos = |b: &mut Barre, nom: &str| -> Result<()> {
        // Dépliée, à mi-chemin, repliée.
        partir(b)?;
        b.revenir_au_bord(false)?;
        photo(b, &format!("repli-{nom}-1-ouverte"), (0.0, 1.0));
        b.se_retirer()?;
        std::thread::sleep(Duration::from_millis(70));
        photo(b, &format!("repli-{nom}-2-en-chemin"), (0.0, 1.0));
        std::thread::sleep(Duration::from_millis(700));
        b.eclairer()?;
        std::thread::sleep(Duration::from_millis(250));
        photo(b, &format!("repli-{nom}-3-repliee"), (0.0, 1.0));
        Ok(())
    };
    match n {
        0 => {
            b.suivi = Arc::new(systeme::Suivi::default());
            *b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()) = systeme::Mesures { cpu: 0.18, gpu: Some(0.27), ram: 0.41, ram_go: (13.1, 32.0), ecrans: vec![("Écran".into(), 165)], ..Default::default() };
            partir(b)?;
            b.faux.2 = Some(vec![]);
            b.agir(Action::Facon(0))?;
            b.fenetres()?;
        }
        1 => {
            dire(b.facon() == crate::repli::SE_REPLIE && !b.retiree && b.s.visible(), "sur le bureau, elle reste ouverte", String::new());
            photo(b, "repli-bureau", (0.0, 1.0));
            TEINTE.store(247, Ordering::Relaxed);
            b.faux.2 = Some(vec![e]);
            b.fenetres()?;
            dire(!b.retiree, "elle ne se replie pas d'un coup", String::new());
        }
        2 | 5 | 7 | 10 | 12 if attendre(b, true) => {}
        2 => {
            let t = b.le_trait().rect;
            dire(b.repliee() && b.dort() && b.s.visible() && b.c.suivi.rythme() != systeme::Rythme::Normal, "une fenêtre dessous : il ne reste que le trait, plus rien n'est mesuré", format!("{:?} px, {:?}", t, b.c.suivi.rythme()));
            let ile = b.iles.iter().find(|i| i.genres.contains(&Genre::Heure)).map_or(Rect::default(), |i| i.place);
            let la = (b.coin.0 as f32 + ile.cx(), b.coin.1 as f32 + ile.cy());
            dire(sous(la) != moi, "là où étaient les îlots, le clic va à la fenêtre", fenetres::nom_classe(sous(la)));
            let part = t.w * t.h / ((e.right - e.left) as f32 * b.taille.barre * b.k) * 100.0;
            dire(part < 1.5, "le trait ne couvre presque rien", format!("{part:.2} % de la bande"));
            dire(sous(au_bord) == moi, "la bande du bord attend la souris", String::new());
            b.faux.0 = Some(au_bord);
            b.souris(false)?;
            dire(sous(au_bord) != moi && b.repliee(), "la souris arrivée, un clic au bord va à la fenêtre", fenetres::nom_classe(sous(au_bord)));
            b.guetter()?;
            dire(b.repliee(), "passer au bord ne l'ouvre pas", String::new());
            partir(b)?;
            b.guetter()?;
            dire(sous(au_bord) == moi && b.repliee(), "la souris repartie, la bande attend de nouveau", String::new());
            b.faux.0 = Some(au_bord);
            b.souris(false)?;
        }
        3 => {
            dire(!b.retiree && places(b), "la souris reste au bord : elle s'ouvre, chaque îlot à sa place", format!("retirée {}", b.retiree));
            dire(b.iles.iter().filter(|i| !i.genres.is_empty()).all(|i| i.verre.settled(Instant::now())), "en moins d'une seconde", format!("encore {:?}", b.iles.iter().filter(|i| !i.genres.is_empty()).map(|i| i.verre.left(Instant::now())).max()));
        }
        4 => {
            dire(!b.retiree, "tant que la souris est au bord, elle reste", String::new());
            partir(b)?;
        }
        5 => {
            b.basculer_recherche()?;
            dire(!b.retiree && places(b) && b.iles.iter().all(|i| i.verre.settled(Instant::now())), "au clavier, elle est là tout de suite", String::new());
        }
        6 => {
            dire(!b.retiree, "la recherche ouverte la retient", String::new());
            b.fermer_recherche()?;
        }
        7 => {
            let f = b.entrees[1].fenetres[0];
            b.devant = b.entrees[0].fenetres[0];
            b.nouvelle_de_windows(crate::barre::FLASH, f)?;
            dire(!b.retiree && b.alertes.contains(&f), "un programme appelle : elle s'ouvre", String::new());
        }
        8 | 9 => dire(!b.retiree, "et reste un moment", String::new()),
        10 => {
            dire(b.repliee(), "puis se replie toute seule", String::new());
            essayer_la_liste_sans_barre(b)?;
            // Le programme se ferme sans qu'on y soit allé ; un autre appelle depuis un autre écran.
            let base = b.faux.3.clone();
            let neuve = fausse_fenetre("Appel", 700, 500, true);
            let mut p = base.clone().unwrap_or_default();
            p[1].fenetres.push(neuve);
            b.alertes.clear();
            b.faux.3 = Some(p);
            b.fenetres()?;
            b.alertes.insert(neuve);
            let avant = b.appelle();
            unsafe { DestroyWindow(fenetres::h(neuve))? };
            b.faux.3 = base;
            b.fenetres()?;
            dire(avant && b.repliee() && !b.appelle() && b.alertes.is_empty(), "le programme qui appelait est fermé : le trait reprend sa couleur", format!("{avant} {:?}", b.alertes));
            b.alertes.insert(moi);
            dire(!b.appelle(), "une fenêtre d'un autre écran ne le teinte pas", String::new());
            // Une icône lue pendant qu'elle est repliée.
            let (id, cle) = (b.entrees[0].id.clone(), b.entrees[0].cle.clone());
            b.icones_pretes(&[cle])?;
            let attend = !b.vignettes.contains_key(&id);
            b.revenir_au_bord(false)?;
            dire(attend && b.vignettes.contains_key(&id), "une icône arrivée pendant le repli est là à la réouverture", format!("{attend}"));
            // Un programme parti avant que la barre se range : elle se repeint sans lui, sans s'arrêter.
            let (parti, cle) = (b.entrees.pop(), b.entrees[0].cle.clone());
            b.vignettes.clear();
            b.icones_pretes(&[cle])?;
            dire(parti.is_some() && b.vignettes.len() + 1 == b.cases.len(), "un programme fermé juste avant le dessin ne l'arrête pas", format!("{} images, {} cases", b.vignettes.len(), b.cases.len()));
            b.entrees.extend(parti);
            b.refaire(true)?;
            b.se_retirer()?;
            b.alertes.clear();
            b.faux.0 = Some(au_bord);
            b.tiree(Some(POINT { x: au_bord.0 as i32, y: au_bord.1 as i32 }))?;
        }
        11 => {
            dire(!b.retiree, "un fichier tiré vers elle l'ouvre", String::new());
            let c = milieu_ecran(b.place_de(Cible::Programme(2)));
            b.tiree(Some(POINT { x: c.0 as i32, y: c.1 as i32 }))?;
            b.devant_pour_deposer()?;
            dire(b.devant == b.entrees[2].fenetres[0], "au-dessus d'un programme, sa fenêtre vient devant", format!("{:x}", b.devant));
            b.tiree(None)?;
            partir(b)?;
        }
        12 => {
            dire(b.repliee(), "le fichier reparti, elle se replie", String::new());
            if let Some((nombre, ici)) = bureaux() {
                BUREAUX.store(nombre * 10 + (ici + 1) % nombre, Ordering::Relaxed);
                b.fenetres()?;
                dire(b.repliee(), "changer de bureau ne la rouvre pas", String::new());
            }
            // Rouverte au milieu du repli : elle repart de là où elle est.
            b.revenir_au_bord(true)?;
            b.se_retirer()?;
            std::thread::sleep(Duration::from_millis(50));
            b.revenir_au_bord(true)?;
            dire(!b.retiree && places(b), "le repli s'interrompt à tout moment", String::new());
            let mut vus = vec![];
            for c in [2, 1, 0] {
                b.agir(Action::Regler(Champ::Animations, c))?;
                vus.push(b.mouvement.reduced);
            }
            dire(vus == [true, false, !crate::barre::windows_anime()], "animations : jamais, toujours, comme Windows", format!("{vus:?}"));
            mettre_l_ecran(b, Some((1920, 1080, 1.0)))?;
            b.faux.2 = Some(vec![b.ecran]);
            b.fenetres()?;
            b.se_retirer()?;
            mettre_l_ecran(b, Some((1080, 1920, 1.0)))?;
            let t = b.le_trait().rect;
            let i = b.repli.trait_de.map(|t| b.iles[t].verre.target().rect);
            dire(b.repliee() && i == Some(t) && (t.cx() - 540.0).abs() <= 1.0, "l'écran tourne pendant qu'elle est repliée : le trait suit", format!("{i:?}"));
            mettre_l_ecran(b, None)?;
            // Un jeu en plein écran pendant qu'elle est repliée.
            let devant = b.faux.1;
            let f = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("faux jeu"), WS_POPUP | WS_VISIBLE, e.left, e.top, e.right - e.left, e.bottom - e.top, None, None, None, None)? };
            b.faux.1 = Some(f.0 as isize);
            // La souris était au bord : elle allait s'ouvrir, avant même d'avoir vu le jeu.
            b.revenir_au_bord(true)?;
            dire(b.cachee && !b.s.visible(), "appelée au moment où le jeu prend l'écran, elle ne passe pas devant", format!("cachée {} visible {}", b.cachee, b.s.visible()));
            b.fenetres()?;
            dire(b.cachee && !b.s.visible(), "en jeu, même le trait s'en va", format!("visible {}", b.s.visible()));
            b.revenir_au_bord(true)?;
            b.guetter()?;
            dire(b.cachee && !b.s.visible(), "et rien ne le rappelle", String::new());
            unsafe { DestroyWindow(f)? };
            b.faux.1 = devant;
            // La fenêtre d'un autre écran ne la touche pas.
            b.faux.2 = Some(vec![RECT { left: e.right, right: e.right + 1920, ..e }]);
            b.fenetres()?;
            b.se_retirer()?;
            dire(!b.cachee && b.s.visible() && !b.retiree && places(b), "après le jeu, elle est là ; la fenêtre d'un autre écran ne la replie pas", format!("retirée {}", b.retiree));
            b.faux.2 = Some(vec![e]);
            b.fenetres()?;
        }
        13 => photos(b, "fenetre-claire")?,
        14 => {
            TEINTE.store(31, Ordering::Relaxed);
            photos(b, "fenetre-sombre")?;
        }
        15 => {
            b.revenir_au_bord(false)?;
            b.reglages.mettre(Champ::Haut, 1);
            // La suite sur un fond presque noir : l'écriture est pâle, le trait reste clair.
            FOND.store(3, Ordering::Relaxed);
            b.papier_vieux = true;
            b.relire();
            b.installer()?;
            photos(b, "en-haut")?;
        }
        16 => {
            b.revenir_au_bord(false)?;
            b.reglages.mettre(Champ::Haut, 0);
            b.reglages.mettre(Champ::Colle, 1);
            b.installer()?;
            photos(b, "collee")?;
            b.revenir_au_bord(false)?;
        }
        17 => {
            photo(b, "repli-film-1-ouverte", (0.0, 1.0));
            filmer(b);
            b.se_retirer()?;
        }
        18 => {
            let f = developper();
            // D'un bout à l'autre de l'écran, jamais blanche en partant.
            let blanche = f.iter().filter(|x| x.1 > 0.2).map(|x| x.2).fold(0.0, f32::max);
            dire(b.repliee() && blanche < 0.5, "sur un fond sombre, elle se replie sans devenir blanche", format!("clarté la plus haute {blanche:.2} : {}", bobine(&f)));
            photo(b, "repli-film-2-repliee", (0.0, 1.0));
            // Un programme se ferme pendant qu'elle est repliée, puis la souris la rappelle.
            let mut p = b.faux.3.clone().unwrap_or_default();
            p.pop();
            b.faux.3 = Some(p);
            b.faux.0 = Some(au_bord);
            filmer(b);
            b.revenir_au_bord(true)?;
        }
        19 => {
            let f = developper();
            let blanche = f.iter().filter(|x| x.1 > 0.2).map(|x| x.2).fold(0.0, f32::max);
            let la = f.iter().find(|x| x.1 > 0.8).map(|x| x.0);
            dire(!b.retiree && blanche < 0.5, "un programme fermé pendant le repli : elle revient de sa couleur", format!("clarté la plus haute {blanche:.2}, là en {la:?} ms : {}", bobine(&f)));
            photo(b, "repli-film-3-rouverte", (0.0, 1.0));
            b.faux.3 = Some(programmes_de_windows());
            partir(b)?;
        }
        20 => {
            b.faux.2 = Some(vec![]);
            b.fenetres()?;
            dire(!b.retiree, "la fenêtre s'écarte : elle revient", String::new());
            b.reglages.mettre(Champ::Colle, 0);
            b.installer()?;
            b.ouvrir(Detail::Reglages)?;
            b.agir(Action::Onglet(panneau::ECRANS))?;
        }
        21 => {
            photo(b, "repli-reglages", (0.0, 1.0));
            let notes = notes();
            dire(notes.is_empty(), "aucune erreur notée", notes);
            unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
        }
        _ => {}
    }
    Ok(())
}
const SES_ILOTS: &str = "Ilots=-g:Recherche,-+g:Taches,-+g:Bureau,-+g:Mode,g:Musique,-g:Fenetre,m:Demarrer,+m:Programmes,d:Systeme,+d:Batteries,d:Pilule,d:Avis,d:Cles,+d:Micro,+d:Langue,+d:Reseau,+d:Son,d:Heure\n";
/// Des écrans de toutes les largeurs, couchés et debout (`--largeurs`) : des photos, et ce qui ne va pas dans `scenario.txt`.
pub fn largeurs(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    b.musique.pauser(true);
    b.suivi_avis.pauser(true);
    if n == 0 {
        b.suivi = Arc::new(systeme::Suivi::default());
        let images: Vec<Avis> = [[255u8, 255, 255], [90, 200, 60], [225, 225, 225]].iter().enumerate().map(|(n, c)| {
            let px: Vec<u8> = (0..1024).flat_map(|i| { let (x, y) = (i % 32, i / 32); if (6..26).contains(&x) && (6 + n * 3..26 - n * 2).contains(&y) { [c[0], c[1], c[2], 255] } else { [0; 4] } }).collect();
            Avis { id: format!("avis{n}"), image: Some((32, Arc::new(px))), rangee: n == 1, ..Default::default() }
        }).collect();
        b.ranger_avis(&images)?;
    }
    *b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()) = systeme::Mesures { cpu: 0.47, gpu: Some(0.56), ram: 0.51, ram_go: (16.3, 32.0), ecrans: vec![("Écran".into(), 165)], chaleur: Some(46.0), ..Default::default() };
    b.lire_musique()?;
    b.etats.son = Some((1.0, false));
    // Largeur, hauteur, échelle, programmes, ses îlots avec ou sans les boutons de gauche, ce qui s'ouvre.
    const PAS_A_PAS: [(&str, i32, i32, f32, usize, bool, u8); 12] = [
        ("1080-debout", 1080, 1920, 1.0, 9, true, 0),
        ("1080-reste", 1080, 1920, 1.0, 9, true, 1),
        ("1080-recherche", 1080, 1920, 1.0, 9, false, 2),
        ("1080-vingt", 1080, 1920, 1.0, 20, true, 1),
        ("1920-couche", 1920, 1080, 1.0, 9, true, 0),
        ("1920-vingt", 1920, 1080, 1.0, 20, true, 0),
        ("1920-recherche", 1920, 1080, 1.0, 9, false, 2),
        ("2560-vingt", 2560, 1440, 1.0, 20, true, 0),
        ("2560-recherche", 2560, 1440, 1.25, 12, false, 2),
        ("1366-125", 1366, 768, 1.25, 9, true, 0),
        ("1440-debout-150", 1440, 2560, 1.5, 12, true, 1),
        ("1200-debout-200", 1200, 1920, 2.0, 12, true, 1),
    ];
    if n > 0 && n <= PAS_A_PAS.len() {
        let (nom, .., ouvert) = PAS_A_PAS[n - 1];
        photo(b, &format!("largeur-{n:02}-{nom}"), (0.0, 1.0));
        let r = place_ratee(b);
        dire(r.is_none(), "tout tient", format!("{nom} : {r:?}, replié {:?}, réduit {:?}, {} programmes en trop", b.tenue.replies, b.tenue.reduits, b.en_trop()));
        if ouvert == 2 {
            let e = ecart_de_la_recherche(b);
            dire(e.abs() <= 1.0, "la recherche est au milieu de l'écran", format!("{nom} : {e} px d'écart"));
        }
    }
    if n < PAS_A_PAS.len() {
        let (_, l, h, k, combien, boutons, ouvert) = PAS_A_PAS[n];
        b.fermer_recherche()?;
        b.fermer_panneau()?;
        let ilots = if boutons { SES_ILOTS.replace("-g:Recherche,-+g:Taches,-+g:Bureau,-+g:Mode", "g:Recherche,+g:Taches,-+g:Bureau,+g:Mode") } else { SES_ILOTS.into() };
        let r = reglages::Reglages::depuis(&format!("Version=7\nHauteur=40\nCote=20\nSerre=10\n{ilots}"), lieux::reglages());
        b.reglages = r;
        b.reglages.epingles = Some(vec![]);
        b.relire();
        b.faux.3 = Some(foule(combien));
        b.papier_vieux = true;
        mettre_l_ecran(b, Some((l, h, k)))?;
        b.installer()?;
        b.fenetres()?;
        match ouvert {
            1 => b.ouvrir(Detail::Reste)?,
            2 => b.basculer_recherche()?,
            _ => {}
        }
        return Ok(());
    }
    if n > PAS_A_PAS.len() {
        return Ok(());
    }
    // Toutes les tailles d'écran, sans photo. Ni Recherche ni autre bouton à gauche : la recherche part du milieu.
    let texte = format!("Version=7\nHauteur=40\nCote=20\nSerre=10\n{SES_ILOTS}");
    b.reglages = reglages::Reglages::depuis(&texte, lieux::reglages());
    b.reglages.epingles = Some(vec![]);
    b.relire();
    b.installer()?;
    let (mut faits, mut rates) = (0, vec![]);
    for (l, h) in [(1080, 1920), (1200, 1920), (1280, 720), (1366, 768), (1440, 2560), (1920, 1080), (2560, 1440), (3440, 1440)] {
        for k in [1.0, 1.25, 1.5, 2.0] {
            for combien in [5, 12, 20] {
                b.faux.3 = Some(foule(combien));
                // Une fois sur trois, en haut de l'écran.
                b.reglages.mettre(Champ::Haut, (combien == 12) as i32);
                mettre_l_ecran(b, Some((l, h, k)))?;
                b.installer()?;
                b.fenetres()?;
                faits += 1;
                rates.extend(place_ratee(b).map(|r| format!("{l} à {k}, {combien} : {r}")));
                b.basculer_recherche()?;
                let e = ecart_de_la_recherche(b);
                if e.abs() > 1.0 && (l as f32) > 590.0 * k {
                    rates.push(format!("{l} à {k} : recherche décalée de {e}"));
                }
                b.fermer_recherche()?;
            }
        }
    }
    dire(rates.is_empty(), "l'écran change de taille pendant que la barre tourne", format!("{faits} écrans, {rates:?}"));
    unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
    Ok(())
}
/// Dossiers, posé à côté de la barre, se propose sans s'imposer.
fn essayer_dossiers(b: &mut Barre) -> Result<()> {
    let propose = |b: &mut Barre| -> Result<Option<Rect>> {
        b.agir(Action::Personnaliser)?;
        b.agir(Action::Onglet(2))?;
        Ok(zone(b, |a| matches!(a, Action::Dossiers(_))))
    };
    let rien = propose(b)?;
    b.fermer_panneau()?;
    let f = std::env::current_exe().unwrap_or_default().with_file_name("Dossiers.exe");
    let _ = std::fs::write(&f, b"");
    let la = propose(b)?;
    let choisi = |b: &Barre| crate::dossier::choisi(b.reglages.dossiers.as_deref());
    dire(rien.is_none() && la.is_some() && choisi(b).is_none(), "Dossiers se propose quand il est là, sans s'imposer", format!("{rien:?} {la:?}"));
    cliquer_panneau(b, la.unwrap_or_default())?;
    dire(choisi(b) == Some(f.clone()) && garde_texte().contains("Dossiers=Opti Monor\n"), "un clic le choisit", format!("{:?}", b.reglages.dossiers));
    let _ = std::fs::remove_file(&f);
    dire(choisi(b).is_none(), "s'il disparaît, Windows reprend la main", String::new());
    let z = propose(b)?;
    cliquer_panneau(b, z.unwrap_or_default())?;
    dire(b.reglages.dossiers.is_none(), "et un clic l'enlève", String::new());
    b.fermer_panneau()
}
/// Garder, nommer, reprendre, exporter, importer et retirer une disposition.
fn essayer_les_dispositions(b: &mut Barre) -> Result<()> {
    use crate::dispositions::{Geste, ILLISIBLE, PRETES};
    b.agir(Action::Remettre)?;
    b.agir(Action::Personnaliser)?;
    b.agir(Action::Onglet(panneau::MODELES))?;
    let clic = |b: &mut Barre, g: Geste| -> Result<bool> {
        let Some(z) = zone(b, |a| *a == Action::Disposition(g)) else { return Ok(false) };
        cliquer_panneau(b, z)?;
        Ok(true)
    };
    let depart = b.reglages.texte();
    for (n, (nom, t)) in PRETES.iter().enumerate() {
        let fait = clic(b, Geste::Prete(n))?;
        let (x0, x1, k) = (b.ecran.left as f32, b.ecran.right as f32, b.k);
        // Dans un même îlot, deux voisins partagent leur marge.
        let i: Vec<Rect> = b.ilots.iter().map(|i| i.place).filter(|p| p.w > 0.0).collect();
        let croise = i.iter().enumerate().any(|(n, a)| i[n + 1..].iter().any(|b| a.x + 10.0 * k < b.right() && b.x + 10.0 * k < a.right()));
        let tient = i.iter().all(|p| p.x >= 0.0 && p.right() <= x1 - x0);
        dire(fait && b.reglages.a_la_disposition(t) && garde_texte() == b.reglages.texte() && !croise && tient, "une disposition prête se met en un clic et tient sur l'écran", format!("{nom} : {fait} {} {} {croise} {tient} {:?}", b.reglages.a_la_disposition(t), garde_texte() == b.reglages.texte(), b.ilots.iter().filter(|i| i.place.w > 0.0).map(|i| (i.genre, i.place.x as i32, i.place.right() as i32)).collect::<Vec<_>>()));
    }
    // Le nom de la fenêtre de devant, dans « Fil ».
    clic(b, Geste::Prete(PRETES.iter().position(|p| p.0 == "Fil").unwrap_or(0)))?;
    let f = Genre::Fenetre as usize;
    dire(b.ilots[f].place.w > 0.0 && b.titre_de_devant().is_some(), "« Fil » montre la fenêtre de devant", format!("{:?}", b.titre_de_devant()));
    let (avant, devant) = (b.ilots[f].morceaux.clone(), b.faux.1);
    b.faux.1 = b.faux.3.as_ref().and_then(|p| p[1].fenetres.first().copied());
    b.fenetres()?;
    dire(b.ilots[f].morceaux != avant, "et suit quand une autre passe devant", format!("{:?}", b.titre_de_devant()));
    b.faux.1 = devant;
    b.fenetres()?;
    for _ in 0..PRETES.len() {
        b.annuler()?;
    }
    dire(b.reglages.texte() == depart, "« Annuler » les défait une à une", String::new());
    // La sienne.
    b.agir(Action::Disposition(Geste::Prete(2)))?;
    b.agir(Action::Regler(Champ::Verre, 61))?;
    let mienne = b.reglages.disposition_ecrite();
    clic(b, Geste::Garder)?;
    dire(b.panneau.modeles.nom.as_ref().is_some_and(|n| n.2) && unsafe { GetFocus() } == b.panneau.p.s.saisie, "garder propose tout de suite d'écrire le nom", format!("{:?}", b.panneau.modeles.nom));
    "Essai / un".chars().try_for_each(|c| b.lettre_panneau(c))?;
    b.touche_panneau(VK_BACK)?;
    b.touche_panneau(VK_RETURN)?;
    let noms = |b: &Barre| b.panneau.modeles.miennes.liste.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
    dire(noms(b) == ["Essai u"], "le nom écrit est gardé, sans ce qu'un fichier refuse", format!("{:?}", noms(b)));
    clic(b, Geste::Prete(0))?;
    dire(!b.reglages.a_la_disposition(&mienne), "une autre prend sa place", String::new());
    let fait = clic(b, Geste::Mienne(0))?;
    dire(fait && b.reglages.a_la_disposition(&mienne) && b.reglages.de(Champ::Verre) == 61, "la sienne revient en un clic", String::new());
    faits();
    clic(b, Geste::Exporter(0))?;
    clic(b, Geste::Importer)?;
    dire(faits() == ["choisir true Essai u", "choisir false "], "exporter et importer demandent où", String::new());
    let d = lieux::donnees().join("copie.disposition");
    b.fichier_choisi(true, "Essai u", &d)?;
    dire(std::fs::read_to_string(&d).is_ok_and(|t| t == mienne), "exportée, elle est écrite là où on l'a dit", String::new());
    b.fermer_panneau()?;
    b.fichier_choisi(false, "", &d)?;
    dire(noms(b) == ["copie", "Essai u"] && b.panneau.ouvert == Some(Detail::Reglages) && b.panneau.onglet == panneau::MODELES, "importée, elle rejoint les autres et le panneau la montre", format!("{:?}", noms(b)));
    let avant = b.reglages.texte();
    let _ = std::fs::write(&d, b"PNG\0\xff\xfe pas une disposition\n");
    b.fichier_choisi(false, "", &d)?;
    dire(noms(b).len() == 2 && b.reglages.texte() == avant && b.panneau.modeles.ennui == Some(ILLISIBLE), "un autre fichier est refusé, et le panneau le dit", format!("{:?}", b.panneau.modeles.ennui));
    clic(b, Geste::Retirer(0))?;
    let encore = noms(b).len();
    clic(b, Geste::Retirer(0))?;
    dire(encore == 2 && noms(b) == ["Essai u"], "retirer demande un second clic", format!("{:?}", noms(b)));
    clic(b, Geste::Retirer(0))?;
    clic(b, Geste::Retirer(0))?;
    let _ = std::fs::remove_file(&d);
    b.agir(Action::Remettre)?;
    b.fermer_panneau()
}
/// Les îlots sur des fonds très différents (`--allures`).
/// Chaque ambiance, le verre uni, puis les dispositions (`--allures` avec `COLORIS`).
fn coloris(b: &mut Barre, n: usize) -> Result<()> {
    use crate::dispositions::{Geste, AMBIANCES};
    let fin = AMBIANCES.len();
    if n > 0 {
        photo(b, &format!("coloris-{n}"), (0.0, 1.0));
    }
    if n == 0 {
        b.agir(Action::Personnaliser)?;
        b.agir(Action::Onglet(panneau::COLORIS))?;
    }
    match n {
        n if n < fin => b.agir(Action::Disposition(Geste::Ambiance(n))),
        n if n == fin => b.agir(Action::Regler(Champ::Transparence, 0)),
        n if n == fin + 1 => {
            b.agir(Action::Regler(Champ::Transparence, 1))?;
            b.agir(Action::Regler(Champ::Verre, 100))
        }
        n if n == fin + 2 || n == fin + 3 => {
            b.agir(Action::Disposition(Geste::Ambiance(0)))?;
            b.agir(Action::Regler(Champ::Verre, 20))?;
            b.agir(Action::Onglet(panneau::MODELES))?;
            b.agir(Action::Disposition(Geste::Prete(n - fin + 2)))
        }
        _ => {
            unsafe { PostQuitMessage(0) };
            Ok(())
        }
    }
}
pub fn allures(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    if let Ok(fond) = std::env::var("COLORIS") {
        if n == 0 {
            FOND.store(fond.parse().unwrap_or(1), Ordering::Relaxed);
            b.papier_vieux = true;
            b.installer()?;
        }
        return coloris(b, n as usize);
    }
    b.musique.pauser(true);
    b.suivi_avis.pauser(true);
    if n == 0 {
        b.suivi = Arc::new(systeme::Suivi::default());
    }
    *b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()) = systeme::Mesures { cpu: 0.18, gpu: Some(0.27), ram: 0.41, ram_go: (13.1, 32.0), ecrans: vec![("Écran".into(), 165)], chaleur: Some(52.0), ..Default::default() };
    b.lire_musique()?;
    b.etats.son = Some((0.45, false));
    b.refaire(true)?;
    let noms = ["bas", "haut", "clair", "nuit", "damier", "fenetre", "reunis", "collee", "panneau", "apercu-1", "apercu-2", "apercu-9", "pilule", "pilule-haut", "pilule-nuit", "rien", "petite", "normale", "grande", "modifier", "modifier-nuit", "ecrans", "contenu", "anneau-petite", "anneau-normale", "anneau-grande", "icone-petite", "icone-normale", "icone-grande", "sur-claire", "sur-sombre", "editeur-pilule", "pilule-0.5.1", "pilule-mesures", "heure", "alt-tab", "alt-tab-beaucoup"];
    // Tout au plus haut : 100 %, 100°.
    if (23..=28).contains(&n) {
        b.etats.son = Some((1.0, false));
        b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()).chaleur = Some(100.0);
        b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()).ram = 1.0;
        b.refaire(true)?;
    }
    if n > 0 {
        photo(b, &format!("ilots-{n}-{}", noms[n - 1]), (0.0, 1.0));
    }
    let regle = |b: &mut Barre, c: Champ, v: i32| b.reglages.mettre(c, v);
    let mut fond = 1;
    match n {
        1 => regle(b, Champ::Haut, 1),
        2 => {
            regle(b, Champ::Haut, 0);
            fond = 2;
        }
        3 => fond = 3,
        4 => fond = 4,
        5 => {
            let e = b.ecran;
            b.faux.2 = Some(vec![RECT { left: e.left + 100, right: e.left + (e.right - e.left) * 6 / 10, top: e.top + 100, bottom: e.bottom }]);
        }
        6 => {
            b.faux.2 = Some(vec![]);
            regle(b, Champ::Reunis, 1);
        }
        7 => {
            regle(b, Champ::Reunis, 0);
            regle(b, Champ::Colle, 1);
        }
        8 => {
            regle(b, Champ::Colle, 0);
            b.installer()?;
            b.ouvrir(Detail::Ilot(Genre::Systeme))?;
        }
        9 | 10 | 11 => {
            b.panneau.ouvert = None;
            b.panneau.p.disparaitre()?;
            b.fermer_apercu()?;
            let e = b.ecran;
            b.faux.2 = Some(vec![RECT { left: e.left + 100, right: e.left + (e.right - e.left) * 6 / 10, top: e.top + 100, bottom: e.bottom }]);
            b.fenetres()?;
            let mut p = programmes_de_windows();
            p[1].fenetres = (0..[1, 2, 9][n - 9]).map(|i| fausse_fenetre(["Boutique", "Un titre de fenêtre bien trop long pour tenir sur une seule ligne de l'aperçu"][i % 2], 1600, 900, true)).collect();
            b.faux.3 = Some(p);
            b.fenetres()?;
            viser_cible(b, Cible::Programme(1))?;
            b.apercevoir()?;
        }
        12 => {
            b.faux.2 = Some(vec![]);
            b.fermer_apercu()?;
            partir(b)?;
            b.panneau.ouvert = None;
            b.survoler(Genre::Pilule)?;
        }
        13 => {
            b.panneau.ouvert = None;
            b.panneau.p.disparaitre()?;
            regle(b, Champ::Haut, 1);
            b.reglages.pilule.fermee = vec![Widget::Musique, Widget::Heure, Widget::Chaleur, Widget::Memoire, Widget::Batteries, Widget::Volume, Widget::Micro, Widget::Eveil];
            b.relire();
            b.installer()?;
            b.survoler(Genre::Pilule)?;
        }
        14 => {
            b.panneau.ouvert = None;
            b.panneau.p.disparaitre()?;
            regle(b, Champ::Haut, 0);
            fond = 3;
            FOND.store(3, Ordering::Relaxed);
            b.papier_vieux = true;
            b.relire();
            b.installer()?;
            b.basculer_eveil()?;
            b.survoler(Genre::Pilule)?;
        }
        15..=18 => {
            if n == 15 {
                b.basculer_eveil()?;
                b.panneau.ouvert = None;
                b.panneau.p.disparaitre()?;
                b.reglages.pilule = Default::default();
                FOND.store(1, Ordering::Relaxed);
                b.papier_vieux = true;
            }
            b.reglages.mettre_taille((n as usize).saturating_sub(16));
            b.relire();
            b.installer()?;
        }
        19 | 20 => {
            if n == 20 {
                b.fermer_panneau()?;
                fond = 3;
                FOND.store(3, Ordering::Relaxed);
                b.papier_vieux = true;
                b.relire();
                b.installer()?;
            } else {
                b.reglages.mettre_taille(1);
                b.relire();
                b.installer()?;
            }
            b.agir(Action::Personnaliser)?;
        }
        21 => b.agir(Action::Onglet(crate::panneau::ECRANS))?,
        22 => b.agir(Action::Onglet(3))?,
        23..=28 => {
            if n == 23 {
                b.fermer_panneau()?;
                b.reglages.pilule.fermee.insert(1, Widget::Memoire);
                regle(b, Champ::Jourdate, 2);
                let mut v = b.batteries.clone();
                v.push(crate::donnees::Batterie { nom: "Clavier".into(), genre: "clavier".into(), ..v[0].clone() });
                v.iter_mut().zip([(100, false), (100, true), (8, false), (46, false)]).for_each(|(b, x)| (b.pourcent, b.charge) = x);
                b.batteries = v;
            }
            regle(b, Champ::Piles, (n as i32 - 23) / 3);
            b.reglages.mettre_taille((n as usize - 23) % 3);
        }
        29 | 30 => {
            if n == 29 {
                b.reglages.mettre_taille(0);
                regle(b, Champ::Piles, 0);
            }
            TEINTE.store(if n == 29 { 0u8 } else { 30 }, Ordering::Relaxed);
            VITRINE.store(true, Ordering::Relaxed);
            b.faux.2 = Some(vec![b.ecran]);
        }
        31 => {
            VITRINE.store(false, Ordering::Relaxed);
            b.faux.2 = Some(vec![]);
            b.reglages.mettre_taille(1);
            b.agir(Action::ModifierPilule)?;
        }
        32 | 33 => {
            b.fermer_panneau()?;
            b.panneau.p.disparaitre()?;
            if n == 33 {
                b.reglages.pilule.ouverte = [Widget::Batteries, Widget::Processeur, Widget::Graphique, Widget::Memoire, Widget::Chaleur, Widget::Heure, Widget::Nuit, Widget::Reseau, Widget::Capture].map(|w| (w, w == Widget::Batteries)).to_vec();
            }
            b.survoler(Genre::Pilule)?;
        }
        34 => {
            b.fermer_panneau()?;
            b.panneau.p.disparaitre()?;
            b.reglages.pilule = Default::default();
            regle(b, Champ::PSeul, 0);
            b.etats.cles = vec![('E', "Photos".into())];
            b.etats.micro = vec!["Discord".into()];
            b.refaire(true)?;
            b.survoler(Genre::Heure)?;
        }
        35 | 36 => {
            b.fermer_panneau()?;
            b.panneau.p.disparaitre()?;
            b.fermer_bascule()?;
            let mut p = programmes_de_windows();
            let combien = if n == 35 { 1 } else { 5 };
            for (i, p) in p.iter_mut().enumerate() {
                p.fenetres = (0..combien).map(|j| fausse_fenetre(["Boutique", "Un titre de fenêtre bien trop long pour tenir sur une seule ligne"][(i + j) % 2], [1600, 700][(i + j) % 5 / 4], 900, true)).collect();
            }
            b.faux.3 = Some(p);
            b.fenetres()?;
            ALT.store(true, Ordering::Relaxed);
            b.basculer(false)?;
            return Ok(());
        }
        37 => {
            unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
            return Ok(());
        }
        _ => {}
    }
    b.papier_vieux |= FOND.swap(fond, Ordering::Relaxed) != fond;
    b.relire();
    b.installer()?;
    b.fenetres()
}

/// Ouvre et ferme chaque chose quatre fois, puis note la mémoire gardée (`--memoire`).
pub fn memoire(b: &mut Barre) -> Result<()> {
    #[repr(C)]
    #[derive(Default)]
    struct Compteurs { cb: u32, fautes: u32, v: [usize; 9] }
    #[link(name = "kernel32")]
    extern "system" {
        fn K32GetProcessMemoryInfo(p: HANDLE, c: *mut Compteurs, l: u32) -> i32;
    }
    const QUOI: [&str; 9] = ["rien", "un aperçu", "neuf aperçus", "la pilule", "les réglages", "l'heure", "le son", "la recherche", "rien"];
    const TOURS: usize = 14;
    let n = PAS.replace(PAS.get() + 1);
    let (q, t) = (n / TOURS, n % TOURS);
    if q >= QUOI.len() {
        unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
        return Ok(());
    }
    if n == 0 {
        let mut p = programmes_de_windows();
        p[1].fenetres = vec![fausse_fenetre("Seule", 1600, 900, true)];
        p[2].fenetres = (0..9).map(|_| fausse_fenetre("Une parmi neuf", 1600, 900, true)).collect();
        b.faux.3 = Some(p);
        b.fenetres()?;
    }
    match t {
        0 | 2 | 4 | 6 => match q {
            1 | 2 => {
                viser_cible(b, Cible::Programme(q))?;
                b.apercevoir()
            }
            3 => b.ouvrir(Detail::Ilot(Genre::Pilule)),
            4 => b.ouvrir(Detail::Reglages),
            5 => b.ouvrir(Detail::Ilot(Genre::Heure)),
            6 => b.ouvrir(Detail::Son),
            7 => b.basculer_recherche(),
            // Comme si la recherche était fermée depuis plus d'une minute et demie.
            8 if t == 0 => {
                b.recherche.fermee = std::time::Instant::now().checked_sub(Duration::from_secs(95));
                crate::OREILLES.with(|o| o.borrow_mut().battue = None);
                unsafe { SetTimer(Some(b.c.chef), crate::T_HEURE, 10, None) };
                Ok(())
            }
            _ => Ok(()),
        },
        1 | 3 | 5 | 7 => {
            partir(b)?;
            b.fermer_apercu()?;
            b.fermer_panneau()?;
            b.fermer_recherche()
        }
        // Le ménage passe cinq secondes après.
        13 => {
            let mut c = Compteurs { cb: size_of::<Compteurs>() as u32, ..Default::default() };
            unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
            dire(true, &format!("après {}", QUOI[q]), format!("{:.2} Mo privés, {:.1} présents, {} fichiers et {} icônes en liste", c.v[8] as f64 / 1048576.0, c.v[1] as f64 / 1048576.0, b.c.index.borrow().fichiers().len(), b.c.icones.borrow().len()));
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Une longue journée en accéléré, sur toutes les barres : chaque chose est refaite des centaines de fois, puis le tout une seconde fois.
/// Ce qui monte encore au second passage monterait sans fin (`--duree`).
pub fn duree(v: &mut [Barre]) -> Result<()> {
    const QUOI: [(&str, usize); 11] = [("rien", 1), ("titres et fenêtres", 400), ("programmes neufs", 200), ("icônes qui changent", 400), ("musique et pochettes", 300), ("aperçus", 160), ("plein écran", 60), ("mesures, son et heure", 500), ("panneaux", 60), ("fond d'écran", 12), ("recherche", 16)];
    // Le ménage passe cinq secondes après.
    const REPOS: usize = 270;
    let n = PAS.replace(PAS.get() + 1);
    let (mut q, mut t, mut passage) = (0, n, 0);
    while t >= QUOI[q].1 + REPOS {
        t -= QUOI[q].1 + REPOS;
        q += 1;
        if q == QUOI.len() {
            (q, passage) = (1, passage + 1);
        }
    }
    let (chef, combien) = (v[0].s.f, v.len());
    if passage == 2 {
        if q == 1 && t == 0 {
            unsafe { SetTimer(Some(chef), T_FIN, 10, None) };
        }
        return Ok(());
    }
    let (quoi, tours) = QUOI[q];
    if t >= tours {
        if t == tours {
            for b in v.iter_mut() {
                partir(b)?;
                b.fermer_apercu()?;
                b.fermer_panneau()?;
                b.fermer_recherche()?;
            }
        }
        // Une première mesure telle quelle, une autre après un ménage demandé exprès : l'écart est ce que le programme gardait pour rien.
        let fin = t == tours + REPOS - 1;
        if fin || t == tours + REPOS - 50 {
            let m = crate::memoire::mesurer();
            dire(true, &format!("passage {} : {quoi}{}", passage + 1, if fin { ", rangé" } else { "" }), {
                format!("{:.2} Mo privés, tas {:.1} sur {:.1}, {} GDI, {} USER, {} poignées, {combien} barres", m.prives as f64 / 1048576.0, m.tas.0 as f64 / 1048576.0, m.tas.1 as f64 / 1048576.0, m.gdi, m.user, m.poignees)
            });
            if !fin {
                unsafe { SetTimer(Some(v[0].c.chef), crate::T_MENAGE, 10, None) };
            }
        }
        return Ok(());
    }
    let couleur = |g: usize| ((g * 37) as u8, (g * 91) as u8, (g * 13) as u8);
    let carre = |c: usize, g: usize| {
        let (r, v, b) = couleur(g);
        (c as u32, Arc::new([b, v, r, 255].repeat(c * c)))
    };
    let tour = |b: &mut Barre| -> Result<()> {
        match quoi {
            "titres et fenêtres" => {
                let mut p = b.faux.3.take().unwrap_or_default();
                if b.numero == 0 {
                    // Une fenêtre s'en va, une autre arrive, un titre change.
                    if t % 4 == 0 {
                        let l = &mut p[2].fenetres;
                        if l.len() > 1 {
                            let _ = unsafe { DestroyWindow(fenetres::h(l.remove(0))) };
                        }
                        l.push(fausse_fenetre(&format!("Fenêtre {n}"), 1000, 600, true));
                    }
                    let _ = unsafe { SetWindowTextW(fenetres::h(p[1].fenetres[0]), &HSTRING::from(format!("Titre {n}"))) };
                    FAUX.with(|f| *f.borrow_mut() = p);
                }
                b.faux.3 = Some(FAUX.with(|f| f.borrow().clone()));
                let l = b.faux.3.as_ref().unwrap();
                b.faux.1 = l[t % l.len()].fenetres.last().copied();
                b.fenetres()
            }
            // Un programme jamais vu, avec son icône et son nom.
            "programmes neufs" => {
                let mut p = FAUX.with(|f| f.borrow().clone());
                let f = p[0].fenetres[0];
                p.push(Programme { cle: format!("neuf{n}"), chemin: systeme32("System32\\mspaint.exe"), fenetres: vec![f] });
                b.faux.3 = Some(if t + 1 == tours { FAUX.with(|f| f.borrow().clone()) } else { p });
                b.fenetres()
            }
            "icônes qui changent" => {
                let l: Vec<Avis> = (0..8).map(|i| Avis { id: format!("a{i}"), chemin: systeme32("explorer.exe"), texte: format!("{n}"), image: Some(carre(32, if i < 3 { n + i } else { i })), rangee: i > 5, ..Default::default() }).collect();
                b.ranger_avis(&l)
            }
            "musique et pochettes" => {
                if b.numero == 0 {
                    *b.musique.piste.lock().unwrap_or_else(|e| e.into_inner()) = Some(Piste { titre: format!("Morceau {n}"), artiste: "Quelqu'un".into(), joue: n % 3 > 0, pochette: Some(carre(144, n)) });
                }
                b.lire_musique()
            }
            "aperçus" if t % 8 == 0 => {
                viser_cible(b, Cible::Programme(t / 8 % 3))?;
                b.apercevoir()
            }
            "aperçus" if t % 8 == 5 => {
                partir(b)?;
                b.fermer_apercu()
            }
            "plein écran" => {
                if t % 6 == 0 {
                    b.faux.1 = Some(plein_ecran(b.ecran));
                    JEU.set(b.faux.1.unwrap_or(0));
                    b.ceder()
                } else if t % 6 == 3 {
                    let _ = unsafe { DestroyWindow(fenetres::h(b.faux.1.unwrap_or(0))) };
                    b.faux.1 = FAUX.with(|f| f.borrow()[0].fenetres.last().copied());
                    b.ceder()
                } else {
                    Ok(())
                }
            }
            "mesures, son et heure" => {
                b.etats.son = Some(((n % 100) as f32 / 100.0, n % 7 == 0));
                b.etats.micro = if n % 5 == 0 { vec!["Un programme".into()] } else { vec![] };
                {
                    let mut m = b.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner());
                    (m.cpu, m.ram, m.chaleur) = ((n % 90) as f32 / 100.0, (n % 80) as f32 / 100.0, Some((40 + n % 50) as f32));
                }
                b.refaire(true)
            }
            "panneaux" if t % 6 == 0 => b.ouvrir([Detail::Reglages, Detail::Ilot(Genre::Pilule), Detail::Ilot(Genre::Heure), Detail::Son, Detail::Ilot(Genre::Musique)][t / 6 % 5]),
            "panneaux" if t % 6 == 4 => b.fermer_panneau(),
            "fond d'écran" => {
                b.papier_vieux = true;
                b.installer()
            }
            "recherche" if b.numero == 0 && t % 8 == 0 => b.basculer_recherche(),
            "recherche" if b.numero == 0 && t % 8 == 6 => b.fermer_recherche(),
            _ => Ok(()),
        }
    };
    v.iter_mut().try_for_each(tour)
}
/// Une matinée ordinaire, à son vrai rythme : une fenêtre passe devant, une icône change, un morceau commence, un aperçu s'ouvre,
/// un jeu passe de temps en temps en plein écran. Les vraies lectures (son, réseau, musique, icônes) tournent aussi (`--duree-lente`).
pub fn duree_lente(v: &mut [Barre]) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    let combien = v.len();
    if n % 60 == 59 {
        let m = crate::memoire::mesurer();
        dire(true, &format!("minute {}", n / 60 + 1), format!("{:.2} Mo privés, tas {:.1}, {} GDI, {} USER, {} poignées, {combien} barres", m.prives as f64 / 1048576.0, m.tas.0 as f64 / 1048576.0, m.gdi, m.user, m.poignees));
    }
    let carre = |c: usize| (c as u32, Arc::new([(n * 37) as u8, (n * 91) as u8, (n * 13) as u8, 255].repeat(c * c)));
    v.iter_mut().try_for_each(|b| {
        let l = FAUX.with(|f| f.borrow().clone());
        if n % 3 == 0 && !b.cachee {
            if b.numero == 0 {
                let _ = unsafe { SetWindowTextW(fenetres::h(l[1].fenetres[0]), &HSTRING::from(format!("Titre {n}"))) };
            }
            b.faux.1 = l[n / 3 % l.len()].fenetres.last().copied();
            b.fenetres()?;
        }
        if n % 5 == 1 {
            let a: Vec<Avis> = (0..8).map(|i| Avis { id: format!("a{i}"), chemin: systeme32("explorer.exe"), image: Some(carre(32)), rangee: i > 5, ..Default::default() }).collect();
            b.ranger_avis(&a)?;
        }
        if n % 90 == 2 {
            if b.numero == 0 {
                *b.musique.piste.lock().unwrap_or_else(|e| e.into_inner()) = Some(Piste { titre: format!("Morceau {n}"), artiste: "Quelqu'un".into(), joue: true, pochette: Some(carre(144)) });
            }
            b.lire_musique()?;
        }
        match n % 300 {
            t @ (20 | 65 | 110) => {
                viser_cible(b, Cible::Programme(t % 3))?;
                b.apercevoir()
            }
            24 | 69 | 114 => {
                partir(b)?;
                b.fermer_apercu()
            }
            150 => b.ouvrir([Detail::Reglages, Detail::Ilot(Genre::Pilule), Detail::Ilot(Genre::Heure), Detail::Son][n / 300 % 4]),
            158 => b.fermer_panneau(),
            200 if n % 900 > 600 => {
                b.faux.1 = Some(plein_ecran(b.ecran));
                b.ceder()
            }
            240 if b.cachee => {
                let _ = unsafe { DestroyWindow(fenetres::h(b.faux.1.unwrap_or(0))) };
                b.faux.1 = l[0].fenetres.last().copied();
                b.ceder()
            }
            _ => Ok(()),
        }
    })
}
fn plein_ecran(e: RECT) -> isize {
    unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("faux jeu"), WS_POPUP | WS_VISIBLE, e.left, e.top, e.right - e.left, e.bottom - e.top, None, None, None, None) }.map_or(0, |f| f.0 as isize)
}
/// Chaque allure, la barre restant sous toutes les fenêtres (`--photos`).
pub fn poser(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    let r = |b: &mut Barre, l: &[(Champ, i32)]| {
        l.iter().for_each(|(c, v)| b.reglages.mettre(*c, *v));
        b.relire();
        b.installer()
    };
    match n {
        0 => {
            if b.piste.is_none() {
                b.piste = Some(Piste { titre: "Un titre de chanson".into(), artiste: "Quelqu'un".into(), joue: true, pochette: None });
            }
        }
        1 => {
            photo(b, "a-barre", (0.0, 1.0));
            viser_cible(b, Cible::Programme(0))?;
            b.apercevoir()?;
        }
        2 => {
            photo(b, "b-apercu", (0.0, 0.5));
            viser_cible(b, Cible::Ilot(Genre::Batteries))?;
            b.apercevoir()?;
        }
        3 => {
            photo(b, "c-mots", (0.5, 1.0));
            partir(b)?;
            b.fermer_apercu()?;
            r(b, &[(Champ::Noms, 2)])?;
        }
        4 => {
            photo(b, "d-titres", (0.0, 1.0));
            b.faux.3 = Some(foule(34));
            r(b, &[(Champ::Noms, 0)])?;
        }
        5 => {
            photo(b, "e-foule", (0.0, 1.0));
            b.faux.3 = Some(FAUX.with(|f| f.borrow().clone()));
            b.fenetres()?;
            b.basculer_recherche()?;
        }
        6 => {}
        7 => {
            photo(b, "f-recherche", (0.0, 0.5));
            b.inserer("par")?;
        }
        8 => {
            photo(b, "g-trouve", (0.0, 0.5));
            b.touche_avec(VK_ESCAPE, false)?;
            b.inserer("12*7,5")?;
        }
        9 => {
            photo(b, "h-calcul", (0.0, 0.5));
            b.fermer_recherche()?;
            b.ouvrir(Detail::Reglages)?;
        }
        10..=13 => {
            photo(b, ["i-ilots", "j-programmes", "k-contenu", "l-allure"][n - 10], (0.5, 1.0));
            if n < 13 {
                b.agir(Action::Onglet(n - 9))?;
            } else {
                b.fermer_panneau()?;
                r(b, &[(Champ::Mesures, 1), (Champ::Piles, 1), (Champ::Morceau, 2), (Champ::Etat, 1), (Champ::Rond, 45), (Champ::Couleur, 2)])?;
            }
        }
        14 => {
            photo(b, "m-anneaux", (0.0, 1.0));
            r(b, &[(Champ::Mesures, 2), (Champ::Piles, 2), (Champ::Centre, 1), (Champ::Rond, 100), (Champ::Couleur, 0), (Champ::Hauteur, 60), (Champ::Cote, 40)])?;
        }
        15 => {
            photo(b, "n-grande", (0.0, 1.0));
            r(b, &[(Champ::Mesures, 0), (Champ::Piles, 0), (Champ::Centre, 0), (Champ::Hauteur, 0), (Champ::Cote, 0), (Champ::Haut, 1), (Champ::Verre, 80)])?;
            b.ouvrir(Detail::Ilot(Genre::Systeme))?;
        }
        16 => {
            photo(b, "o-haut", (0.5, 1.0));
            b.fermer_panneau()?;
            r(b, &[(Champ::Haut, 0), (Champ::Verre, 0)])?;
            // Une fenêtre sous la barre : le verre s'épaissit.
            b.faux.2 = Some(vec![RECT { top: b.ecran.bottom - 700, ..b.ecran }]);
            b.fenetres()?;
            b.ouvrir(Detail::Ilot(Genre::Mode))?;
        }
        17 => {
            photo(b, "p-fenetre", (0.0, 0.5));
            b.fermer_panneau()?;
            viser_cible(b, Cible::Programme(1))?;
            b.faux.3 = Some(vec![Programme { fenetres: FAUX.with(|f| f.borrow().iter().flat_map(|p| p.fenetres.clone()).cycle().take(14).collect()), ..FAUX.with(|f| f.borrow()[1].clone()) }]);
            b.fenetres()?;
            viser_cible(b, Cible::Programme(0))?;
            b.apercevoir()?;
        }
        18 => {
            photo(b, "q-quatorze", (0.0, 0.7));
            unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
        }
        _ => {}
    }
    b.fenetres()
}

// ------------------------------------------------------------- Situations ------

fn sous(p: (f32, f32)) -> isize {
    unsafe { WindowFromPoint(POINT { x: p.0 as i32, y: p.1 as i32 }).0 as isize }
}
fn cliquer(b: &mut Barre, c: Cible) -> Result<()> {
    viser_cible(b, c)?;
    b.appuyer()?;
    b.relacher()
}
/// Un clic dans le panneau, au milieu de cette zone.
fn cliquer_panneau(b: &mut Barre, z: Rect) -> Result<()> {
    let p = b.panneau.p.a_l_ecran();
    b.faux.0 = Some((p.x + z.cx() * b.k, p.y + z.cy() * b.k));
    b.appuyer_panneau()?;
    b.relacher_panneau()
}
fn zone(b: &Barre, f: impl Fn(&Action) -> bool) -> Option<Rect> {
    b.panneau.zones.iter().find(|z| f(&z.1)).map(|z| z.0)
}
fn garde(b: &Barre, c: Champ) -> i32 {
    let _ = b;
    reglages::Reglages::lire(lieux::reglages()).de(c)
}

/// Pendant un essai en anglais, tout ce qui a été montré a sa traduction.
fn sans_traduction() {
    if langue::anglais() {
        let m = langue::MANQUES.lock().unwrap_or_else(|e| e.into_inner());
        dire(m.is_empty(), "tout ce qui a été montré est en anglais", format!("{m:?}"));
    }
}
pub fn etape(b: &mut Barre) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    let moi = b.s.saisie.0 as isize;
    let base = FAUX.with(|f| f.borrow().clone());
    match n {
        0 => {
            let p = b.ilot(Genre::Programmes).place;
            let vide = (b.coin.0 as f32 + p.right() + 60.0 * b.k, b.coin.1 as f32 + p.cy());
            let nous = [b.s.f.0 as isize, moi];
            dire(!nous.contains(&sous(vide)), "entre deux îlots, le clic va à la fenêtre de derrière", format!("{:x}", sous(vide)));
            let m = milieu_ecran(b.place_de(Cible::Ilot(Genre::Mode)));
            dire(sous(m) == moi, "sur un îlot, le clic va à la barre", fenetres::nom_classe(sous(m)));
            viser_cible(b, Cible::Programme(1))?;
            dire(b.vise == Some(Cible::Programme(1)), "la souris trouve la bonne icône", format!("{:?}", b.vise));
            dire(b.vignettes.values().filter(|v| v.taille > 1.0).count() == 1, "une seule icône grossit sous la souris", format!("{} icônes", b.vignettes.len()));
            let tous: Vec<Cible> = [Cible::Demarrer, Cible::Rechercher, Cible::Taches].into_iter().chain((0..b.entrees.len()).map(Cible::Programme)).collect();
            for c in &tous {
                viser_cible(b, *c)?;
                if b.vise != Some(*c) {
                    dire(false, "chaque case répond à sa place", format!("{c:?} donne {:?}", b.vise));
                }
            }
            dire(true, "chaque case répond à sa place", format!("{} cases", tous.len()));
            viser_cible(b, Cible::Programme(0))?;
        }
        1 => {
            // L'attente est passée toute seule.
            dire(b.apercu.p.ouverte && b.apercu.cartes().len() == 3, "au survol, les trois fenêtres s'affichent", format!("{} cartes", b.apercu.cartes().len()));
            dire(b.apercu.miniatures.healthy(), "les images en direct marchent", String::new());
            let t = Instant::now();
            viser_cible(b, Cible::Programme(2))?;
            dire(b.apercu.de == Some(Cible::Programme(2)) && b.apercu.cartes().len() == 2, "d'une icône à l'autre, sans attendre", format!("{} cartes en {:.1} ms", b.apercu.cartes().len(), t.elapsed().as_secs_f32() * 1000.0));
            // Vers l'aperçu : il ne se ferme pas en route.
            let p = b.apercu.p.a_l_ecran();
            let c = b.apercu.cartes()[1].clone();
            partir(b)?;
            let q = (p.x + c.image.cx() * b.k, p.y + c.image.cy() * b.k);
            b.faux.0 = Some(q);
            b.souris_apercu(false)?;
            dire(sous(q) == b.apercu.p.s.saisie.0 as isize, "l'aperçu reçoit les clics", fenetres::nom_classe(sous(q)));
            dire(c.image.w == 200.0 && c.image.h == 112.0, "chaque image a la taille de Windows", format!("{:?}", c.image));
            b.agrandir()?;
            let (vue, r) = b.apercu.grandeur.as_ref().map_or((false, RECT::default()), |g| g.a_l_ecran());
            dire(vue && r == fenetres::place(c.f) && b.apercu.grandeur.as_ref().is_some_and(|g| g.de == c.f), "la fenêtre survolée se montre en vraie grandeur, à sa place", format!("{r:?}"));
            dire(sous(q) == b.apercu.p.s.saisie.0 as isize, "elle reste sous l'aperçu et laisse passer la souris", fenetres::nom_classe(sous(q)));
        }
        2 => {
            dire(b.apercu.p.ouverte, "l'aperçu reste tant que la souris est dessus", String::new());
            let p = b.apercu.p.a_l_ecran();
            let c = b.apercu.cartes()[0].clone();
            faits();
            b.faux.0 = Some((p.x + c.croix.cx() * b.k, p.y + c.croix.cy() * b.k));
            b.appuyer_apercu()?;
            b.relacher_apercu()?;
            let f = faits();
            dire(f == [format!("fermer {}", c.f)] && b.apercu.p.ouverte, "la croix ferme cette fenêtre, l'aperçu reste", format!("{f:?}"));
            let c = b.apercu.cartes()[1].clone();
            b.faux.0 = Some((p.x + c.image.cx() * b.k, p.y + c.image.cy() * b.k));
            b.appuyer_apercu()?;
            b.relacher_apercu()?;
            dire(b.apercu.grandeur.is_none(), "la vraie grandeur s'en va avec l'aperçu", String::new());
            dire(!b.apercu.p.ouverte && b.devant == c.f && b.cases[2].actif, "un clic sur l'image montre cette fenêtre", format!("devant {:x}", b.devant));
            b.faux.1 = Some(c.f);
            partir(b)?;
        }
        3 => {
            dire(!b.apercu.p.s.visible(), "l'aperçu fermé n'est plus à l'écran", String::new());
            // Le clic se voit avant même que Windows n'ait répondu.
            viser_cible(b, Cible::Programme(1))?;
            b.appuyer()?;
            let t = Instant::now();
            b.relacher()?;
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            dire(b.cases[1].actif && !b.cases[2].actif && ms < 16.0, "l'icône cliquée change dans la même image", format!("{ms:.1} ms"));
            b.faux.1 = Some(base[1].fenetres[0]);
        }
        4 => {
            cliquer(b, Cible::Programme(1))?;
            dire(!b.cases[1].actif, "un second clic la réduit, et ça se voit tout de suite", format!("devant {:x}", b.devant));
            b.faux.1 = Some(0);
            b.nouvelle_de_windows(0x8006, base[3].fenetres[0])?;
            dire(b.cases[3].alerte, "une fenêtre qui clignote est signalée", String::new());
        }
        5 => {
            dire(unsafe { IsIconic(fenetres::h(base[1].fenetres[0])) }.as_bool(), "la fenêtre est bien réduite", String::new());
            b.nouvelle_de_windows(0x8004, base[3].fenetres[0])?;
            b.faux.1 = Some(base[3].fenetres[0]);
            b.fenetres()?;
            dire(!b.cases[3].alerte && b.cases[3].actif, "le signal part quand on la regarde", String::new());
            faits();
            for c in [Cible::Demarrer, Cible::Taches] {
                cliquer(b, c)?;
            }
            dire(faits() == ["touche 0", "touche 9"], "Démarrer et la vue des tâches", String::new());
            b.reglages.mettre(Champ::Noms, 2);
            b.appliquer(false)?;
            let large = b.plan.cases.iter().map(|c| c.1).fold(0.0, f32::max);
            dire(b.cases.len() == 8 && large > 100.0, "avec les titres, un bouton par fenêtre", format!("{} boutons", b.cases.len()));
            b.reglages.mettre(Champ::Noms, 1);
            b.appliquer(false)?;
            dire(b.cases.iter().filter(|c| !c.titre.is_empty()).count() == 1, "ou le titre de celle de devant seulement", String::new());
            b.reglages.mettre(Champ::Noms, 0);
            b.appliquer(false)?;
        }
        6 => {
            b.faux.3 = Some(foule(60));
            b.fenetres()?;
            let p = b.ilot(Genre::Programmes).place;
            let bout = b.ilots.iter().filter(|i| i.place.w > 0.0 && i.genre != Genre::Programmes && i.place.x > p.x).map(|i| i.place.x).fold(b.dim.0, f32::min);
            let dernier = b.plan.cases.last().map_or(0.0, |c| c.0 + c.1);
            dire(b.cases.len() + b.en_trop() == 60 && p.right() <= bout && dernier <= b.plan.largeur && place_ratee(b).is_none(), "soixante programmes, aucun perdu, rien l'un sur l'autre", format!("{} montrés, icônes de {:.0}, îlot jusqu'à {} sur {bout}, {:?}", b.cases.len(), b.plan.cote, p.right(), place_ratee(b)));
            // Un écran debout, avec la même barre : ce qui n'a pas la place est derrière « … », et y répond.
            b.faux.3 = Some(foule(20));
            mettre_l_ecran(b, Some((1080, 1920, 1.0)))?;
            b.fenetres()?;
            dire(place_ratee(b).is_none() && b.en_trop() > 0, "sur un écran debout, rien ne se chevauche", format!("{:?}, replié {:?}, {} programmes en trop", place_ratee(b), b.tenue.replies, b.en_trop()));
            cliquer(b, Cible::Reste)?;
            let (attendu, p) = (b.en_trop() + b.tenue.replies.iter().filter(|g| **g != Genre::Avis).count(), b.panneau.p.verre.target().rect);
            let dedans = b.panneau.zones.iter().all(|z| z.0.bottom() * b.k <= p.h);
            dire(b.panneau.ouvert == Some(Detail::Reste) && b.panneau.zones.len() >= attendu && dedans, "« … » montre tout ce qui manque", format!("{} choses pour {attendu}, dans {} px : {dedans}", b.panneau.zones.len(), p.h));
            let n = b.cases.len();
            // Ces faux programmes se partagent les mêmes fenêtres : déjà devant, un clic la réduirait.
            b.devant = 0;
            let z = zone(b, |a| *a == Action::Programme(n)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(b.devant == b.entrees[n].fenetres[0] && b.panneau.ouvert.is_none(), "un programme y répond comme sur la barre", format!("devant {:x}", b.devant));
            if let Some(g) = b.tenue.replies.iter().copied().find(|g| *g == Genre::Systeme) {
                cliquer(b, Cible::Reste)?;
                let z = zone(b, |a| *a == Action::Element(g)).unwrap_or_default();
                cliquer_panneau(b, z)?;
                dire(b.panneau.ouvert == Some(Detail::Ilot(g)), "un élément replié ouvre son détail", format!("{:?}", b.panneau.ouvert));
                b.fermer_panneau()?;
            }
            mettre_l_ecran(b, None)?;
            dire(place_ratee(b).is_none(), "l'écran recouché, tout revient", format!("{:?}", b.tenue));
            b.faux.3 = Some(base.clone());
            b.fenetres()?;
            // Des icônes près de l'heure ; le volume, que la pilule montre, n'y est pas deux fois.
            dire(b.ilot(Genre::Son).place.w == 0.0 && b.deja(Widget::Volume), "rien n'est en double au départ", String::new());
            let de_windows = |id: &str, g| Avis { id: id.into(), chemin: systeme32("explorer.exe"), double: Some(g), ..Default::default() };
            let quatre = [de_windows("son", Genre::Son), de_windows("reseau", Genre::Reseau), de_windows("cles", Genre::Cles), Avis { id: "autre".into(), ..Default::default() }];
            let ids = |b: &Barre| b.avis.iter().map(|a| a.id.clone()).collect::<Vec<_>>();
            b.etats.cles = vec![('E', "Photos".into())];
            b.ranger_avis(&quatre)?;
            let avec = ids(b);
            b.etats.cles = vec![];
            [Genre::Son, Genre::Reseau, Genre::Pilule].iter().for_each(|g| b.reglages.montrer(*g, false));
            b.ranger_avis(&quatre)?;
            let sans = ids(b);
            [Genre::Son, Genre::Reseau, Genre::Pilule].iter().for_each(|g| b.reglages.montrer(*g, true));
            dire(avec == ["autre"] && sans.len() == 4, "le son, le réseau et les clés de Windows ne doublent pas ceux de la barre", format!("{avec:?} puis {sans:?}"));
            b.reglages.mettre(Champ::PSeul, 0);
            b.avis = (0..12).map(|n| Avis { id: n.to_string(), chemin: systeme32("explorer.exe"), texte: format!("Icône {n}\nligne deux"), ..Default::default() }).collect();
            b.refaire(true)?;
            dire(b.places_avis.len() == 12 && b.ilot(Genre::Reseau).place.w > 0.0 && b.ilot(Genre::Son).place.w > 0.0, "douze icônes près de l'heure ; le réseau et le son sont à part", format!("{}", b.places_avis.len()));
            // Serrées, puis écartées : chaque clic va toujours à la bonne icône.
            let ecart = |b: &Barre| (b.places_avis[1].0 - b.places_avis[0].0, (b.place_de(Cible::Son).cx() - b.place_de(Cible::Rapides).cx()).abs() / b.k);
            let normal = ecart(b);
            for p in [10, 150] {
                b.reglages.mettre(Champ::Petites, p);
                b.refaire(true)?;
                let e = ecart(b);
                let y = b.ilot(Genre::Son).place.cy();
                let juste = [Genre::Son, Genre::Reseau].iter().all(|g| b.element_sous(b.ilot(*g).place.cx(), y) == Some(*g as usize));
                dire(juste && if p < 100 { e.0 < normal.0 && e.1 < normal.1 } else { e.0 > normal.0 && e.1 > normal.1 }, "l'écart des petites icônes se règle, et chacune garde son clic", format!("{p} % : {e:?}, {normal:?} au départ, {juste}"));
            }
            b.reglages.mettre(Champ::Petites, 100);
            b.refaire(true)?;
            dire(ecart(b) == normal, "et revient comme au départ", format!("{:?}", ecart(b)));
            for n in [0, 7, 11] {
                viser_cible(b, Cible::Avis(n))?;
                b.apercevoir()?;
                let m = b.apercu.mots();
                if m.as_ref().is_none_or(|m| m.0 != format!("Icône {n}") || m.1.len() != 1) {
                    dire(false, "chaque icône dit son nom", format!("{n} : {m:?} {:?} {:?} {:?}", b.place_de(Cible::Avis(n)), b.vise, b.ilots.iter().map(|i| (i.genre, i.place.x as i32, i.place.w as i32)).collect::<Vec<_>>()));
                }
            }
            dire(true, "chaque icône dit son nom", String::new());
            essayer_les_icones_de_windows(b)?;
            faits();
            cliquer(b, Cible::Rapides)?;
            dire(faits() == ["touche 41"], "les réglages rapides", String::new());
            essayer_la_pilule(b)?;
            essayer_les_widgets(b)?;
            essayer_l_heure(b)?;
            essayer_alt_tab(b)?;
            essayer_le_son(b)?;
            for g in [Genre::Mode, Genre::Systeme, Genre::Batteries] {
                viser_cible(b, Cible::Ilot(g))?;
                b.apercevoir()?;
                dire(b.apercu.mots().is_some() && b.ilot(g).place.w > 0.0, "l'îlot dit tout au survol", format!("{:?}", b.apercu.mots()));
            }
            partir(b)?;
        }
        7 => {
            for g in [Genre::Heure, Genre::Systeme, Genre::Mode, Genre::Batteries] {
                cliquer(b, Cible::Ilot(g))?;
                dire(b.panneau.ouvert == Some(Detail::Ilot(g)) && b.panneau.p.ouverte, "un clic ouvre le détail", format!("{g:?}"));
            }
            let p = b.panneau.p.a_l_ecran();
            dire(sous((p.cx(), p.cy())) == b.panneau.p.s.saisie.0 as isize, "le panneau reçoit les clics", String::new());
            dire(p.x >= b.ecran.left as f32 && p.right() <= b.ecran.right as f32 && p.bottom() < b.place_barre().y, "il tient au-dessus de la barre", format!("{p:?}"));
            cliquer(b, Cible::Ilot(Genre::Batteries))?;
            dire(b.panneau.ouvert.is_none(), "un second clic le ferme", String::new());
        }
        8 => {
            // Il lui faut un quart de seconde pour s'effacer.
            if b.panneau.p.s.visible() {
                std::thread::sleep(Duration::from_millis(270));
                b.finir()?;
            }
            dire(!b.panneau.p.s.visible(), "le panneau fermé n'est plus à l'écran", String::new());
            b.ouvrir(Detail::Reglages)?;
            for (o, nom) in ONGLETS.iter().enumerate() {
                b.agir(Action::Onglet(o))?;
                let p = b.panneau.p.a_l_ecran();
                let (l, h) = (p.w / b.k, p.h / b.k);
                // Le bouton « large » est exprès dans la case qu'il agrandit, visé avant elle.
                let z: Vec<_> = b.panneau.zones.iter().filter(|z| !matches!(z.1, Action::Elargir(_))).collect();
                let dedans = z.iter().all(|z| z.0.x >= 0.0 && z.0.right() <= l && z.0.y >= 0.0 && z.0.bottom() <= h);
                let croise = z.iter().enumerate().any(|(i, a)| z[i + 1..].iter().any(|b| a.0.x + 0.5 < b.0.right() && b.0.x + 0.5 < a.0.right() && a.0.y + 0.5 < b.0.bottom() && b.0.y + 0.5 < a.0.bottom()));
                let fautifs: Vec<_> = z.iter().enumerate().filter(|(i, a)| a.0.y < 0.0 || a.0.bottom() > h || a.0.right() > l || z[i + 1..].iter().any(|b| a.0.x + 0.5 < b.0.right() && b.0.x + 0.5 < a.0.right() && a.0.y + 0.5 < b.0.bottom() && b.0.y + 0.5 < a.0.bottom())).map(|(_, z)| z).take(3).collect();
                dire(dedans && !croise, "tout tient dans l'onglet, rien ne se couvre", format!("{nom} : {} commandes, {l:.0} sur {h:.0} ; {fautifs:?}", z.len()));
            }
            // Chaque interrupteur et chaque choix, l'un après l'autre, avec un vrai clic.
            let mut faits_ = 0;
            for o in [0, 2, 3, 4, panneau::ALLURE, panneau::COLORIS] {
                b.agir(Action::Onglet(o))?;
                let choix: Vec<(Champ, i32)> = b.panneau.zones.iter().filter_map(|z| if let Action::Regler(c, v) = z.1 { Some((c, v)) } else { None }).collect();
                for (c, v) in choix {
                    if matches!(c, Champ::Ecran | Champ::Pareil) {
                        continue;
                    }
                    let avant = b.reglages.de(c);
                    let Some(z) = zone(b, |a| *a == Action::Regler(c, v)) else { continue };
                    cliquer_panneau(b, z)?;
                    if b.reglages.de(c) != v || garde(b, c) != v {
                        dire(false, "un clic change le réglage et le garde", format!("{c:?} voulu {v}, lu {} et {}", b.reglages.de(c), garde(b, c)));
                    }
                    faits_ += 1;
                    b.agir(Action::Regler(c, avant))?;
                }
            }
            dire(faits_ > 35, "un clic change le réglage et le garde", format!("{faits_} choix essayés"));
        }
        9 => {
            // Une réglette, tenue puis lâchée.
            b.agir(Action::Onglet(panneau::ALLURE))?;
            let mut n = 0;
            let mut t = Duration::ZERO;
            for c in [Champ::Hauteur, Champ::Cote, Champ::Serre, Champ::Rond, Champ::Jour, Champ::Verre] {
                if c == Champ::Verre {
                    b.agir(Action::Onglet(panneau::COLORIS))?;
                }
                let Some(z) = zone(b, |a| *a == Action::Glisser(c)) else { continue };
                let avant = b.reglages.de(c);
                let p = b.panneau.p.a_l_ecran();
                let en = |x: f32| (p.x + (z.x + z.w * x) * b.k, p.y + z.cy() * b.k);
                let (debut, fin) = (en(0.2), en(0.8));
                b.faux.0 = Some(debut);
                b.appuyer_panneau()?;
                b.faux.0 = Some(fin);
                b.souris_panneau(false)?;
                let d = Instant::now();
                b.appliquer(false)?;
                t = t.max(d.elapsed());
                b.relacher_panneau()?;
                let b_ = reglages::CHAMPS[c as usize];
                let mini = match c { Champ::Hauteur => 32, Champ::Cote => 14, _ => b_.3 };
                let voulu = (mini as f32 + 0.8 * (b_.4 - mini) as f32).round() as i32;
                if (b.reglages.de(c) - voulu).abs() > 1 || garde(b, c) != b.reglages.de(c) {
                    dire(false, "une réglette suit la souris", format!("{c:?} : {} au lieu de {voulu}", b.reglages.de(c)));
                }
                n += 1;
                b.agir(Action::Regler(c, avant))?;
            }
            dire(n == 6, "les six réglettes suivent la souris", format!("au plus {:.0} ms par image", t.as_secs_f32() * 1000.0));
            b.agir(Action::Onglet(1))?;
            let z = zone(b, |a| *a == Action::Montrer(Genre::Batteries)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(b.ilot(Genre::Batteries).place.w == 0.0 && !b.reglages.pose(Genre::Batteries).montre, "un îlot se cache", String::new());
            let z = zone(b, |a| *a == Action::Montrer(Genre::Batteries)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(b.ilot(Genre::Batteries).place.w > 0.0, "et revient", String::new());
            let z = zone(b, |a| *a == Action::Deplacer(Genre::Heure, false)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(b.reglages.ilots[Genre::TOUS.len() - 1].genre != Genre::Heure, "les îlots changent de place", String::new());
            b.agir(Action::Regler(Champ::Haut, 1))?;
            dire(b.coin.1 <= b.ecran.top && b.panneau.p.a_l_ecran().y < 200.0, "en haut de l'écran, le panneau s'ouvre vers le bas", format!("{}", b.panneau.p.a_l_ecran().y));
            b.agir(Action::Onglet(panneau::ALLURE))?;
            let z = zone(b, |a| *a == Action::Remettre).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(!b.reglages.oui(Champ::Haut) && b.reglages.ilots[Genre::TOUS.len() - 1].genre == Genre::Heure, "tout se remet comme au début", String::new());
            b.fermer_panneau()?;
            essayer_de_modifier(b)?;
            essayer_les_dispositions(b)?;
            essayer_dossiers(b)?;
        }
        10 => {
            cliquer(b, Cible::Rechercher)?;
            // Un bureau à part n'a jamais de fenêtre « de devant » : on regarde qui a le clavier.
            dire(b.recherche.p.ouverte && unsafe { GetFocus() } == b.recherche.p.s.saisie, "la recherche s'ouvre et prend le clavier", String::new());
            dire(b.recherche.lignes.len() == 18, "dès la première fois, elle montre dix-huit applications", format!("{} sur {} choses connues", b.recherche.lignes.len(), b.c.index.borrow().fixes().count()));
            // Le clavier est passé chez nous : la fenêtre d'avant reste celle de devant.
            dire(b.devant == base[3].fenetres[0], "la fenêtre d'avant garde son repère", format!("{:x}", b.devant));
        }
        11 => {
            // De vrais messages de clavier, envoyés à notre fenêtre seulement.
            let f = b.recherche.p.s.saisie;
            for c in "bloc".chars() {
                let _ = unsafe { PostMessageW(Some(f), WM_CHAR, WPARAM(c as usize), LPARAM(0)) };
            }
        }
        12 => {
            let q = b.recherche.question();
            dire(q == "bloc" && b.recherche.lignes.len() >= 4, "elle suit ce qu'on tape", format!("{q} : {:?}", b.recherche.lignes.iter().map(|l| &l.nom).collect::<Vec<_>>()));
            let t = Instant::now();
            for c in "k".chars() {
                b.lettre(c)?;
            }
            let ms = t.elapsed().as_secs_f32() * 1000.0;
            dire(ms < 30.0, "une lettre s'affiche sans attendre", format!("{ms:.1} ms"));
            b.touche_avec(VK_BACK, false)?;
            b.touche_avec(VK_DOWN, false)?;
            dire(b.recherche.choisi == 1, "les flèches choisissent", String::new());
            b.touche_avec(VK_UP, false)?;
            faits();
            let l = b.recherche.lignes[0].clone();
            b.touche_avec(VK_RETURN, false)?;
            dire(faits() == [l.ouvrir.clone()] && !b.recherche.p.ouverte, "Entrée ouvre et referme", format!("{} {}", l.nom, l.ouvrir));
        }
        13 => {
            b.basculer_recherche()?;
            dire(b.recherche.lignes[0].nom.to_lowercase().contains("bloc") || b.recherche.lignes[0].sorte != index::Sorte::Application, "ce qu'on ouvre souvent passe devant", b.recherche.lignes[0].nom.clone());
            for (q, veut) in [("12*7,5", "90"), ("2+2*3", "8")] {
                b.inserer(q)?;
                faits();
                let nom = b.recherche.lignes[0].nom.clone();
                dire(nom.contains(veut), "elle calcule", format!("{q} : {nom}"));
                b.touche_avec(VK_ESCAPE, false)?;
            }
            b.inserer("météo à paris")?;
            let web = b.recherche.lignes.iter().position(|l| l.sorte == index::Sorte::Web).unwrap_or(0);
            b.recherche.choisi = web;
            b.touche_avec(VK_RETURN, false)?;
            let f = faits();
            dire(f.len() == 1 && f[0].starts_with("https://") && !f[0].contains(' '), "elle cherche sur le Web", format!("{f:?}"));
            b.basculer_recherche()?;
            b.inserer("zzz")?;
            let w = b.recherche.lignes.iter().position(|l| l.sorte == index::Sorte::Windows).unwrap_or(0);
            b.recherche.choisi = w;
            b.touche_avec(VK_RETURN, false)?;
            dire(faits() == ["touche 53"], "ou ouvre celle de Windows", String::new());
            b.basculer_recherche()?;
            let appuyer = |b: &mut Barre, quoi: Bouton| -> Result<()> {
                let Some(z) = b.recherche.zones.iter().find(|z| z.1 == quoi).map(|z| z.0) else { return Ok(()) };
                let p = b.recherche.p.a_l_ecran();
                b.faux.0 = Some((p.x + z.cx() * b.k, p.y + z.cy() * b.k));
                b.appuyer_recherche()?;
                b.relacher_recherche()
            };
            appuyer(b, Bouton::Energie(Energie::Eteindre))?;
            dire(faits().is_empty() && b.recherche.p.ouverte, "éteindre demande d'abord", String::new());
            appuyer(b, Bouton::Energie(Energie::Eteindre))?;
            dire(faits() == ["Eteindre"] && !b.recherche.p.ouverte, "et s'éteint au second clic", String::new());
            // Le réglage peut rendre la recherche de Windows.
            b.reglages.mettre(Champ::Recherche, 1);
            cliquer(b, Cible::Rechercher)?;
            dire(faits() == ["touche 53"] && !b.recherche.p.ouverte, "ou celle de Windows, au choix", String::new());
            b.reglages.mettre(Champ::Recherche, 0);
            b.basculer_recherche()?;
        }
        14 => {
            // Une autre fenêtre passe devant : la recherche se ferme.
            let _ = unsafe { PostMessageW(Some(b.recherche.p.s.saisie), WM_ACTIVATE, WPARAM(WA_INACTIVE as usize), LPARAM(0)) };
        }
        15 => {
            dire(!b.recherche.p.ouverte, "un clic ailleurs ferme la recherche", String::new());
            b.basculer_recherche()?;
            b.recherche.active = true;
            b.faux.1 = Some(base[4].fenetres[0]);
            b.fenetres()?;
            dire(!b.recherche.p.ouverte, "même si Windows a oublié de prévenir", String::new());
            let avant = b.entrees.len();
            b.epingler(0)?;
            b.faux.3 = Some(vec![]);
            b.fenetres()?;
            dire(b.entrees.len() == 1 && b.entrees[0].fenetres.is_empty(), "un programme épinglé reste, même fermé", format!("{avant} puis {}", b.entrees.len()));
            faits();
            cliquer(b, Cible::Programme(0))?;
            dire(faits().len() == 1, "un clic l'ouvre", String::new());
            b.epingler(0)?;
            dire(b.entrees.is_empty(), "désépinglé, il part", String::new());
            b.faux.3 = Some(base.clone());
            b.fenetres()?;
            // De vrais messages de souris, envoyés à notre fenêtre seulement.
            b.faux.0 = Some(milieu_ecran(b.place_de(Cible::Ilot(Genre::Heure))));
            for m in [WM_MOUSEMOVE, WM_LBUTTONDOWN, WM_LBUTTONUP] {
                let _ = unsafe { PostMessageW(Some(b.s.saisie), m, WPARAM(0), LPARAM(0)) };
            }
        }
        16 => {
            // Alt + F4 : Windows détruirait la fenêtre, et elle ne se rouvrirait plus.
            for s in [&b.recherche.p.s, &b.panneau.p.s, &b.apercu.p.s] {
                for f in [s.f, s.saisie] {
                    let _ = unsafe { PostMessageW(Some(f), WM_CLOSE, WPARAM(0), LPARAM(0)) };
                }
            }
            dire(b.panneau.ouvert == Some(Detail::Ilot(Genre::Heure)), "un vrai clic passe par la fenêtre invisible", format!("{:?}", b.panneau.ouvert));
            b.fermer_panneau()?;
            // Un faux jeu : une fenêtre sans bord, grande comme l'écran.
            let (l, h) = (b.ecran.right - b.ecran.left, b.ecran.bottom - b.ecran.top);
            let f = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("faux jeu"), WS_POPUP | WS_VISIBLE, b.ecran.left, b.ecran.top, l, h, None, None, None, None)? };
            JEU.set(f.0 as isize);
            viser_cible(b, Cible::Programme(0))?;
            b.apercevoir()?;
            b.faux.1 = Some(f.0 as isize);
            b.fenetres()?;
            dire(b.cachee && !b.s.visible() && !b.apercu.p.s.visible(), "en jeu, la barre et ses aperçus s'effacent", String::new());
            dire(b.suivi.rythme() == systeme::Rythme::Rien && b.musique.en_pause() && b.suivi_avis.en_pause(), "en jeu, plus aucune mesure", format!("{:?}", b.suivi.rythme()));
        }
        17 => {
            let la = [&b.recherche.p.s, &b.panneau.p.s, &b.apercu.p.s].iter().all(|s| unsafe { IsWindow(Some(s.f)).as_bool() && IsWindow(Some(s.saisie)).as_bool() });
            dire(la, "Alt + F4 ne détruit aucune fenêtre", String::new());
            let crans: Vec<i32> = [40, 40, 40, 120, -30, -240, 90, -120].into_iter().map(|d| b.crans(d)).collect();
            dire(crans == [0, 0, 1, 1, 0, -2, 0, -1], "une molette précise compte les mêmes crans qu'une autre", format!("{crans:?}"));
            essayer_le_plein_ecran(b, base[0].fenetres[0])?;
            b.faux.1 = Some(base[0].fenetres[0]);
            let _ = unsafe { DestroyWindow(fenetres::h(JEU.get())) };
            b.fenetres()?;
            dire(!b.cachee && b.s.visible(), "après le jeu, la barre revient", String::new());
            essayer_le_bureau(b, base[0].fenetres[0])?;
            // Un écran qui change de taille et d'échelle sans que Windows le dise.
            let (e, k, p) = (b.ecran, b.k, b.place_barre());
            b.verifier_ecran()?;
            (b.k, b.ecran.right) = (k * 1.5, e.right - 640);
            b.installer()?;
            (b.k, b.ecran.right) = (k * 1.5, e.right - 640);
            b.verifier_ecran()?;
            dire((b.ecran, b.k, b.place_barre()) == (e, k, p), "un écran changé en silence est remesuré", format!("{:?}", b.place_barre()));
            for nom in b.profils.iter().map(|p| p.nom.clone()).collect::<Vec<_>>() {
                b.reglages.profil = Some(nom.clone());
                b.relire();
                b.installer()?;
                let h = b.ilot(Genre::Mode).place.h / b.k;
                dire((h - b.taille.barre).abs() < 1.0, "profil de TrayCompact suivi", format!("{nom} : {h}"));
            }
            b.reglages.profil = None;
            b.reglages.mettre(Champ::Centre, 1);
            b.relire();
            b.installer()?;
            let v: Vec<Rect> = b.ilots.iter().filter(|i| i.place.w > 0.0).map(|i| i.place).collect();
            let (g, d) = (v.iter().map(|r| r.x).fold(f32::MAX, f32::min), v.iter().map(|r| r.right()).fold(0.0, f32::max));
            dire(((g + d) / 2.0 - b.dim.0 / 2.0).abs() < 4.0, "tout regroupé au milieu", format!("{g} à {d} sur {}", b.dim.0));
            b.reglages.mettre(Champ::Centre, 0);
            b.installer()?;
            // Un écran plus étroit que le panneau et la recherche : ils se posent au bord.
            let e = b.ecran;
            b.ecran.right = e.left + 260;
            b.ouvrir(Detail::Reglages)?;
            b.fermer_panneau()?;
            b.basculer_recherche()?;
            b.fermer_recherche()?;
            b.ecran = e;
            dire(true, "sur un écran très étroit, rien ne plante", String::new());
            b.faux.2 = Some(vec![RECT { right: b.ecran.left + 500, ..b.ecran }]);
            b.fenetres()?;
        }
        18 => {
            let voile = |g: Genre| b.iles.iter().find(|i| i.genres.contains(&g)).map_or(-1.0, |i| i.bord.voile);
            let (g, d) = (voile(Genre::Mode), voile(Genre::Heure));
            dire(g == 1.0 && d == 0.0, "le verre s'épaissit au-dessus d'une fenêtre seulement", format!("{} et {}", g, d));
            b.faux.2 = Some(vec![]);
            b.fenetres()?;
            // Collée au bord : une seule plaque, d'un bout à l'autre.
            let avant = b.place_barre();
            b.agir(Action::Regler(Champ::Colle, 1))?;
            let (p, bas) = (b.place_barre(), b.coin.1 as f32 + b.dim.1);
            dire(p.bottom() == bas && p.bottom() > avant.bottom() && p.w == (b.ecran.right - b.ecran.left) as f32, "collée au bord, sur toute la largeur", format!("{p:?}"));
            let i = b.ilot(Genre::Programmes).place;
            let vide = (b.coin.0 as f32 + i.right() + 60.0 * b.k, p.bottom() - 1.0);
            dire(sous(vide) == moi, "elle prend la souris partout, jusqu'au dernier pixel", fenetres::nom_classe(sous(vide)));
            viser_cible(b, Cible::Programme(2))?;
            dire(b.vise == Some(Cible::Programme(2)), "la souris y trouve la bonne icône", format!("{:?}", b.vise));
            partir(b)?;
            for (c, colle) in [(Cote::Milieu, true), (Cote::Milieu, false), (Cote::Gauche, false)] {
                b.reglages.mettre(Champ::Colle, colle as i32);
                b.reglages.mettre(Champ::Centre, 0);
                b.reglages.ranger(Genre::Programmes, c);
                b.appliquer(true)?;
                // Avec le logo de Windows, dans le même îlot.
                let (l, p) = (b.ilot(Genre::Demarrer).place, b.ilot(Genre::Programmes).place);
                let i = smooth_shapes::rect(l.x, l.y, p.right() - l.x, l.h);
                // La vraie musique du PC peut se trouver entre les deux.
                let avant = b.ilots.iter().filter(|e| e.place.w > 0.0 && e.place.x < l.x).map(|e| e.place.right()).fold(0.0, f32::max);
                let bon = if c == Cote::Milieu { (i.cx() - b.dim.0 / 2.0).abs() <= 1.0 } else { avant > 0.0 && i.x - avant < 20.0 * b.k };
                dire(bon && reglages::Reglages::lire(lieux::reglages()).pose(Genre::Programmes).cote == c, "les programmes au centre ou à gauche", format!("{c:?}, collée {colle} : {i:?}"));
            }
            b.agir(Action::Regler(Champ::Cacher, 1))?;
            b.fenetres()?;
            dire(!b.retiree && b.s.visible(), "elle ne se cache pas d'un coup", String::new());
        }
        22 => allumer(b, 0),
        24 => {
            dire(!b.c.eteint.get() && b.suivi.rythme() == systeme::Rythme::Normal, "ils se rallument : tout reprend", format!("{:?}", b.suivi.rythme()));
            b.faux.2 = Some(vec![b.ecran]);
            b.fenetres()?;
        }
        19 | 26 => {} // six dixièmes de seconde, puis le temps de glisser
        20 => {
            dire(b.retiree && !b.s.visible(), "personne ne s'en sert : elle se cache", format!("retirée {}, visible {}", b.retiree, b.s.visible()));
            dire(b.suivi.rythme() == systeme::Rythme::Rien && b.musique.en_pause() && b.suivi_avis.en_pause(), "cachée, plus aucune mesure", format!("{:?}", b.suivi.rythme()));
            let e = b.ecran;
            let bord = ((e.left + e.right) as f32 / 2.0, e.bottom as f32 - 1.0);
            dire(![b.s.f.0 as isize, moi].contains(&sous(bord)), "aucune fenêtre n'est laissée au bord : le curseur n'est pas gêné", fenetres::nom_classe(sous(bord)));
            b.faux.0 = Some(bord);
        }
        21 => {
            // Les vrais écrans sont peut-être éteints pendant l'essai : elle revient, sans rien mesurer.
            let voulu = if b.c.eteint.get() { systeme::Rythme::Rien } else { systeme::Rythme::Normal };
            dire(!b.retiree && b.s.visible() && b.suivi.rythme() == voulu, "la souris au bord la fait revenir", format!("{:?}, écrans éteints : {}", b.suivi.rythme(), b.c.eteint.get()));
            partir(b)?;
            b.agir(Action::Regler(Champ::Cacher, 2))?;
            b.fenetres()?;
        }
        23 => {
            dire(!b.retiree && b.s.visible(), "si rien ne la touche, elle reste", String::new());
            dire(b.c.eteint.get() && b.suivi.rythme() == systeme::Rythme::Rien && b.musique.en_pause(), "écrans éteints : plus aucune mesure", format!("{:?}", b.suivi.rythme()));
            allumer(b, 1);
        }
        // Le temps de glisser.
        25 if (!b.retiree || b.s.visible()) && ATTENDU.replace(ATTENDU.get() + 1) < 6 => PAS.set(n),
        25 => {
            dire(b.retiree && !b.s.visible(), "une fenêtre la touche : elle se cache", format!("{} attentes", ATTENDU.get()));
            b.basculer_recherche()?;
            dire(!b.retiree && b.s.visible() && b.recherche.p.ouverte, "la recherche au clavier la ramène aussitôt", String::new());
            b.fermer_recherche()?;
        }
        27 => {
            dire(b.retiree, "puis elle repart", String::new());
            b.faux.2 = Some(vec![]);
            b.fenetres()?;
            dire(!b.retiree && b.s.visible(), "la fenêtre s'écarte : elle revient", String::new());
            b.agir(Action::Regler(Champ::Cacher, 0))?;
            sans_traduction();
            let notes = notes();
            dire(notes.is_empty(), "aucune erreur notée", notes);
            unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
        }
        _ => {}
    }
    Ok(())
}
/// Le panneau du son, avec un son inventé.
/// Tire un élément de là où est la souris jusqu'à ces points, puis le lâche.
fn glisser_vers(b: &mut Barre, points: &[(f32, f32)], lacher: bool) -> Result<()> {
    for p in points {
        // En plusieurs fois, comme une vraie main.
        let d = b.faux.0.unwrap_or_default();
        for n in 1..=8 {
            let x = n as f32 / 8.0;
            b.faux.0 = Some((d.0 + (p.0 - d.0) * x, d.1 + (p.1 - d.1) * x));
            crate::modifier::tirer(std::slice::from_mut(b)).unwrap_or(Ok(()))?;
        }
    }
    if lacher {
        crate::modifier::lacher(std::slice::from_mut(b));
        b.bouger()?;
        b.replacer_panneau()?;
    }
    Ok(())
}
fn essayer_de_modifier(b: &mut Barre) -> Result<()> {
    b.fermer_panneau()?;
    b.agir(Action::Remettre)?;
    b.agir(Action::Personnaliser)?;
    dire(b.modifiable() && b.panneau.onglet == 0 && !b.annulable(), "« Modifier la barre » s'ouvre sur l'essentiel", String::new());
    let depart = b.reglages.texte();
    faits();
    let milieu = |b: &Barre, g: Genre| milieu_ecran(b.place_de(Cible::Ilot(g)));
    dire(b.ilot(Genre::Demarrer).place.right() <= b.ilot(Genre::Programmes).place.x + 8.0 * b.k && b.iles.iter().any(|i| i.genres == [Genre::Demarrer, Genre::Programmes]), "le logo de Windows est au milieu, avec les programmes", String::new());
    // Batteries, de la droite au milieu de l'îlot de la recherche.
    b.faux.0 = Some(milieu(b, Genre::Batteries));
    b.appuyer()?;
    let but = milieu(b, Genre::Recherche);
    glisser_vers(b, &[(but.0 + 4.0 * b.k, but.1)], false)?;
    let avec = |b: &Barre| b.iles.iter().any(|i| i.genres.contains(&Genre::Batteries) && i.genres.contains(&Genre::Recherche));
    dire(avec(b) && b.reglages.texte() != depart && garde_texte() == depart, "l'élément suit la souris d'îlot en îlot, rien n'est encore gardé", String::new());
    glisser_vers(b, &[], true)?;
    dire(avec(b) && garde_texte() == b.reglages.texte() && b.annulable(), "lâché, il reste là et c'est gardé", String::new());
    dire(faits().is_empty() && b.recherche.p.ouverte == false, "les éléments ne font rien d'autre pendant ce temps", String::new());
    // Hors de la barre : retiré.
    b.faux.0 = Some(milieu(b, Genre::Mode));
    b.appuyer()?;
    let p = milieu(b, Genre::Mode);
    glisser_vers(b, &[(p.0, p.1 - 300.0 * b.k)], true)?;
    dire(!b.reglages.pose(Genre::Mode).montre && b.ilot(Genre::Mode).place.w == 0.0, "tiré hors de la barre, il est retiré", String::new());
    // Du panneau jusqu'à la barre.
    let z = zone(b, |a| *a == Action::Prendre(Genre::Mode)).unwrap_or_default();
    let p = b.panneau.p.a_l_ecran();
    b.faux.0 = Some((p.x + z.cx() * b.k, p.y + z.cy() * b.k));
    b.appuyer_panneau()?;
    let h = b.place_de(Cible::Ilot(Genre::Heure));
    glisser_vers(b, &[(h.right() - 3.0 * b.k, h.cy())], true)?;
    dire(b.reglages.pose(Genre::Mode).montre && b.ilot(Genre::Mode).place.x > b.ilot(Genre::Heure).place.x && b.iles.iter().any(|i| i.genres == [Genre::Mode]), "pris dans le panneau, il se pose dans un îlot à lui", format!("{:?}", b.reglages.ilots.last()));
    for _ in 0..3 {
        let z = zone(b, |a| *a == Action::Annuler).unwrap_or_default();
        cliquer_panneau(b, z)?;
    }
    dire(b.reglages.texte() == depart && !b.annulable(), "Annuler revient pas à pas au départ", String::new());
    for _ in 0..3 {
        let z = zone(b, |a| *a == Action::Refaire).unwrap_or_default();
        cliquer_panneau(b, z)?;
    }
    dire(b.reglages.texte() != depart && !b.refaisable() && garde_texte() == b.reglages.texte(), "l'autre flèche refait tout ce qui a été annulé", String::new());
    b.annuler()?;
    b.agir(Action::Regler(Champ::Verre, 33))?;
    dire(!b.refaisable(), "après un nouveau changement, il n'y a plus rien à refaire", String::new());
    while b.annulable() {
        b.annuler()?;
    }
    dire(b.reglages.texte() == depart, "et tout s'annule encore", String::new());
    // Un îlot vide disparaît.
    for g in [Genre::Recherche, Genre::Taches, Genre::Mode] {
        b.agir(Action::Montrer(g))?;
    }
    dire(b.iles.iter().all(|i| i.genres.is_empty() || i.genres.iter().all(|g| b.ilot(*g).place.w > 0.0)) && !b.iles.iter().any(|i| i.genres.contains(&Genre::Recherche)), "un îlot vide disparaît", String::new());
    for (n, (nom, x)) in reglages::TAILLES.iter().enumerate() {
        let z = zone(b, |a| *a == Action::Taille(n)).unwrap_or_default();
        cliquer_panneau(b, z)?;
        dire(b.taille.barre == x[0] as f32 && b.plan.cote == x[1] as f32 && b.reglages.taille() == Some(n), "une taille prête en un clic", format!("{nom} : {} et {}", b.taille.barre, b.plan.cote));
    }
    b.agir(Action::Disposer(1))?;
    dire(b.ilots.iter().filter(|i| i.place.w > 0.0).all(|i| i.place.x >= b.ilot(Genre::Demarrer).place.x), "le logo tout au début", String::new());
    // Le chiffre des batteries change, pas la largeur.
    b.agir(Action::Regler(Champ::Piles, 2))?;
    let l = b.ilot(Genre::Batteries).place.w;
    let avant = b.batteries.clone();
    b.batteries.iter_mut().for_each(|x| (x.pourcent, x.charge) = (100, true));
    b.refaire(true)?;
    dire(l > 0.0 && b.ilot(Genre::Batteries).place.w == l, "à 100 % ou en charge, l'îlot des batteries garde sa largeur", format!("{l}"));
    b.batteries = avant;
    b.agir(Action::Remettre)?;
    b.fermer_panneau()?;
    dire(!b.modifiable() && !b.annulable(), "fermé, il ne garde plus rien à annuler", String::new());
    faits();
    partir(b)
}
fn garde_texte() -> String {
    reglages::Reglages::lire(lieux::reglages()).texte()
}
fn essayer_la_pilule(b: &mut Barre) -> Result<()> {
    faits();
    let c = Cible::Ilot(Genre::Pilule);
    b.fermer_panneau()?;
    viser_cible(b, c)?;
    b.apercevoir()?;
    dire(b.panneau.ouvert == Some(Detail::Ilot(Genre::Pilule)) && b.panneau.au_survol, "la pilule s'ouvre sous la souris", format!("{:?}", b.panneau.ouvert));
    let p = b.panneau.p.a_l_ecran();
    let (l, h) = (p.w / b.k, p.h / b.k);
    let z = b.panneau.zones.clone();
    let tient = z.iter().all(|z| z.0.x >= 0.0 && z.0.right() <= l && z.0.bottom() <= h);
    let croise = z.iter().enumerate().any(|(i, a)| z[i + 1..].iter().any(|b| a.0.x + 0.5 < b.0.right() && b.0.x + 0.5 < a.0.right() && a.0.y + 0.5 < b.0.bottom() && b.0.y + 0.5 < a.0.bottom()));
    dire(tient && !croise && z.len() == 8 + b.opti.is_some() as usize * 2 + if b.piste.is_some() { 3 } else { 0 }, "ses commandes tiennent, rien ne se couvre", format!("{} commandes, {l:.0} sur {h:.0}", z.len()));
    // La souris passe de la pilule à son panneau : il reste.
    b.souris(true)?;
    let r = zone(b, |a| *a == Action::GlisserSon(Some(crate::panneau::MICRO))).unwrap_or_default();
    b.faux.0 = Some((p.x + (r.x + r.w * 0.2) * b.k, p.y + r.cy() * b.k));
    b.refermer_pilule()?;
    dire(b.panneau.ouvert.is_some(), "la souris dans le panneau, il reste ouvert", String::new());
    b.appuyer_panneau()?;
    b.faux.0 = Some((p.x + (r.x + r.w * 0.5) * b.k, p.y + r.cy() * b.k));
    b.souris_panneau(false)?;
    b.faux.0 = Some((-5000.0, -5000.0));
    b.refermer_pilule()?;
    dire(b.panneau.ouvert.is_some(), "une réglette tenue ne se ferme pas", String::new());
    b.relacher_panneau()?;
    let f = faits();
    dire(f.iter().any(|f| f == "son Micro(0.5)") && b.panneau.son.volume == Some((0.45, false)), "le micro se règle, pas le volume", format!("{f:?}"));
    for (a, veut) in [(Action::CouperSon(None), "son Couper"), (Action::CouperSon(Some(crate::panneau::MICRO)), "son CouperMicro")] {
        let r = zone(b, |x| *x == a).unwrap_or_default();
        cliquer_panneau(b, r)?;
        let f = faits();
        dire(f == [veut], "couper le son, couper le micro", format!("{f:?}"));
    }
    for oui in [true, false] {
        let r = zone(b, |x| *x == Action::Eveil).unwrap_or_default();
        cliquer_panneau(b, r)?;
        dire(b.c.eveil.borrow().is_some() == oui, "garder allumé, puis plus", String::new());
    }
    b.faux.0 = Some((-5000.0, -5000.0));
    b.souris_panneau(true)?;
    b.refermer_pilule()?;
    dire(b.panneau.ouvert.is_none(), "la souris partie, elle se referme", String::new());
    // Un clic la garde ouverte.
    viser_cible(b, c)?;
    b.apercevoir()?;
    cliquer(b, c)?;
    partir(b)?;
    b.refermer_pilule()?;
    dire(b.panneau.ouvert == Some(Detail::Ilot(Genre::Pilule)), "un clic la garde ouverte", String::new());
    let r = zone(b, |x| *x == Action::OuvrirSon).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(b.panneau.ouvert == Some(Detail::Son), "la sortie audio ouvre la liste", format!("{:?}", b.panneau.ouvert));
    b.fermer_panneau()?;
    b.reglages.mettre(Champ::PSurvol, 0);
    viser_cible(b, c)?;
    b.apercevoir()?;
    dire(b.panneau.ouvert.is_none() && b.apercu.mots().is_some(), "au clic seulement : le survol dit ce qu'elle montre", format!("{:?}", b.apercu.mots()));
    b.reglages.mettre(Champ::PSurvol, 1);
    b.fermer_apercu()?;
    faits();
    partir(b)
}
/// Chaque icône de Windows est un élément à part.
fn essayer_les_icones_de_windows(b: &mut Barre) -> Result<()> {
    b.etats.cles = vec![];
    b.etats.micro = vec![];
    b.refaire(true)?;
    dire(b.ilot(Genre::Cles).place.w == 0.0 && b.ilot(Genre::Micro).place.w == 0.0, "ni clé ni micro : leurs icônes ne sont pas là", String::new());
    b.etats.cles = vec![('E', "Photos".into()), ('F', String::new())];
    b.etats.micro = vec!["Discord".into()];
    b.refaire(true)?;
    for (g, c, mots) in [(Genre::Cles, Cible::Cles, vec!["Photos (E:)", "F:"]), (Genre::Micro, Cible::Micro, vec!["Discord"])] {
        viser_cible(b, c)?;
        b.apercevoir()?;
        dire(b.ilot(g).place.w > 0.0 && b.apercu.mots().is_some_and(|m| m.1 == mots), "branchée ou utilisé : l'icône dit quoi", format!("{:?}", b.apercu.mots()));
    }
    faits();
    cliquer(b, Cible::Micro)?;
    dire(faits() == ["ms-settings:privacy-microphone"], "le micro ouvre ses réglages", String::new());
    // Retirée, déplacée : seule, sans les autres.
    let avant = b.reglages.ilots.clone();
    b.agir(Action::Montrer(Genre::Reseau))?;
    dire(b.ilot(Genre::Reseau).place.w == 0.0 && b.ilot(Genre::Cles).place.w > 0.0 && b.ilot(Genre::Son).place.w > 0.0, "le réseau se retire seul", String::new());
    b.agir(Action::Montrer(Genre::Reseau))?;
    b.reglages.ranger(Genre::Cles, Cote::Gauche);
    b.installer()?;
    dire(b.ilot(Genre::Cles).place.x < b.ilot(Genre::Programmes).place.x && b.ilot(Genre::Micro).place.x > b.ilot(Genre::Programmes).place.x, "la clé se déplace seule", String::new());
    b.reglages.ilots = avant;
    (b.etats.cles, b.etats.micro) = (vec![], vec![]);
    b.installer()
}
/// Tirer un élément de la pilule, du milieu de sa case jusqu'à ce point du panneau, en unités.
fn tirer_widget(b: &mut Barre, ouverte: bool, w: Widget, vers: (f32, f32)) -> Result<()> {
    let r = zone(b, |a| *a == Action::Tenir(ouverte, w)).unwrap_or_default();
    let p = b.panneau.p.a_l_ecran();
    let a = |b: &mut Barre, x: f32, y: f32| b.faux.0 = Some((p.x + x * b.k, p.y + y * b.k));
    a(b, r.x + 20.0, r.cy());
    b.appuyer_panneau()?;
    for n in 1..=8 {
        let q = n as f32 / 8.0;
        a(b, r.x + 20.0 + (vers.0 - r.x - 20.0) * q, r.cy() + (vers.1 - r.cy()) * q);
        b.souris_panneau(false)?;
    }
    b.relacher_panneau()
}
fn essayer_les_widgets(b: &mut Barre) -> Result<()> {
    let depart = b.reglages.pilule.clone();
    b.reglages.mettre(Champ::PSeul, 1);
    b.fermer_panneau()?;
    b.agir(Action::ModifierPilule)?;
    let p = b.panneau.p.a_l_ecran();
    let (l, h) = (p.w / b.k, p.h / b.k);
    let z = b.panneau.zones.clone();
    dire(z.iter().all(|z| z.0.x >= 0.0 && z.0.right() <= l && z.0.bottom() <= h) && z.iter().filter(|z| matches!(z.1, Action::Tenir(..))).count() == 28, "tout ce que la pilule peut montrer est là, fermée et ouverte", format!("{} commandes, {l:.0} sur {h:.0}", z.len()));
    let r = zone(b, |a| *a == Action::Tenir(true, Widget::Heure)).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(b.reglages.pilule.a(true, Widget::Heure), "un clic ajoute une tuile", format!("{:?}", b.reglages.pilule.ouverte));
    let c = zone(b, |a| *a == Action::Tenir(true, Widget::Volume)).unwrap_or_default();
    tirer_widget(b, true, Widget::Heure, (c.x + 8.0, c.cy()))?;
    dire(b.reglages.pilule.ouverte[0].0 == Widget::Heure, "tirée, elle se range à sa place", format!("{:?}", b.reglages.pilule.ouverte));
    tirer_widget(b, true, Widget::Heure, (c.x + 8.0, -60.0))?;
    dire(!b.reglages.pilule.a(true, Widget::Heure), "tirée dehors, elle s'en va", format!("{:?}", b.reglages.pilule.ouverte));
    let r = zone(b, |a| *a == Action::Elargir(Widget::Volume)).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(b.reglages.pilule.ouverte[0] == (Widget::Volume, true), "le petit bouton la rend large", format!("{:?}", b.reglages.pilule.ouverte[0]));
    let c = zone(b, |a| *a == Action::Tenir(false, depart.fermee[0])).unwrap_or_default();
    tirer_widget(b, false, Widget::Batteries, (c.x + 6.0, c.cy()))?;
    dire(b.reglages.pilule.fermee[0] == Widget::Batteries && b.ilot(Genre::Batteries).place.w == 0.0, "fermée : pareil, et rien n'est montré deux fois", format!("{:?}", b.reglages.pilule.fermee));
    b.annuler()?;
    dire(b.reglages.pilule.fermee == depart.fermee, "et ça s'annule", format!("{:?}", b.reglages.pilule.fermee));
    b.fermer_panneau()?;
    b.reglages.pilule = depart;
    b.reglages.mettre(Champ::PSeul, 0);
    b.appliquer(true)?;
    // Bureau ou Jeu : une demande à Opti Monor, une seule, et rien pour le mode en cours.
    b.ouvrir(Detail::Ilot(Genre::Pilule))?;
    if b.opti.is_some() {
        faits();
        let r = zone(b, |a| *a == Action::PasserEnJeu(false)).unwrap_or_default();
        cliquer_panneau(b, r)?;
        dire(faits().is_empty(), "déjà en mode Bureau : rien n'est demandé", String::new());
        if b.panneau.ouvert.is_none() {
            b.ouvrir(Detail::Ilot(Genre::Pilule))?;
        }
        let r = zone(b, |a| *a == Action::PasserEnJeu(true)).unwrap_or_default();
        cliquer_panneau(b, r)?;
        dire(faits() == ["mode Jeu"] && b.panneau.ouvert.is_none(), "« Jeu » le demande à Opti Monor", String::new());
    }
    b.fermer_panneau()?;
    partir(b)
}
fn essayer_l_heure(b: &mut Barre) -> Result<()> {
    let c = Cible::Ilot(Genre::Heure);
    viser_cible(b, c)?;
    b.apercevoir()?;
    dire(b.panneau.ouvert == Some(Detail::Ilot(Genre::Heure)) && b.panneau.au_survol, "l'heure s'ouvre sous la souris", format!("{:?}", b.panneau.ouvert));
    let h = b.panneau.p.verre.target().rect.h;
    for (n, veut) in [(1, 1), (1, 2), (0, 0), (-1, -1)] {
        let r = zone(b, |a| *a == Action::Mois(n)).unwrap_or_default();
        cliquer_panneau(b, r)?;
        dire(b.panneau.mois == veut && b.panneau.p.verre.target().rect.h == h, "mois suivant, précédent, aujourd'hui, sans bouger", format!("{}", b.panneau.mois));
    }
    let large = b.ilot(Genre::Heure).place.w;
    let r = zone(b, |a| *a == Action::Regler(Champ::Cloche, 1)).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(b.ilot(Genre::Heure).place.w > large && b.panneau.ouvert.is_some(), "la cloche s'ajoute d'ici", format!("{large} puis {}", b.ilot(Genre::Heure).place.w));
    let r = zone(b, |a| *a == Action::Regler(Champ::Cloche, 0)).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(b.ilot(Genre::Heure).place.w == large, "et s'en va d'ici", String::new());
    // De l'heure à la pilule : l'une remplace l'autre.
    viser_cible(b, Cible::Ilot(Genre::Pilule))?;
    b.apercevoir()?;
    dire(b.panneau.ouvert == Some(Detail::Ilot(Genre::Pilule)), "de l'heure à la pilule, sans attendre", format!("{:?}", b.panneau.ouvert));
    viser_cible(b, c)?;
    b.apercevoir()?;
    cliquer(b, c)?;
    partir(b)?;
    b.refermer_pilule()?;
    dire(b.panneau.ouvert == Some(Detail::Ilot(Genre::Heure)), "un clic la garde ouverte", format!("{:?}", b.panneau.ouvert));
    faits();
    let r = zone(b, |a| *a == Action::Notifications).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(faits() == ["touche 4e"] && b.panneau.ouvert.is_none(), "les notifications de Windows sont à un clic", String::new());
    partir(b)
}
/// Barre repliée, puis cachée par un jeu : une fenêtre fermée quitte quand même la liste d'Alt + Tab.
fn essayer_la_liste_sans_barre(b: &mut Barre) -> Result<()> {
    let base = b.faux.3.clone();
    let v: Vec<isize> = (0..4).map(|n| fausse_fenetre(&format!("Fenêtre {n}"), 600, 400, false)).collect();
    let mut p = base.clone().unwrap_or_default();
    p[0].fenetres = v.clone();
    b.faux.3 = Some(p.clone());
    b.fenetres()?;
    ALT.store(true, Ordering::Relaxed);
    b.basculer(false)?;
    let cartes = |b: &Barre| b.bascule.as_ref().map(|x| x.cartes.iter().map(|c| c.f).filter(|f| v.contains(f)).collect::<Vec<_>>()).unwrap_or_default();
    let fermer = |b: &mut Barre, n: usize| -> Result<()> {
        let _ = unsafe { DestroyWindow(fenetres::h(v[n])) };
        p[0].fenetres.retain(|f| *f != v[n]);
        b.faux.3 = Some(p.clone());
        b.regarder(vec![])
    };
    let avant = cartes(b).len();
    let mut fermer = fermer;
    fermer(b, 1)?;
    dire(b.repliee() && avant == 4 && cartes(b).len() == 3 && !cartes(b).contains(&v[1]), "repliée, une fenêtre fermée quitte la liste d'Alt + Tab", format!("{avant} puis {}", cartes(b).len()));
    b.cachee = true;
    fermer(b, 2)?;
    b.cachee = false;
    dire(cartes(b).len() == 2, "cachée par un jeu aussi", format!("{}", cartes(b).len()));
    b.touche_bascule(VK_ESCAPE)?;
    ALT.store(false, Ordering::Relaxed);
    [0, 3].iter().for_each(|n| drop(unsafe { DestroyWindow(fenetres::h(v[*n])) }));
    b.faux.3 = base;
    faits();
    b.fenetres()
}
fn essayer_alt_tab(b: &mut Barre) -> Result<()> {
    let base = b.faux.3.take();
    let v: Vec<isize> = (0..7).map(|n| fausse_fenetre(&format!("Fenêtre {n}"), 1600, 900, true)).collect();
    let programme = || Programme { fenetres: v.clone(), ..FAUX.with(|f| f.borrow()[1].clone()) };
    b.faux.3 = Some(vec![programme()]);
    b.fenetres()?;
    b.devant = v[0];
    b.c.recentes.replace(vec![v[0], v[3], v[1]]);
    // Alt relâché avant même que la liste n'arrive : elle ne se montre pas.
    ALT.store(false, Ordering::Relaxed);
    b.basculer(false)?;
    dire(b.bascule.is_none() && b.devant == v[3], "Alt + Tab très court : la fenêtre d'avant, sans liste", format!("{} {:?}", b.devant, v));
    b.basculer(false)?;
    dire(b.devant == v[0], "encore : on revient", String::new());
    ALT.store(true, Ordering::Relaxed);
    let d = Instant::now();
    b.basculer(false)?;
    let ouverte = d.elapsed();
    let choisi = |b: &Barre| b.bascule.as_ref().map(|x| x.cartes[x.choisi].f);
    dire(choisi(b) == Some(v[3]), "la liste s'ouvre sur la fenêtre d'avant", format!("{:.1} ms", ouverte.as_secs_f32() * 1000.0));
    let Some(x) = &b.bascule else { return Ok(()) };
    let (r, k) = (x.p.a_l_ecran(), b.k);
    let e = crate::barre::en_rect(b.ecran);
    dire((r.cx() - e.cx()).abs() < 2.0 && (r.cy() - e.cy()).abs() < 2.0 && r.w < e.w && r.h < e.h, "au milieu de l'écran", format!("{r:?}"));
    dire(x.cartes.len() == 7 && x.cartes.iter().all(|c| c.r.x >= 0.0 && c.r.right() * k <= r.w && c.r.bottom() * k <= r.h), "toutes les fenêtres y tiennent", String::new());
    let (c, bout) = (x.cartes[4].clone(), x.p.s.f);
    b.basculer(false)?;
    b.basculer(true)?;
    b.basculer(true)?;
    dire(choisi(b) == Some(v[0]), "Tab avance, Maj recule", String::new());
    b.basculer(true)?;
    dire(b.bascule.as_ref().is_some_and(|x| x.choisi == 6), "et fait le tour", String::new());
    b.touche_bascule(VK_HOME)?;
    b.touche_bascule(VK_RIGHT)?;
    b.touche_bascule(VK_DOWN)?;
    let bas = b.bascule.as_ref().is_some_and(|x| x.cartes[x.choisi].r.y > x.cartes[1].r.y || x.cartes[6].r.y == x.cartes[0].r.y);
    b.touche_bascule(VK_UP)?;
    dire(bas, "les flèches", String::new());
    b.touche_bascule(VK_ESCAPE)?;
    dire(b.bascule.is_none() && b.devant == v[0] && !unsafe { IsWindow(Some(bout)) }.as_bool(), "Échap : rien ne change, et rien ne reste", String::new());
    // La souris : la croix ferme, un clic choisit.
    b.basculer(false)?;
    let ici = |b: &mut Barre, z: Rect| {
        let r = b.bascule.as_ref().map_or(Rect::default(), |x| x.p.a_l_ecran());
        b.faux.0 = Some((r.x + z.cx() * k, r.y + z.cy() * k));
    };
    faits();
    ici(b, c.croix);
    b.cliquer_bascule(false)?;
    dire(faits() == [format!("fermer {}", c.f)] && b.bascule.is_some(), "la croix ferme cette fenêtre, la liste reste", String::new());
    ici(b, c.image);
    b.cliquer_bascule(false)?;
    dire(b.bascule.is_none() && b.devant == c.f, "un clic choisit", String::new());
    b.basculer(true)?;
    ALT.store(false, Ordering::Relaxed);
    let veut = choisi(b);
    b.guetter_alt()?;
    dire(b.bascule.is_none() && Some(b.devant) == veut, "Alt relâché : c'est choisi", String::new());
    v.iter().for_each(|f| drop(unsafe { DestroyWindow(fenetres::h(*f)) }));
    b.c.recentes.replace(vec![]);
    b.faux.3 = base;
    b.fenetres()?;
    faits();
    partir(b)
}
fn essayer_le_son(b: &mut Barre) -> Result<()> {
    faits();
    cliquer(b, Cible::Son)?;
    dire(b.panneau.ouvert == Some(Detail::Son) && faits().is_empty(), "le son ouvre notre panneau, pas celui de Windows", format!("{:?}", b.panneau.ouvert));
    let p = b.panneau.p.a_l_ecran();
    let (l, h) = (p.w / b.k, p.h / b.k);
    let z = b.panneau.zones.clone();
    let tient = z.iter().all(|z| z.0.x >= 0.0 && z.0.right() <= l && z.0.bottom() <= h);
    let croise = z.iter().enumerate().any(|(i, a)| z[i + 1..].iter().any(|b| a.0.x + 0.5 < b.0.right() && b.0.x + 0.5 < a.0.right() && a.0.y + 0.5 < b.0.bottom() && b.0.y + 0.5 < a.0.bottom()));
    dire(tient && !croise && z.len() == 12, "tout y tient, rien ne se couvre", format!("{} commandes, {l:.0} sur {h:.0}", z.len()));
    let r = zone(b, |a| *a == Action::GlisserSon(None)).unwrap_or_default();
    b.faux.0 = Some((p.x + (r.x + r.w * 0.2) * b.k, p.y + r.cy() * b.k));
    b.appuyer_panneau()?;
    b.faux.0 = Some((p.x + (r.x + r.w * 0.8) * b.k, p.y + r.cy() * b.k));
    b.souris_panneau(false)?;
    b.relacher_panneau()?;
    let f = faits();
    dire(f.last().is_some_and(|f| f == "son Volume(0.8)") && b.panneau.son.volume == Some((0.8, false)), "la réglette du volume suit la souris", format!("{f:?}"));
    for (a, veut) in [(Action::CouperSon(None), "son Couper"), (Action::Sortie(1), "son Sortie(\"2\")"), (Action::CouperSon(Some(0)), "son CouperVoix(\"c:\\\\windows\\\\explorer.exe\")")] {
        let r = zone(b, |x| *x == a).unwrap_or_default();
        cliquer_panneau(b, r)?;
        let f = faits();
        dire(f == [veut], "couper, changer de sortie, couper un programme", format!("{f:?}"));
    }
    dire(b.panneau.son.sorties[1].choisie && b.panneau.son.voix[0].muette && b.panneau.son.volume == Some((0.8, true)), "et tout se montre aussitôt", format!("{:?}", b.panneau.son.volume));
    let r = zone(b, |a| *a == Action::GlisserSon(Some(1))).unwrap_or_default();
    b.faux.0 = Some((p.x + r.cx() * b.k, p.y + r.cy() * b.k));
    b.souris_panneau(false)?;
    b.molette_panneau(2)?;
    dire(b.panneau.son.voix[1].volume == 0.54 && !b.panneau.son.voix[1].muette, "la molette règle le programme sous la souris", format!("{:?}", faits()));
    let r = b.panneau.zones.iter().find(|z| matches!(z.1, Action::Aller(_))).map(|z| z.0).unwrap_or_default();
    cliquer_panneau(b, r)?;
    dire(faits() == ["touche 41"] && b.panneau.ouvert.is_none(), "les réglages rapides de Windows restent à un clic", String::new());
    viser_cible(b, Cible::Son)?;
    b.clic_milieu()?;
    dire(faits() == ["muet"], "un clic du milieu sur le son le coupe", String::new());
    Ok(())
}
/// Une fenêtre de cette classe, qui n'est à personne.
fn d_une_classe(nom: PCWSTR, ex: WINDOW_EX_STYLE, style: WINDOW_STYLE, r: RECT) -> isize {
    unsafe {
        let module = GetModuleHandleW(None).map(|m| m.into()).ok();
        let c = WNDCLASSW { lpfnWndProc: Some(DefWindowProcW_), hInstance: module.unwrap_or_default(), lpszClassName: nom, ..Default::default() };
        RegisterClassW(&c);
        CreateWindowExW(ex, nom, w!("essai"), style, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, module, None).map_or(0, |f| f.0 as isize)
    }
}
#[allow(non_snake_case)]
extern "system" fn DefWindowProcW_(f: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(f, m, w, l) }
}
fn detruire(f: isize) {
    let _ = unsafe { DestroyWindow(fenetres::h(f)) };
}
/// Un jeu est là : ce qui ne le cache pas ne ramène pas la barre par-dessus lui.
fn essayer_le_plein_ecran(b: &mut Barre, ordinaire: isize) -> Result<()> {
    let r = b.ecran;
    let mut dehors = |f: isize| -> Result<bool> {
        b.faux.1 = Some(f);
        b.fenetres()?;
        Ok(b.cachee)
    };
    let tab = d_une_classe(w!("XamlExplorerHostIslandWindow"), WS_EX_TOPMOST, WS_POPUP | WS_VISIBLE, r);
    let (un, zero) = (dehors(tab)?, dehors(0)?);
    dire(un && zero, "pendant Alt + Tab, ou sans fenêtre devant, elle ne passe pas sur le jeu", format!("{un} et {zero}"));
    detruire(tab);
    let menu = d_une_classe(w!("OptiMonor.Menu"), WS_EX_TOPMOST, WS_POPUP | WS_VISIBLE, RECT { left: r.left + 300, top: r.top + 300, right: r.left + 600, bottom: r.top + 500 });
    dire(dehors(menu)?, "un menu du jeu lui-même non plus", String::new());
    detruire(menu);
    let vraie = dehors(ordinaire)?;
    dire(!vraie, "une fenêtre ordinaire passe devant : elle revient", String::new());
    dire(dehors(JEU.get())?, "le jeu reprend l'écran : elle s'efface encore", String::new());
    let grande = d_une_classe(w!("OptiMonor.Grande"), WINDOW_EX_STYLE(0), WS_POPUP | WS_THICKFRAME | WS_MAXIMIZE | WS_VISIBLE, r);
    let calque = d_une_classe(w!("OptiMonor.Calque"), WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST, WS_POPUP | WS_VISIBLE, r);
    let (g, c) = (fenetres::plein_ecran(fenetres::h(grande), r), fenetres::plein_ecran(fenetres::h(calque), r));
    dire(!g && !c, "une fenêtre agrandie sans titre, ou un calque posé sur l'écran, n'est pas un plein écran", format!("{g} et {c}"));
    detruire(grande);
    detruire(calque);
    Ok(())
}
/// Ce que Windows dit quand les écrans s'éteignent (0) ou se rallument (1).
fn allumer(b: &Barre, oui: u8) {
    let f = b.s.f.0 as isize;
    // Windows refuse de déposer ce message : il s'envoie, d'un autre fil pour arriver entre deux étapes.
    std::thread::spawn(move || {
        let s = POWERBROADCAST_SETTING { PowerSetting: ECRANS_ALLUMES, DataLength: 1, Data: [oui] };
        unsafe { SendMessageW(HWND(f as _), WM_POWERBROADCAST, Some(WPARAM(PBT_POWERSETTINGCHANGE as usize)), Some(LPARAM(&s as *const _ as isize))) };
    });
}
/// Windows + D lève le bureau par-dessus tout, ou cache la barre avec le reste.
fn essayer_le_bureau(b: &mut Barre, ordinaire: isize) -> Result<()> {
    let bureau = d_une_classe(w!("WorkerW"), WS_EX_TOPMOST | WS_EX_TOOLWINDOW, WS_POPUP, b.ecran);
    unsafe {
        let _ = SetWindowPos(fenetres::h(bureau), Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
    let sous_lui = b.s.perdue();
    b.faux.1 = Some(bureau);
    b.fenetres()?;
    dire(sous_lui && !b.s.perdue(), "Windows + D lève le bureau : la barre repasse devant", format!("dessous {sous_lui}"));
    let _ = unsafe { (ShowWindow(b.s.f, SW_HIDE), ShowWindow(b.s.saisie, SW_HIDE)) };
    b.fenetres()?;
    dire(b.s.visible() && !b.s.perdue(), "cachée par un autre programme, elle revient", String::new());
    detruire(bureau);
    b.faux.1 = Some(ordinaire);
    b.fenetres()
}

/// À la place de la barre de Windows (`--remplace`) : seulement avec une fausse barre, sur un bureau à part (voir `examples/faux-bureau.rs`).
/// La suite, ce que reçoivent la fausse barre et le faux programme, se lit dans leur journal.
pub fn remplace(v: &mut [Barre]) -> Result<()> {
    let n = PAS.replace(PAS.get() + 1);
    let (combien, ecrans) = (v.len(), barre::ecrans().len());
    let base_ = FAUX.with(|f| f.borrow()[3].fenetres[0]);
    let seconde = v.get(1).map(|b| (b.programmes.len(), b.s.visible(), b.moniteur, b.prise.place.is_some()));
    let b = &mut v[0];
    let toutes_vides = || !explorateur::barres().is_empty() && explorateur::barres().iter().all(|f| explorateur::vide(*f));
    let entieres = || !explorateur::barres().is_empty() && explorateur::barres().iter().all(|f| !explorateur::vide(*f));
    match n {
        0 => {
            dire(entieres() && !remplacer::actif() && !b.reglages.oui(Champ::Remplacer), "au départ, la barre de Windows est là et rien n'est demandé", format!("{} barres", explorateur::barres().len()));
            dire(b.coin.1 as f32 + b.dim.1 < b.ecran.bottom as f32 + 20.0 * b.k && b.prise.place.is_none(), "la nôtre se pose à côté, sans prendre de place", format!("{:?}", b.coin));
            // Ce scénario suit la place demandée à Windows, et la cloche.
            b.reglages.mettre(Champ::Fenetres, crate::barre::ARRETEES);
            b.reglages.mettre(Champ::Cloche, 1);
            b.appliquer(true)?;
            b.ouvrir(Detail::Reglages)?;
            b.agir(Action::Onglet(panneau::ECRANS))?;
            // Comme le secours quand un autre programme a déjà Ctrl + Alt + Maj + B.
            let _ = unsafe { PostMessageW(Some(b.s.f), crate::M_SECOURS, WPARAM(crate::secours::RACCOURCI_PRIS), LPARAM(0)) };
        }
        1 => {
            dire(b.panneau.raccourci_pris, "un raccourci déjà pris se dit dans le panneau", String::new());
            photo(b, "r-raccourci-pris", (0.5, 1.0));
            b.panneau.raccourci_pris = false;
            b.replacer_panneau()?;
        }
        2 => {
            if !b.panneau.demande {
                photo(b, "r-ecrans", (0.5, 1.0));
                let z = zone(b, |a| *a == Action::Regler(Champ::Remplacer, 1)).unwrap_or_default();
                cliquer_panneau(b, z)?;
                // La question se lit au passage suivant, une fois dessinée.
                if b.panneau.demande {
                    PAS.set(n);
                    return Ok(());
                }
            }
            dire(b.panneau.demande && !remplacer::actif() && !b.reglages.oui(Champ::Remplacer), "avant de remplacer, le panneau dit ce qui change", String::new());
            photo(b, "r-demande", (0.5, 1.0));
            let z = zone(b, |a| *a == Action::Repondre(Some(false))).unwrap_or_default();
            cliquer_panneau(b, z)?;
        }
        3 if depart_panneau::demande() => {
            photo(b, "s-depart", (0.5, 1.0));
            let z = zone(b, |a| *a == Action::Depart(Geste::Annuler)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(!depart_panneau::demande() && !depart_panneau::est_allume(), "« Annuler » ne change rien", String::new());
            b.fermer_panneau()?;
            if b.avis.len() < 3 {
                // Une machine sans les icônes témoins : directement à la place prise en haut, puis aux tailles.
                b.reglages.mettre(Champ::Haut, 1);
                b.appliquer(true)?;
                PAS.set(8);
                return Ok(());
            }
            cliquer(b, Cible::Avis(0))?;
        }
        3 => {
            dire(remplacer::actif() && toutes_vides(), "un clic sur l'interrupteur : celle de Windows ne se voit plus, sur aucun écran", format!("{} barres", explorateur::barres().len()));
            dire(garde(b, Champ::Remplacer) == 1 && garde(b, Champ::Tous) == (ecrans > 1) as i32, "le choix est gardé, avec une barre par écran s'il y en avait une", format!("Tous={}", garde(b, Champ::Tous)));
            dire(combien == ecrans, "autant de barres que d'écrans", format!("{combien} pour {ecrans}"));
            dire(b.prise.place.is_some_and(|r| r.bottom <= b.ecran.bottom && r.top < r.bottom), "la place qui manque est demandée à Windows", format!("{:?}", b.prise.place));
            let m = b.ilot(Genre::Mode).place;
            let p = b.ilot(Genre::Programmes).place;
            let bas = b.ecran.bottom as f32 - 1.0;
            let (sur, entre) = (sous((b.coin.0 as f32 + m.cx(), bas)), sous((b.coin.0 as f32 + p.right() + 60.0 * b.k, bas)));
            dire(sur == b.s.saisie.0 as isize && entre != sur, "jetée au bord de l'écran, la souris trouve l'îlot ; entre deux, rien ne la retient", format!("{} et {}", fenetres::nom_classe(sur), fenetres::nom_classe(entre)));
            dire(b.avis.len() == 3 && b.caches.is_empty(), "les icônes des programmes arrivent", format!("{:?}", b.avis.iter().map(|a| &a.texte).collect::<Vec<_>>()));
            dire(b.avis.iter().all(|a| a.image.is_some()), "avec leur image", String::new());
            dire(b.suivi_avis.en_pause(), "la lecture de la barre cachée s'arrête", String::new());
            photo(b, "s-remplace", (0.5, 1.0));
            // Ouvrir Windows sans l'Explorateur : proposé une fois la place tenue, expliqué avant d'être allumé.
            let z = zone(b, |a| *a == Action::Depart(Geste::Demander)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(depart_panneau::demande() && zone(b, |a| *a == Action::Depart(Geste::Allumer)).is_some(), "ouvrir Windows sans l'Explorateur dit d'abord le risque", String::new());
            PAS.set(n);
            return Ok(());
        }
        4 => {
            // Le second clic rapproché en est un double.
            viser_cible(b, Cible::Avis(1))?;
            b.suivi_avis.cliquer(&b.avis[1], Clic::Droit, POINT { x: 111, y: 222 });
            b.clic_milieu()?;
            let mut l: Vec<Avis> = b.avis.clone();
            l[0].rangee = true;
            l[2].rangee = true;
            b.ranger_avis(&l)?;
            dire(b.avis.len() == 1 && b.caches.len() == 2 && b.places_avis.iter().any(|p| p.2 == Cible::Caches), "celles que Windows range passent derrière la flèche", format!("{} et {}", b.avis.len(), b.caches.len()));
            cliquer(b, Cible::Caches)?;
            dire(b.panneau.ouvert == Some(Detail::Caches) && b.panneau.zones.len() == 2, "la flèche les montre", format!("{:?}", b.panneau.ouvert));
        }
        5 => {
            photo(b, "t-caches", (0.5, 1.0));
            let z = zone(b, |a| *a == Action::Avis(1)).unwrap_or_default();
            cliquer_panneau(b, z)?;
            dire(b.panneau.ouvert.is_none(), "un clic y répond et referme", String::new());
            faits();
            let h = b.place_de(Cible::Ilot(Genre::Heure));
            b.faux.0 = Some((h.right() - 12.0 * b.k, h.cy()));
            b.appuyer()?;
            b.relacher()?;
            dire(faits() == ["touche 4e"], "la cloche ouvre les notifications de Windows", String::new());
            for (quoi, veut) in [(1, "touche 44"), (2, "muet"), (3, "taskmgr.exe"), (0, "")] {
                b.reglages.mettre(Champ::Milieu, quoi);
                viser_cible(b, Cible::Ilot(Genre::Mode))?;
                b.clic_milieu()?;
                let f = faits().join(",");
                dire(f == veut, "clic du milieu au choix", f);
            }
            for g in [Genre::Programmes, Genre::Musique, Genre::Systeme, Genre::Avis, Genre::Heure] {
                (0..1 + g as u8).for_each(|_| b.reglages.teinter(g, barre::COULEURS.len() as u8));
            }
            b.installer()?;
        }
        6 => {
            photo(b, "u-couleurs", (0.0, 1.0));
            Genre::TOUS.iter().for_each(|g| while b.reglages.pose(*g).couleur != 0 { b.reglages.teinter(*g, barre::COULEURS.len() as u8) });
            b.reglages.mettre(Champ::Siennes, 1);
            b.appliquer(true)?;
        }
        7 => {
            b.fenetres()?;
            let sur_le_premier = b.programmes.len();
            dire(sur_le_premier + seconde.map_or(0, |s| s.0) == if ecrans > 1 { 5 } else { b.programmes.len() }, "chaque écran montre ses fenêtres", format!("{sur_le_premier} et {seconde:?}"));
            dire(seconde.is_none_or(|s| s.1 && s.2 != b.moniteur && s.3), "la seconde barre est sur l'autre écran, avec sa place", format!("{seconde:?}"));
            b.reglages.mettre(Champ::Haut, 1);
            b.appliquer(true)?;
        }
        8 => {
            dire(b.coin.1 <= b.ecran.top && b.prise.place.is_some_and(|r| r.top == b.ecran.top), "en haut, la place est prise en haut", format!("{:?}", b.prise.place));
            b.reglages.mettre(Champ::Haut, 0);
            b.appliquer(true)?;
        }
        9 => {
            dire(toutes_vides() && b.prise.place.is_some_and(|r| r.top > b.ecran.top), "et revient en bas", format!("{:?}", b.prise.place));
            // D'un bout à l'autre des tailles, avec la vraie place demandée à Windows à chaque fois.
            let mut temps = vec![];
            for (h, c) in [(72, 44), (32, 14), (72, 44), (48, 24)] {
                let t = Instant::now();
                b.reglages.mettre(Champ::Hauteur, h);
                b.reglages.mettre(Champ::Cote, c);
                b.appliquer(true)?;
                temps.push(t.elapsed().as_millis());
            }
            dire(temps.iter().all(|t| *t < 1500), "à sa plus grande taille, elle répond toujours", format!("{temps:?} ms, {:?}", b.prise.place));
            b.agir(Action::Regler(Champ::Remplacer, 0))?;
        }
        10 => {}
        11 if ecrans > 1 && JEU.get() == 0 => {
            // Rendue ; une barre par écran, et un faux jeu sur le premier.
            let r = b.ecran;
            let f = unsafe { CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), w!("faux jeu"), WS_POPUP | WS_VISIBLE, r.left, r.top, r.right - r.left, r.bottom - r.top, None, None, None, None)? }.0 as isize;
            JEU.set(f);
            let ailleurs = v[1].ecran;
            let autre = fausse_fenetre("Sur l'autre écran", 700, 500, false);
            let _ = unsafe { SetWindowPos(fenetres::h(autre), None, ailleurs.left + 100, ailleurs.top + 100, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) };
            let mut devant = |f: isize| -> Result<[bool; 2]> {
                for b in v.iter_mut() {
                    b.faux.1 = Some(f);
                    b.fenetres()?;
                }
                Ok([v[0].cachee, v[1].cachee])
            };
            let (un, deux, trois) = (devant(f)?, devant(autre)?, devant(base_)?);
            dire(un == [true, false], "un jeu sur un écran : seule sa barre s'efface", format!("{un:?}"));
            dire(deux == [true, false], "un clic sur l'autre écran ne la fait pas revenir par-dessus le jeu", format!("{deux:?}"));
            dire(trois == [false, false], "elle revient avec une fenêtre ordinaire sur cet écran", format!("{trois:?}"));
            let _ = devant(f)?;
            dire(v[0].suivi.rythme() == systeme::Rythme::Lent && !v[0].musique.en_pause(), "pendant ce temps, l'autre barre lit moins souvent", format!("{:?}", v[0].suivi.rythme()));
            let _ = unsafe { (DestroyWindow(fenetres::h(f)), DestroyWindow(fenetres::h(autre))) };
            for b in v.iter_mut() {
                b.faux.1 = Some(base_);
                b.fenetres()?;
            }
            PAS.set(n);
        }
        11 => {
            sans_traduction();
            dire(!remplacer::actif() && entieres() && b.prise.place.is_none(), "rendue, la barre de Windows est entière et la place libérée", String::new());
            let place = b.place_barre();
            let dessus: Vec<RECT> = crate::barre::barres_de_windows(b.ecran).into_iter().filter(|r| (r.top as f32) < place.bottom() - 1.0 && r.bottom as f32 > place.y + 1.0).collect();
            dire(dessus.is_empty(), "rendue, la nôtre n'est pas sur celle de Windows", format!("{place:?} {dessus:?}"));
            let notes = notes();
            dire(notes.is_empty(), "aucune erreur notée", notes);
            unsafe { SetTimer(Some(b.s.f), T_FIN, 10, None) };
        }
        _ => {}
    }
    Ok(())
}
