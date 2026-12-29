//! L'égaliseur : dix filtres à la suite (formules de Robert Bristow-Johnson). Rien n'est calculé quand il est éteint.

pub const BANDES: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
pub const MAX_DB: f32 = 12.0;
const Q: f64 = 1.41;

/// Des réglages tout faits.
pub const FORMES: [(&str, [f32; 10]); 6] = [
    ("Plat", [0.0; 10]),
    ("Basses", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Voix", [-3.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.5, 2.0, 0.0, -1.0]),
    ("Aigus", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.5, 4.0, 5.0, 5.5]),
    ("Fête", [5.0, 4.0, 2.0, 0.0, -1.0, 0.0, 1.5, 3.0, 4.0, 4.5]),
    ("Nuit", [-6.0, -5.0, -2.0, 0.0, 1.0, 1.5, 1.0, 0.0, -2.0, -4.0]),
];

#[derive(Clone, Copy, Default)]
struct Filtre {
    b: [f64; 3],
    a: [f64; 2],
    /// Gauche et droite.
    z: [[f64; 2]; 2],
}
impl Filtre {
    fn cloche(freq: f64, hz: f64, db: f64) -> Filtre {
        let a = 10f64.powf(db / 40.0);
        let w = std::f64::consts::TAU * hz / freq;
        let alpha = w.sin() / (2.0 * Q);
        let n = 1.0 + alpha / a;
        Filtre { b: [(1.0 + alpha * a) / n, -2.0 * w.cos() / n, (1.0 - alpha * a) / n], a: [-2.0 * w.cos() / n, (1.0 - alpha / a) / n], z: [[0.0; 2]; 2] }
    }
    fn gain(&self, w: f64) -> f64 {
        let (c, s, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let haut = (self.b[0] + self.b[1] * c + self.b[2] * c2).hypot(self.b[1] * s + self.b[2] * s2);
        let bas = (1.0 + self.a[0] * c + self.a[1] * c2).hypot(self.a[0] * s + self.a[1] * s2);
        haut / bas
    }
}
pub struct Egaliseur {
    filtres: Vec<Filtre>,
    avant: f64,
}
impl Egaliseur {
    /// `None` : tout est à zéro, il n'y a rien à faire.
    pub fn nouveau(freq: u32, db: &[f32; 10]) -> Option<Egaliseur> {
        let filtres: Vec<Filtre> = BANDES.iter().zip(db).filter(|(hz, d)| d.abs() > 0.05 && **hz < freq as f32 * 0.45).map(|(hz, d)| Filtre::cloche(freq as f64, *hz as f64, d.clamp(-MAX_DB, MAX_DB) as f64)).collect();
        if filtres.is_empty() {
            return None;
        }
        // Baissé d'autant que ce qui est monté : le son ne grésille jamais.
        let plus_fort = (0..96).map(|i| 20.0 * 1000f64.powf(i as f64 / 95.0)).map(|hz| filtres.iter().map(|f| f.gain(std::f64::consts::TAU * hz / freq as f64)).product::<f64>()).fold(1.0, f64::max);
        Some(Egaliseur { filtres, avant: 1.0 / plus_fort })
    }
    /// Du son en stéréo : gauche, droite, gauche...
    pub fn passer(&mut self, v: &mut [f32]) {
        for (i, x) in v.iter_mut().enumerate() {
            let mut s = *x as f64 * self.avant;
            for f in &mut self.filtres {
                let z = &mut f.z[i & 1];
                let y = f.b[0] * s + z[0];
                z[0] = f.b[1] * s - f.a[0] * y + z[1];
                z[1] = f.b[2] * s - f.a[1] * y;
                s = y;
            }
            *x = s as f32;
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn force(e: &mut Egaliseur, hz: f32) -> f32 {
        let mut v: Vec<f32> = (0..48000).flat_map(|i| [(i as f32 * hz * std::f32::consts::TAU / 48000.0).sin() * 0.5; 2]).collect();
        e.passer(&mut v);
        v[48000..].iter().fold(0f32, |m, x| m.max(x.abs())) / 0.5
    }
    #[test]
    fn filtres() {
        assert!(Egaliseur::nouveau(48000, &[0.0; 10]).is_none());
        let mut db = [0.0; 10];
        db[5] = 6.0;
        let e = || Egaliseur::nouveau(48000, &db).unwrap();
        let (fort, loin) = (force(&mut e(), 1000.0), force(&mut e(), 60.0));
        assert!((fort - 1.0).abs() < 0.02 && ((fort / loin) - 1.995).abs() < 0.05, "{fort} {loin}");
        for (_, f) in FORMES {
            if let Some(mut e) = Egaliseur::nouveau(44100, &f) {
                assert!([40.0, 1000.0, 9000.0].into_iter().all(|hz| force(&mut e, hz) < 1.03));
            }
        }
    }
}
