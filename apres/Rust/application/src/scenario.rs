//! L'application se met elle-même dans chaque situation, d'après un petit texte d'ordres, et note ce qu'elle voit.
//! La photo passe par Windows (PrintWindow) : la fenêtre peut rester sous les autres, rien d'autre n'est photographié.
use crate::app::*;
use crate::themes::FICHES;
use crate::donnees::Mode;
use crate::elements::Role;
use crate::etat::*;
use crate::fenetre::avec;
use smooth_compose::painter::Align;
use smooth_shapes::{rect, Rect};
use std::cell::RefCell;
use std::fmt::Write;
use std::path::PathBuf;
use std::time::Instant;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS};
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const MINUTERIE: usize = 30;
struct Jeu {
    ordres: Vec<String>,
    sortie: PathBuf,
    note: String,
}
thread_local! { static JEU: RefCell<Option<Jeu>> = const { RefCell::new(None) }; }

pub fn preparer(f: HWND, args: &[String]) {
    let Some(p) = args.iter().position(|a| a == "--scenario").and_then(|i| args.get(i + 1)).map(PathBuf::from) else { return };
    let ordres = std::fs::read_to_string(&p).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')).rev().map(String::from).collect();
    JEU.with(|j| *j.borrow_mut() = Some(Jeu { ordres, sortie: p.parent().unwrap().to_path_buf(), note: String::new() }));
    unsafe {
        // Les fichiers ne sont relus que sur ordre : l'état simulé reste en place.
        let _ = KillTimer(Some(f), T_FICHIERS);
        SetTimer(Some(f), MINUTERIE, 900, None);
    }
}
fn noter(s: &str) {
    JEU.with(|j| {
        if let Some(j) = j.borrow_mut().as_mut() {
            let _ = writeln!(j.note, "{s}");
        }
    });
}
fn fichier(nom: &str) -> PathBuf {
    JEU.with(|j| j.borrow().as_ref().map(|j| j.sortie.join(nom)).unwrap_or_default())
}

thread_local! { static DEBUT: std::cell::Cell<Option<std::time::Instant>> = const { std::cell::Cell::new(None) }; }
/// Le temps que la fenêtre passe sans pouvoir répondre : tout ce qui se sent est noté.
pub fn debut() {
    DEBUT.set(Some(std::time::Instant::now()));
}
pub fn duree(quoi: &str) {
    if let Some(ms) = DEBUT.take().map(|d| d.elapsed().as_secs_f32() * 1000.0).filter(|ms| *ms > 2.0) {
        noter(&format!("   occupée {ms:.1} ms : {quoi}"));
    }
}

pub fn etape(f: HWND) {
    let Some(ordre) = JEU.with(|j| j.borrow_mut().as_mut().and_then(|j| j.ordres.pop())) else {
        let (note, ou) = JEU.with(|j| j.borrow_mut().take()).map(|j| (j.note, j.sortie.join("notes.txt"))).unwrap_or_default();
        let _ = std::fs::write(ou, note);
        let _ = unsafe { DestroyWindow(f) };
        return;
    };
    let (mot, reste) = ordre.split_once(' ').unwrap_or((&ordre, ""));
    let mut delai = 60;
    let r = match mot {
        "attendre" => {
            delai = reste.parse().unwrap_or(500);
            Ok(())
        }
        // Comme un clic sur la fenêtre après un moment ailleurs.
        "revenir" => {
            noter("retour dans la fenêtre");
            let d = std::time::Instant::now();
            let r = avec(|a| {
                a.oublier_lecture();
                a.revenir(true)
            });
            noter(&format!("   retour : {:.1} ms", d.elapsed().as_secs_f32() * 1000.0));
            r.unwrap_or(Ok(()))
        }
        "photo" => {
            photo(f, reste);
            Ok(())
        }
        "taille" => {
            delai = 300;
            let (l, h) = reste.split_once('x').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).unwrap_or((1180, 900));
            unsafe { SetWindowPos(f, None, 0, 0, l, h, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) }
        }
        "place" => {
            delai = 300;
            let (x, y) = reste.split_once(',').and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?))).unwrap_or((0, 0));
            unsafe { SetWindowPos(f, None, x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE) }
        }
        // La vraie demande de Windows : si rien ne retient la fenêtre, le scénario s'arrête là.
        "fermer" => {
            delai = 300;
            unsafe { SendMessageW(f, WM_CLOSE, None, None) };
            Ok(())
        }
        // Pour de vrai, comme depuis la barre des tâches. Le temps noté : jusqu'à ce que la fenêtre soit prête.
        "reduire" | "remontrer" => {
            delai = 300;
            let d = std::time::Instant::now();
            let _ = unsafe { ShowWindow(f, if mot == "reduire" { SW_MINIMIZE } else { SW_RESTORE }) };
            noter(&format!("   {mot} : {:.1} ms", d.elapsed().as_secs_f32() * 1000.0));
            Ok(())
        }
        _ => {
            delai = 320;
            avec(|a| jouer(a, mot, reste)).unwrap_or(Ok(()))
        }
    };
    if let Err(e) = r {
        noter(&format!("ERREUR {ordre} : {e}"));
    }
    // Noté au fur et à mesure : si l'application s'arrête en route, on sait où.
    JEU.with(|j| {
        if let Some(j) = j.borrow().as_ref() {
            let _ = std::fs::write(j.sortie.join("notes.txt"), format!("{}(après {ordre})\n", j.note));
        }
    });
    unsafe { SetTimer(Some(f), MINUTERIE, delai, None) };
}

