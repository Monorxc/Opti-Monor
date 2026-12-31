//! L'encre des icônes qui ne sont pas à nous. Beaucoup de programmes dessinent la leur toute blanche, pour une barre sombre, ou toute noire :
//! sur un verre qui a changé de clarté, elle disparaît. Une icône dessinée d'une seule encre, qui ne se lirait pas, y est retournée, du clair
//! au foncé. Tout le reste n'est jamais touché : plusieurs couleurs, du noir et du blanc ensemble, un fond plein, une pochette.
use smooth_compose::Bitmap;
use std::cell::RefCell;
use std::collections::HashMap;
use std::mem::ManuallyDrop;
use std::rc::{Rc, Weak};

/// La clarté du verre où l'on écrit, d'un bout à l'autre : les verres pâles, puis les verres sombres.
const VERRES: [[f32; 2]; 2] = [[0.60, 0.95], [0.02, 0.107]];
/// En dessous, un trait ne se détache pas du verre.
const VISIBLE: f32 = 2.2;
/// La part d'une icône qui doit se détacher.
const ASSEZ: f32 = 0.35;

/// Au moins cette part de l'icône est de la même encre grise : le reste n'est que le flou de ses bords.
const UNE_ENCRE: f32 = 0.97;
/// À partir de cette part de son carré, elle a un fond, qui se voit tout seul.
const PLEIN: f32 = 0.70;

type Retournees = [Option<Option<Rc<Bitmap>>>; 2];
thread_local! {
    /// Ce qui a déjà été regardé, tant que l'image d'origine existe : l'image retournée pour un verre pâle, puis pour un verre sombre.
    /// Jamais détruit à la fermeture : la carte graphique, à qui ces images appartiennent, serait déjà rendue.
    static VUES: ManuallyDrop<RefCell<HashMap<usize, (Weak<Bitmap>, Retournees)>>> = ManuallyDrop::new(RefCell::new(HashMap::new()));
}

fn clarte(c: [f32; 3]) -> f32 {
    let l = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    0.2126 * l[2] + 0.7152 * l[1] + 0.0722 * l[0]
}
fn contraste(a: f32, b: f32) -> f32 {
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}
/// Sur le verre où cette clarté se lit le moins bien.
fn au_pire(l: f32, nuit: bool) -> f32 {
    let [bas, haut] = VERRES[nuit as usize];
    if (bas..=haut).contains(&l) { 1.0 } else { contraste(l, bas).min(contraste(l, haut)) }
}
/// Les pixels qui se voient : bleu, vert, rouge sans leur transparence, puis elle.
fn pixels(b: &Bitmap) -> impl Iterator<Item = ([f32; 3], f32)> + '_ {
    b.bgra.chunks_exact(4).filter(|p| p[3] > 24).map(|p| ([0, 1, 2].map(|i| (p[i] as f32 / p[3] as f32).min(1.0)), p[3] as f32 / 255.0))
}
/// La part de l'icône qui se détache d'un verre pâle ou sombre.
fn nette(b: &Bitmap, nuit: bool) -> f32 {
    let (tout, net) = pixels(b).fold((0.0, 0.0), |(t, n), (c, a)| (t + a, n + if au_pire(clarte(c), nuit) >= VISIBLE { a } else { 0.0 }));
    if tout == 0.0 { 1.0 } else { net / tout }
}
/// Un simple dessin d'une seule encre, blanche, grise ou noire, sans fond.
fn une_encre(b: &Bitmap) -> bool {
    let (tout, somme) = pixels(b).fold((0.0f32, 0.0), |(t, s), (c, a)| (t + a, s + a * (c[0] + c[1] + c[2]) / 3.0));
    if tout == 0.0 || tout > PLEIN * (b.w * b.h) as f32 {
        return false;
    }
    let encre = somme / tout;
    pixels(b).filter(|(c, _)| c.iter().all(|v| (v - encre).abs() < 0.14)).map(|p| p.1).sum::<f32>() >= UNE_ENCRE * tout
}
/// Du clair au foncé, ou l'inverse, sans changer la couleur.
fn retourner(b: &Bitmap, nuit: bool) -> Rc<Bitmap> {
    let mut px = b.bgra.clone();
    for p in px.chunks_exact_mut(4).filter(|p| p[3] > 0) {
        let a = p[3] as f32;
        let c = [0, 1, 2].map(|i| (p[i] as f32 / a).min(1.0));
        let (haut, bas) = (c.iter().copied().fold(0.0, f32::max), c.iter().copied().fold(1.0, f32::min));
        let l = (haut + bas) / 2.0;
        let but = if nuit { 1.0 - 0.75 * l } else { (1.0 - l) * 0.75 };
        // La même teinte à une autre clarté : l'écart entre les couleurs garde sa part de ce qu'il peut être.
        let place = |l: f32| (1.0 - (2.0 * l - 1.0).abs()).max(0.001);
        let k = place(but) / place(l);
        (0..3).for_each(|i| p[i] = ((but + (c[i] - l) * k).clamp(0.0, 1.0) * a).round() as u8);
    }
    Bitmap::new(b.w, b.h, px)
}
/// Cette icône, telle qu'elle se lit sur un verre pâle ou sombre. La même si elle s'y lit déjà.
pub fn pour(b: &Rc<Bitmap>, nuit: bool) -> Rc<Bitmap> {
    VUES.with(|v| {
        let mut v = v.borrow_mut();
        let cle = Rc::as_ptr(b) as usize;
        if v.get(&cle).is_none_or(|x| x.0.as_ptr() != Rc::as_ptr(b) || x.0.strong_count() == 0) {
            // Celles des programmes partis s'en vont.
            v.retain(|_, x| x.0.strong_count() > 0);
            v.insert(cle, (Rc::downgrade(b), [None, None]));
        }
        let retournee = v.get_mut(&cle).and_then(|x| {
            x.1[nuit as usize]
                .get_or_insert_with(|| {
                    (nette(b, nuit) < ASSEZ && une_encre(b)).then(|| retourner(b, nuit))
                })
                .clone()
        });
        retournee.unwrap_or_else(|| b.clone())
    })
}
/// Faut-il la refaire quand le verre passe du pâle au sombre ?
pub fn change(b: &Rc<Bitmap>) -> bool {
    [false, true].iter().any(|n| !Rc::ptr_eq(&pour(b, *n), b))
}

