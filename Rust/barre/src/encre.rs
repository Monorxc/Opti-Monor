//! L'encre des icônes qui ne sont pas à nous. Beaucoup de programmes dessinent la leur toute blanche, pour une barre sombre, ou toute noire :
//! sur un verre qui a changé de clarté, elle disparaît. Une icône sans couleur qui ne se lirait pas y est retournée, du clair au foncé.
//! Une icône en couleurs reste telle quelle, et une pochette aussi.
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

/// Au moins cette part sans couleur : une icône blanche à quatre carreaux de couleur garde son blanc.
const SANS_COULEUR: f32 = 0.85;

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
/// La part de l'icône qui se détache d'un verre pâle ou sombre, et la part qui n'a pas de couleur.
fn regarder(b: &Bitmap, nuit: bool) -> (f32, f32) {
    let (mut tout, mut net, mut gris) = (0.0f32, 0.0, 0.0);
    for (c, a) in pixels(b) {
        tout += a;
        net += if au_pire(clarte(c), nuit) >= VISIBLE { a } else { 0.0 };
        gris += if c.iter().copied().fold(0.0, f32::max) - c.iter().copied().fold(1.0, f32::min) < 0.16 { a } else { 0.0 };
    }
    if tout == 0.0 { (1.0, 0.0) } else { (net / tout, gris / tout) }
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
                    let (net, gris) = regarder(b, nuit);
                    (net < ASSEZ && gris > SANS_COULEUR).then(|| retourner(b, nuit))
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
                let (net, _) = regarder(&p, nuit);
                assert!(net > 0.95, "{c:?} sur un verre {} : {:.0} % se voit", if nuit { "sombre" } else { "pâle" }, net * 100.0);
                // Le trait du milieu, bien plus que le minimum.
                let m = pixels(&p).map(|p| au_pire(clarte(p.0), nuit)).fold(f32::MAX, f32::min);
                assert!(m >= 4.5, "{c:?} : contraste de {m:.1}");
                assert!(Rc::ptr_eq(&p, &pour(&b, nuit)), "faite une seule fois");
            }
            assert!(change(&b));
        }
    }
    /// Celle de la capture : un boîtier blanc avec un voyant bleu, presque invisible sur un verre pâle.
    #[test]
    fn son_boitier_blanc() {
        let b = icone(|x, y| match (x, y) {
            (2..=4, 6..=9) => [255, 200, 90, 255],
            (1..=14, 4..=11) => [224, 224, 224, 255],
            _ => [0; 4],
        });
        assert!(regarder(&b, false).0 < 0.05, "invisible avant");
        let p = pour(&b, false);
        assert!(regarder(&p, false).0 > 0.95);
        // Le voyant reste bleu.
        let v = &p.bgra[(7 * 16 + 3) * 4..][..3];
        assert!(v[0] > v[1] && v[1] > v[2], "{v:?}");
        assert!(Rc::ptr_eq(&pour(&b, true), &b), "sur un verre sombre, elle est très bien");
    }
    #[test]
    fn les_couleurs_restent() {
        // Un dossier jaune, un logo rouge, un damier noir et blanc : reconnaissables tels quels.
        for b in [rond([60, 200, 255]), rond([30, 30, 230]), icone(|x, _| if x < 8 { [0, 0, 0, 255] } else { [255; 4] })] {
            assert!([false, true].iter().all(|n| Rc::ptr_eq(&pour(&b, *n), &b)));
            assert!(!change(&b));
        }
        assert!(!change(&icone(|_, _| [0; 4])), "une icône vide ne gêne personne");
    }
}