/// Le milieu d'une zone, dans la fenêtre.
fn chercher(a: &mut App, nom: &str) -> Option<(f32, f32)> {
    for q in [Quoi::Liste, Quoi::Dedans, Quoi::Volet, Quoi::Pied, Quoi::Page, Quoi::Menu, Quoi::Bandeau] {
        if (q == Quoi::Volet && a.ouvert.is_none()) || !a.vue(q).visible {
            continue;
        }
        // Un menu porte aussi son choix : « Nom : choix ».
        let debut = if crate::langue::anglais() { format!("{nom}: ") } else { format!("{nom} : ") };
        // Une feuille porte son nombre de lignes : « Nom 12 ».
        let feuille = |z: &crate::elements::Zone| z.nom.strip_prefix(nom).and_then(|r| r.strip_prefix(' ')).is_some_and(|r| r.parse::<u32>().is_ok());
        let est = |z: &crate::elements::Zone| z.nom == nom || feuille(z) || (z.role == Role::Choix && z.nom.starts_with(&debut)) || (z.role == Role::Case && z.nom.strip_prefix(nom).is_some_and(|r| r.starts_with(", ")));
        if let Some(r) = a.vue(q).dessin.zones.iter().find(|z| est(z)).map(|z| z.r).filter(|_| matches!(q, Quoi::Page | Quoi::Dedans)) {
            let _ = a.amener_dans(q, r);
        }
        let v = a.vue(q);
        if let Some(z) = v.dessin.zones.iter().find(|z| est(z)) {
            let r = v.rect_ecran(z.r);
            return Some(((r.left + r.right) as f32 / 2.0, (r.top + r.bottom) as f32 / 2.0));
        }
    }
    None
}
fn jouer(a: &mut App, mot: &str, reste: &str) -> Result<()> {
    match mot {
        "aller" => {
            let p = [Page::Recherche].into_iter().chain(MENU.iter().flatten().map(|m| m.0)).find(|p| format!("{p:?}") == reste).unwrap_or(Page::Accueil);
            a.aller(p)
        }
        "regler" | "glisser" => {
            // Un curseur : son nom, puis où le lâcher, de 0 à 1. « glisser » : le bouton reste appuyé.
            let (nom, part) = reste.rsplit_once(' ').unwrap_or((reste, "0"));
            let z = TOUTES.iter().find_map(|q| a.vue(*q).dessin.zones.iter().find(|z| z.nom == nom && matches!(z.action, Action::Curseur(_) | Action::TailleLogos)).map(|z| z.action.clone()));
            match z {
                Some(z) => a.regler(&z, part.parse().unwrap_or(0.0), mot == "regler"),
                None => {
                    noter(&format!("INTROUVABLE {reste}"));
                    Ok(())
                }
            }
        }
        "clic" | "survol" | "clic_droit" => match chercher(a, reste) {
            Some((x, y)) => {
                a.souris(x, y)?;
                match mot {
                    "clic" => {
                        a.appuyer()?;
                        a.relacher()?;
                    }
                    "clic_droit" => a.bouton_droit(false)?,
                    _ => {}
                }
                Ok(())
            }
            None => {
                noter(&format!("INTROUVABLE {reste}"));
                Ok(())
            }
        },
        "aide" => a.minuterie(T_AIDE),
        "sortir" => a.sortir(),
        "texte" => a.inserer(reste),
        "touche" => {
            let (ctrl, alt, maj) = (reste.contains("Ctrl"), reste.contains("Alt"), reste.contains("Maj"));
            let v = match reste.rsplit('+').next().unwrap_or("") {
                "Tab" => VK_TAB,
                "Entree" => VK_RETURN,
                "Espace" => VK_SPACE,
                "Echap" => VK_ESCAPE,
                "Gauche" => VK_LEFT,
                "Droite" => VK_RIGHT,
                "Bas" => VK_DOWN,
                "Haut" => VK_UP,
                "Effacer" => VK_BACK,
                "Fin" => VK_END,
                "Debut" => VK_HOME,
                "PageBas" => VK_NEXT,
                x => VIRTUAL_KEY(x.bytes().next().unwrap_or(0) as u16),
            };
            let servi = a.touche(v, ctrl, maj, alt)?;
            noter(&format!("touche {reste} : {servi}, page {:?}, focus {:?}", a.e.page, a.focus.and_then(|(q, n)| a.vue(q).dessin.zones.get(n)).map(|z| z.nom.clone())));
            Ok(())
        }
        "molette" => a.molette(reste.parse().unwrap_or(-3.0)),
        "defiler" => a.defiler(reste.parse::<f32>().unwrap_or(f32::MAX) * a.k, false),
        "theme" => a.agir(Action::Theme(if reste == "Clair" { ChoixTheme::Clair } else { ChoixTheme::Sombre }), Rect::default()),
        "fond" => a.agir(Action::Fond(FICHES.iter().map(|x| x.ambiance).find(|x| format!("{x:?}") == reste).unwrap_or_default()), Rect::default()),
        "verre" => {
            a.e.prefs.verre = reste.parse().unwrap_or(20);
            a.cuire();
            a.refaire()
        }
        "jeu" => {
            // L'état du mode Jeu, en mémoire seulement : comme la photo de référence de la 1.11.3.
            a.e.situation.en_jeu = true;
            a.e.situation.services = 38;
            a.e.situation.applis = 4;
            a.refaire()
        }
        "souris" => {
            use crate::souris::{Modele, Souris, ZoneDpi};
            let z = |min, max, pas| ZoneDpi { min, max, pas };
            let s = Modele { id: "x".into(), prefixe: String::new(), nom: "PRO X2 SUPERSTRIKE".into(), sans_fil: reste != "Filaire", branchee: reste == "Branchee", integree: reste == "Integree", directe: reste == "Directe", frequence: 1000, frequences: vec![125, 250, 500, 1000, 2000, 4000, 8000], dpi: if reste == "SansDpi" { 0 } else { 1200 }, zones: vec![z(100, 200, 1), z(202, 500, 2), z(505, 1000, 5), z(1010, 10000, 10), z(10050, 44000, 50)] };
            a.e.souris = match reste {
                "Ferme" => Souris::Ferme,
                "SansGHub" => Souris::SansGHub,
                "Absente" => Souris::Absente,
                "Aucune" => Souris::Aucune,
                "Muette" => Souris::Muette("G HUB ne répond pas.".into()),
                _ => Souris::Prete(s),
            };
            a.refaire()
        }
        "voir" => {
            let id = [Mode::Bureau, Mode::Jeu].into_iter().flat_map(|m| a.e.profils.du_mode(m)).find(|p| p.1 == reste).map(|p| p.0).unwrap_or_default();
            a.agir(Action::VoirProfil(id), Rect::default())
        }
        "resolution" => {
            // Le menu d'un écran, puis une de ses lignes.
            let (n, cle) = reste.split_once(' ').unwrap_or(("0", ""));
            let id = a.e.ecrans.get(n.parse::<usize>().unwrap_or(0)).map(|e| e.id.clone()).unwrap_or_default();
            a.agir(Action::Choisir(crate::choix::Partie::Resolution, id, Some(crate::choix::Valeur::Taille(cle.into()))), Rect::default())
        }
        "habituelle" => {
            if let Some(e) = a.e.ecrans.iter().find(|e| e.principal) {
                a.e.habituelles.insert(e.id.clone(), reste.parse().unwrap_or(60));
            }
            a.refaire()
        }
        "essai" => {
            // L'essai d'une fréquence sur l'écran principal, sans rien demander à personne.
            use crate::affichage::{format_mode, Demande};
            let (hz, s) = reste.split_once(' ').unwrap_or(("120", "12"));
            let hz: u32 = hz.parse().unwrap_or(120);
            if let Some(e) = a.e.ecrans.iter().find(|e| e.principal) {
                let d = |hz| Demande { sortie: e.sortie.clone(), taille: None, hz, garder: false };
                a.e.essai = Some(crate::choix::Essai { id: e.id.clone(), titre: e.titre.clone(), avant: format_mode("", e.frequence), apres: format_mode("", hz), ancienne: d(e.frequence), nouvelle: d(hz), lignes: vec![], secondes: s.parse().unwrap_or(12) });
            }
            a.refaire()
        }
        "secondes" => {
            // L'essai d'un écran en est à ce nombre de secondes.
            if let Some(x) = &mut a.e.essai {
                x.secondes = reste.parse().unwrap_or(1);
            }
            a.refaire()
        }
        "fermeture" => {
            let r = a.fermeture()?;
            noter(&format!("fermeture : {r}"));
            Ok(())
        }
        "en_ce_moment" => {
            let e: Vec<String> = a.e.ecrans.iter().map(|e| format!("{} {} {} Hz hdr {} habituelle {:?}", e.titre, e.ici(), e.frequence, e.hdr, a.e.habituelle(&e.id))).collect();
            noter(&format!("souris {:?} ; {} ; occupé {} ; essai {:?}", a.e.souris.modele().map(|s| (s.frequence, s.dpi)), e.join(", "), a.e.occupe, a.e.essai.as_ref().map(|x| (&x.apres, x.secondes))));
            Ok(())
        }
        "relire" => a.minuterie(T_FICHIERS),
        "endormir" => a.veiller(),
        // Comme un choix dans le menu de l'icône, près de l'horloge.
        "icone" => {
            if let Some(d) = &a.e.dossier {
                let _ = d.ecrire("raccourci.json", &serde_json::json!({ "Action": reste }));
            }
            a.minuterie(crate::app::T_AUTO)
        }
        "reveiller" => a.reveiller(),
        "rig" => {
            a.e.rig_connu = true;
            a.refaire()
        }
        "autres" => {
            a.e.autres = vec![crate::batteries::Autre::faux(reste == "ouvert")];
            a.refaire()
        }
        "partout" => {
            a.e.partout = reste == "oui";
            a.refaire()
        }
        "faire" => {
            // L'onglet, ce qu'on lui demande, et avec quoi.
            let mut m = reste.splitn(3, ' ');
            let (p, quoi, v) = (m.next().unwrap_or(""), m.next().unwrap_or(""), m.next().unwrap_or("null"));
            let p = MENU.iter().flatten().map(|m| m.0).find(|x| format!("{x:?}") == p).unwrap_or(Page::Accueil);
            a.agir(Action::Faire(p, quoi.replace('_', " "), serde_json::from_str(v).unwrap_or_else(|_| serde_json::json!(v))), Rect::default())
        }
        "champ" => {
            // Écrit dans un champ, par ce qu'il montre quand il est vide.
            let champ = TOUTES.iter().find_map(|q| a.vue(*q).dessin.zones.iter().position(|z| z.role == Role::Champ && z.nom == reste).map(|n| (*q, n)));
            if let Some((q, n)) = champ { a.activer(q, n) } else { noter(&format!("INTROUVABLE {reste}")); Ok(()) }
        }
        "minuterie" => a.minuterie(reste.parse().unwrap_or(T_ONGLETS)),
        "message" => {
            noter(&format!("message : {}", a.texte_message));
            Ok(())
        }
        "dire" => a.dire(reste),
        "textes" => {
            let mut s = String::new();
            for v in [&a.menu, &a.page, &a.pied, &a.volet, &a.dedans, &a.liste].into_iter().filter(|v| v.visible) {
                v.dessin.textes().iter().for_each(|t| s += &format!("{t}\n"));
                s += "----\n";
            }
            let _ = std::fs::write(fichier(&format!("{reste}.txt")), s);
            Ok(())
        }
        "zones" => {
            for q in TOUTES {
                for z in a.vue(q).dessin.zones.iter().filter(|_| a.vue(q).visible) {
                    noter(&format!("{q:?} {:?} « {} »{}{}", z.role, z.nom, if z.actif { "" } else { " inactif" }, if z.etat { " choisi" } else { "" }));
                }
            }
            Ok(())
        }
        "bouton" => {
            // Tous les rôles ont un nom : rien n'est muet pour un lecteur d'écran.
            let muets = TOUTES.iter().flat_map(|q| a.vue(*q).dessin.zones.iter()).filter(|z| z.nom.trim().is_empty() && z.role != Role::Champ).count();
            noter(&format!("sans nom : {muets}"));
            Ok(())
        }
        "mode" => a.agir(Action::Passer(if reste == "Jeu" { Mode::Jeu } else { Mode::Bureau }), Rect::default()),
        "chrono" => {
            for (nom, f) in [("refaire", App::refaire as fn(&mut App) -> Result<()>), ("eclairer", App::eclairer)] {
                let t = Instant::now();
                for _ in 0..20 {
                    a.verre.serie += 1; // comme si la fenêtre bougeait
                    f(a)?;
                }
                noter(&format!("{reste} {nom} : {:.2} ms", t.elapsed().as_secs_f64() * 50.0));
            }
            Ok(())
        }
        // Combien de rectangles sur la carte, sans leurs noms.
        "cases" => {
            let n = a.page.dessin.zones.iter().filter(|z| z.role == Role::Case).count();
            noter(&format!("{reste} : {n} rectangles"));
            Ok(())
        }
        "contrastes" => {
            contrastes(a, reste);
            Ok(())
        }
        "effets" => {
            let v = crate::donnees::NOTES.lock().map(|n| n.clone()).unwrap_or_default();
            noter(&format!("effets : {v:#?}"));
            Ok(())
        }
        "manquants" => {
            let v = crate::langue::MANQUANTS.lock().map(|n| n.clone()).unwrap_or_default();
            noter(&format!("sans traduction : {v:#?}"));
            Ok(())
        }
        "noter" => {
            noter(reste);
            Ok(())
        }
        _ => {
            noter(&format!("ORDRE INCONNU {mot}"));
            Ok(())
        }
    }
}