#[cfg(test)]
mod essais {
    use super::*;
    fn icone(f: impl Fn(u32, u32) -> [u8; 4]) -> Rc<Bitmap> {
        Bitmap::new(16, 16, (0..16).flat_map(|y| (0..16).map(move |x| (x, y))).flat_map(|(x, y)| f(x, y)).collect())
    }
    /// Un rond : des bords à moitié transparents, comme une vraie icône.
    fn rond(c: [u8; 3]) -> Rc<Bitmap> {
        icone(|x, y| {
            let d = ((x as f32 - 7.5).powi(2) + (y as f32 - 7.5).powi(2)).sqrt();
            let a = (7.0 - d).clamp(0.0, 1.0);
            [c[0], c[1], c[2], 255].map(|v| (v as f32 * a) as u8)
        })
    }
    #[test]
    fn une_icone_sans_couleur_se_lit_partout() {
        for c in [[255, 255, 255], [222, 222, 222], [0, 0, 0], [40, 40, 40], [243, 240, 236]] {
            let b = rond(c);
            for nuit in [false, true] {
                let p = pour(&b, nuit);
                let net = nette(&p, nuit);
                assert!(net > 0.95, "{c:?} sur un verre {} : {:.0} % se voit", if nuit { "sombre" } else { "pâle" }, net * 100.0);
                // Le trait du milieu, bien plus que le minimum.
                let m = pixels(&p).map(|p| au_pire(clarte(p.0), nuit)).fold(f32::MAX, f32::min);
                assert!(m >= 4.5, "{c:?} : contraste de {m:.1}");
                assert!(Rc::ptr_eq(&p, &pour(&b, nuit)), "faite une seule fois");
            }
            assert!(change(&b));
        }
    }
    #[test]
    fn les_couleurs_restent() {
        let carre = |c: [u8; 4], trait_: [u8; 4]| icone(move |x, y| if (6..10).contains(&x) && y > 3 { trait_ } else { c });
        let (blanc, noir, vide) = ([255; 4], [0, 0, 0, 255], [0; 4]);
        for b in [
            // Un dossier jaune, un logo rouge, un damier noir et blanc.
            rond([60, 200, 255]),
            rond([30, 30, 230]),
            icone(|x, _| if x < 8 { noir } else { blanc }),
            // Un fond plein, avec un dessin noir, coloré ou découpé dedans.
            carre(blanc, noir),
            carre(blanc, [200, 120, 20, 255]),
            carre(blanc, vide),
            carre(noir, blanc),
            // Un dessin blanc, avec un peu de noir ou une petite touche de couleur.
            icone(|x, y| if y < 6 { vide } else if x == 8 { noir } else { blanc }),
            icone(|x, y| if y < 6 { vide } else if x == 8 { [255, 200, 90, 255] } else { blanc }),
        ] {
            assert!([false, true].iter().all(|n| Rc::ptr_eq(&pour(&b, *n), &b)));
            assert!(!change(&b));
        }
        assert!(!change(&icone(|_, _| [0; 4])), "une icône vide ne gêne personne");
    }
    /// Toutes les vraies icônes de ce PC. Avec `ICONES=<fichier.bmp>`, une planche : chaque ligne, une icône telle quelle sur un verre pâle et sur
    /// un verre sombre, puis avec la première règle (six dixièmes de gris), puis avec celle d'aujourd'hui.
    #[test]
    #[ignore = "lit les applications de ce PC"]
    fn vraies_icones() {
        let _ = unsafe { windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED) };
        let avant = |b: &Rc<Bitmap>, nuit: bool| {
            let (tout, gris) = pixels(b).fold((0.0, 0.0), |(t, g), (c, a)| (t + a, g + if c.iter().copied().fold(0.0, f32::max) - c.iter().copied().fold(1.0, f32::min) < 0.16 { a } else { 0.0 }));
            if nette(b, nuit) < ASSEZ && gris > 0.6 * tout { retourner(b, nuit) } else { b.clone() }
        };
        const C: usize = 48;
        const L: usize = 6 * (C + 12);
        let (mut lignes, mut n): (Vec<u8>, usize) = (vec![], 0);
        for (nom, ouvrir) in crate::index::applications() {
            let cle = ouvrir.strip_prefix("shell:AppsFolder\\").unwrap_or(&ouvrir).to_string();
            let Some((l, h, px)) = crate::fenetres::icone(&cle, "", C as i32).filter(|i| (i.0, i.1) == (C as u32, C as u32)) else { continue };
            n += 1;
            let b = Bitmap::new(l, h, px);
            let v = [b.clone(), b.clone(), avant(&b, false), avant(&b, true), pour(&b, false), pour(&b, true)];
            let nommee = ["7-Zip File Manager", "A propos de Java", "Microsoft Store"].contains(&nom.as_str());
            if !nommee && v.iter().all(|x| Rc::ptr_eq(x, &b)) {
                continue;
            }
            println!("{nom} : première règle {}, aujourd'hui {}", if Rc::ptr_eq(&v[2], &b) && Rc::ptr_eq(&v[3], &b) { "telle quelle" } else { "retournée" }, if change(&b) { "retournée" } else { "telle quelle" });
            assert!(!nommee || !change(&b), "{nom} a plusieurs couleurs ou un fond");
            for y in 0..C + 12 {
                for x in 0..L {
                    let (i, dx) = (x / (C + 12), x % (C + 12));
                    let fond = if i % 2 == 0 { [232.0, 214.0, 226.0] } else { [58.0, 44.0, 40.0] };
                    let dans = (6..C + 6).contains(&dx) && (6..C + 6).contains(&y);
                    let p = if dans { let o = ((y - 6) * C + dx - 6) * 4; &v[i].bgra[o..o + 4] } else { &[0; 4][..] };
                    lignes.extend([0, 1, 2].map(|k| (p[k] as f32 + fond[k] * (1.0 - p[3] as f32 / 255.0)).round() as u8).into_iter().chain([255]));
                }
            }
        }
        println!("{n} icônes lues");
        if let Ok(f) = std::env::var("ICONES") {
            let h = (lignes.len() / 4 / L) as i32;
            let mut o = b"BM".to_vec();
            [54 + lignes.len() as u32, 0, 54, 40, L as u32, (-h) as u32, 1 | 32 << 16, 0, 0, 0, 0, 0, 0].iter().for_each(|v| o.extend(v.to_le_bytes()));
            o.extend(lignes);
            std::fs::write(f, o).unwrap();
        }
    }
}