/// Sous chaque texte et chaque icône, ce qu'on voit vraiment : le fond, le verre, puis tout ce qui a été peint avant. Note ce qui se lirait mal.
fn contrastes(a: &App, nom: &str) {
    use crate::elements::{Cmd, Genre};
    use smooth_shapes::color::Color;
    use verre::optique::clarte;
    use verre::bvr;
    let mele = |f: [f32; 3], c: Color| {
        let v = bvr(c);
        [0, 1, 2].map(|i| f[i] + (v[i] - f[i]) * c.a)
    };
    let (k, t) = (a.k, a.e.t);
    let givre = |x: f32, y: f32| {
        let i = &a.verre.image;
        let (gx, gy) = (((x / a.verre.agrandi.0) as usize).min(i.l - 1), ((y / a.verre.agrandi.1) as usize).min(i.h - 1));
        let p = i.px[gy * i.l + gx];
        [p[0] as f32, p[1] as f32, p[2] as f32]
    };
    let (mut vus, mut pire, mut mauvais) = (0, (99.0f32, String::new()), std::collections::BTreeMap::<String, f32>::new());
    for v in [&a.menu, &a.page, &a.pied, &a.volet, &a.dedans, &a.liste].into_iter().filter(|v| v.visible && v.place.w > 1.0) {
        let d = &v.dessin;
        // Une ombre a la forme des lettres : elle est peinte à part, et on lit sa force contre le trait le plus proche.
        let ombre = |s: &str, r: &smooth_shapes::Rect, st: &smooth_compose::painter::TextStyle, e: f32, fois: u32| {
            let (l, h) = (r.w.ceil() as u32 + 1, r.h.ceil() as u32 + 1);
            let px = a.gfx.offscreen(l, h, 1.0, |p| p.text_shadow(s, rect(0.0, 0.0, r.w, r.h), *st, e, fois)).unwrap_or_default();
            (l as usize, h as usize, px)
        };
        let ombres: std::collections::HashMap<usize, (usize, usize, Vec<u8>)> = d.cmds.iter().enumerate().filter_map(|(n, c)| if let Cmd::Ombre(s, r, st, e, f) = c { Some((n, ombre(s, r, st, *e, *f))) } else { None }).collect();
        let fin = (d.taille.1 * k - v.place.h).max(0.0);
        let pas = (fin / 8.0).max(37.0);
        let mut defile = 0.0;
        while defile <= fin {
            // Le dessin de la page, puis chaque groupe par-dessus.
            let suites = std::iter::once((0, &d.cmds)).chain(d.groupes.iter().map(|g| (d.cmds.len(), &g.1)));
            for (dessous, suite) in suites {
                for (n, c) in suite.iter().enumerate() {
                    let (quoi, r, encres, mini) = match c {
                        // Là où il y a des lettres : la place réservée à un texte court est souvent bien plus large que lui.
                        Cmd::Texte(s, r, st) if !s.trim().is_empty() => (s.clone(), if matches!(st.align, Align::Left) { rect(r.x, r.y, r.w.min(s.chars().count() as f32 * st.size * 0.5), r.h) } else { *r }, vec![st.color], if st.size >= 18.6 || (st.size >= 24.0) { 3.0 } else { 4.5 }),
                        Cmd::Riche(v, r, _) => (v.iter().map(|x| x.0.as_str()).collect(), *r, v.iter().map(|x| x.1).collect(), 4.5),
                        Cmd::Icone(g, r, ..) if matches!(c, Cmd::Icone(..)) => (format!("icône {:x}", *g as u32), *r, vec![if let Cmd::Icone(_, _, _, c) = c { *c } else { continue }], 3.0),
                        _ => continue,
                    };
                    // Ce qui ne répond pas pour l'instant est pâle exprès.
                    if encres.iter().any(|c| c.a < 0.6) {
                        continue;
                    }
                    for (fx, fy) in [(0.02, 0.2), (0.02, 0.8), (0.25, 0.5), (0.5, 0.2), (0.5, 0.8), (0.75, 0.5), (0.98, 0.2), (0.98, 0.8)] {
                        let (x, y) = (r.x + r.w * fx, r.y + r.h * fy);
                        let (wx, wy) = (v.place.x + x * k, v.place.y + y * k - defile);
                        if !v.place.contains(wx, wy) {
                            continue;
                        }
                        let mut f = match d.panneaux.iter().rev().find(|p| p.r.contains(x, y)) {
                            Some(p) if p.genre == Genre::Volet => mele(givre(wx, wy), t.flottant.alpha(0.82 + 0.12 * a.verre.v)),
                            Some(p) => {
                                let s = if t.sombre && p.genre == Genre::Carte { 0.055 * (1.0 - (y - p.r.y) / (p.r.h * 0.6).max(60.0)).max(0.0).powi(2) } else { 0.0 };
                                mele(givre(wx, wy), Color::WHITE.alpha(s))
                            }
                            None if std::ptr::eq(v, &a.dedans) => mele(givre(wx, wy), t.flottant.alpha(0.82 + 0.12 * a.verre.v)),
                            None => a.verre.net.papier(wx, wy),
                        };
                        if let Some((p, _)) = d.pastille.filter(|p| p.0.contains(x, y)) {
                            let _ = p;
                            f = mele(f, t.pastille);
                        }
                        for (rang, c) in d.cmds[..dessous].iter().chain(&suite[..n]).enumerate() {
                            match c {
                                Cmd::Ombre(_, b, st, ..) if b.contains(x, y) => {
                                    if let Some((l, h, px)) = ombres.get(&rang).filter(|o| !o.2.is_empty()) {
                                        let (cx, cy) = ((x - b.x) as usize, (y - b.y) as usize);
                                        let force = (cy.saturating_sub(5)..(cy + 6).min(*h)).flat_map(|j| (cx.saturating_sub(5)..(cx + 6).min(*l)).map(move |i| (i, j))).map(|(i, j)| px[(j * l + i) * 4 + 3]).max().unwrap_or(0);
                                        f = mele(f, st.color.alpha(force as f32 / 255.0));
                                    }
                                }
                                Cmd::Boite(b, _, c) if b.contains(x, y) => f = mele(f, *c),
                                Cmd::Degrade(b, _, s, en_long) if b.contains(x, y) => {
                                    let p = if *en_long { (x - b.x) / b.w } else { (y - b.y) / b.h };
                                    let (c, d) = (s[0].1, s[s.len() - 1].1);
                                    f = mele(f, Color { a: c.a + (d.a - c.a) * p, r: c.r + (d.r - c.r) * p, g: c.g + (d.g - c.g) * p, b: c.b + (d.b - c.b) * p });
                                }
                                Cmd::Image(_, b, ..) if b.contains(x, y) => f = [40.0; 3],
                                _ => {}
                            }
                        }
                        for e in &encres {
                            let (p, q) = (clarte(mele(f, *e)), clarte(f));
                            let c = (p.max(q) + 0.05) / (p.min(q) + 0.05);
                            vus += 1;
                            if c / mini < pire.0 {
                                pire = (c / mini, format!("{c:.2} « {quoi} »"));
                            }
                            if c < mini {
                                let m = mauvais.entry(quoi.clone()).or_insert(99.0);
                                *m = m.min(c);
                            }
                        }
                    }
                }
            }
            defile += pas;
        }
    }
    noter(&format!("contrastes {nom} : {vus} points, le plus juste {}", pire.1));
    mauvais.iter().for_each(|(q, c)| noter(&format!("   TROP FAIBLE {c:.2} « {q} »")));
}

fn photo(f: HWND, nom: &str) {
    if !photographier(f, &fichier(&format!("{nom}.bmp"))) {
        noter(&format!("photo {nom} refusée"));
    }
}
/// L'intérieur de cette fenêtre, et rien d'autre.
pub fn photographier(f: HWND, ou: &std::path::Path) -> bool {
    let mut bien = false;
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(f, &mut r);
        let (l, h) = (r.right, r.bottom);
        let ecran = GetDC(None);
        let m = CreateCompatibleDC(Some(ecran));
        let e = BITMAPINFOHEADER { biSize: 40, biWidth: l, biHeight: h, biPlanes: 1, biBitCount: 32, ..Default::default() };
        let mut px = std::ptr::null_mut();
        if let Ok(i) = CreateDIBSection(None, &BITMAPINFO { bmiHeader: e, ..Default::default() }, DIB_RGB_COLORS, &mut px, None, 0) {
            let avant = SelectObject(m, i.into());
            // 1 : seulement l'intérieur ; 2 : ce que Windows compose vraiment.
            let ok = PrintWindow(f, m, PRINT_WINDOW_FLAGS(3));
            let _ = GdiFlush();
            let n = (l * h * 4) as usize;
            let mut o = b"BM".to_vec();
            o.extend((54 + n as u32).to_le_bytes());
            o.extend([0; 4]);
            o.extend(54u32.to_le_bytes());
            o.extend(std::slice::from_raw_parts(&e as *const _ as *const u8, 40));
            o.extend(std::slice::from_raw_parts(px as *const u8, n));
            bien = std::fs::write(ou, o).is_ok() && ok.as_bool();
            SelectObject(m, avant);
            let _ = DeleteObject(i.into());
        }
        let _ = DeleteDC(m);
        ReleaseDC(None, ecran);
    }
    bien
}
