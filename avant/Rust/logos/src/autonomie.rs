//! Combien de temps il reste à chaque appareil. Seul G HUB le dit, et seulement pour ses souris : ailleurs, c'est mesuré ici.
//! À chaque lecture, le temps passé allumé est compté ; quand le niveau change, on sait combien de minutes a duré ce morceau de batterie.
//! Avant les premières mesures, un modèle connu part de ce qu'annonce son fabricant. Les mesures prennent vite le dessus : une souris à 8000 Hz tient bien moins longtemps.
//! Tout est gardé dans ..\Donnees\batteries-temps.tsv, une ligne par appareil. L'application et le programme des logos y écrivent chacun leur tour.
use crate::base;
use crate::sources::Batterie;
use std::path::Path;

/// Nom reconnu, heures d'une batterie pleine, heures pour la recharger (0 : pas annoncé). Le premier qui convient gagne.
const ANNONCEES: [(&str, f64, f64); 15] = [
    ("superstrike", 90.0, 0.0),
    ("superlight 2 se", 88.0, 0.0),
    ("superlight 2", 95.0, 0.0),
    ("superlight", 70.0, 0.0),
    ("g502 x lightspeed", 140.0, 0.0),
    ("g305", 250.0, 0.0),
    ("cloud ii core", 80.0, 0.0),
    ("cloud ii wireless", 30.0, 2.6),
    ("cloud iii", 120.0, 0.0),
    ("cloud alpha 2", 250.0, 0.0),
    ("cloud alpha wireless", 300.0, 0.0),
    ("dualsense edge", 6.5, 0.0),
    ("dualsense", 10.0, 0.0),
    ("rig 600", 18.0, 0.0),
    ("rig 800", 24.0, 0.0),
];
/// Plus long que cela sans réponse : en veille. Ce temps ne compte pas.
const PAUSE: f64 = 10.0;
/// Points de batterie gardés en mémoire : au-delà, les plus anciens pèsent moins.
const ASSEZ: f64 = 30.0;

/// Des minutes, et les points de batterie qu'elles ont coûtés ou rendus.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
struct Mesure {
    minutes: f64,
    points: f64,
}
impl Mesure {
    fn ajouter(&mut self, minutes: f64, points: f64) {
        // Une batterie vidée en vingt minutes, ou qui tient deux mois : une erreur de lecture.
        if !(0.2..900.0).contains(&(minutes / points)) {
            return;
        }
        (self.minutes, self.points) = (self.minutes + minutes, self.points + points);
        // Les habitudes changent : les vieilles mesures s'effacent peu à peu.
        if self.points > ASSEZ {
            (self.minutes, self.points) = (self.minutes * ASSEZ / self.points, ASSEZ);
        }
    }
    /// Minutes par point.
    fn rythme(&self, heures: f64) -> Option<f64> {
        if heures > 0.0 {
            // L'annonce compte de moins en moins, puis plus du tout.
            let poids = 10.0 * (1.0 - self.points / ASSEZ);
            return Some((self.minutes + poids * heures * 0.6) / (self.points + poids));
        }
        (self.points >= 3.0).then(|| self.minutes / self.points)
    }
}
#[derive(Clone, Default, Debug, PartialEq)]
struct Suivi {
    nom: String,
    genre: String,
    /// La dernière mesure, en secondes.
    quand: i64,
    pourcent: i32,
    charge: bool,
    /// Minutes allumé depuis le dernier changement de niveau.
    depuis: f64,
    /// Ce changement a été vu : le morceau en cours est compté depuis son début.
    entier: bool,
    vide: Mesure,
    plein: Mesure,
}
impl Suivi {
    fn est(&self, b: &Batterie) -> bool {
        self.genre == b.genre && self.nom == nom_ecrit(b)
    }
    fn reprendre(&mut self, b: &Batterie) {
        (self.quand, self.pourcent, self.charge, self.depuis, self.entier) = (b.mesure / 1000, b.pourcent, b.charge, 0.0, false);
    }
    /// Vrai s'il y a quelque chose de neuf à garder.
    fn suivre(&mut self, b: &Batterie) -> bool {
        let quand = b.mesure / 1000;
        if quand <= self.quand {
            return false; // l'autre programme l'a déjà comptée
        }
        let minutes = (quand - self.quand) as f64 / 60.0;
        let points = if b.charge { b.pourcent - self.pourcent } else { self.pourcent - b.pourcent };
        if b.charge != self.charge || points < -5 || minutes > PAUSE && points != 0 {
            self.reprendre(b);
            return true;
        }
        if points == 0 && minutes < 1.0 {
            return false; // une écriture par minute suffit
        }
        self.quand = quand;
        if minutes <= PAUSE {
            self.depuis += minutes;
        }
        // Un niveau qui tremble d'un point ou deux ne compte pas : le plus loin atteint reste le repère.
        if points > 0 {
            if self.entier {
                if b.charge { &mut self.plein } else { &mut self.vide }.ajouter(self.depuis, points as f64);
            }
            (self.pourcent, self.depuis, self.entier) = (b.pourcent, 0.0, true);
        }
        true
    }
}
fn nom_ecrit(b: &Batterie) -> String {
    b.nom.replace('\t', " ")
}
/// En minutes, 0 si on ne sait pas encore : jusqu'à la batterie pleine si elle se charge, sinon jusqu'à la batterie vide.
fn reste(b: &Batterie, s: Option<&Suivi>) -> i64 {
    let nom = b.nom.to_lowercase();
    let (_, tient, recharge) = ANNONCEES.into_iter().find(|a| nom.contains(a.0)).unwrap_or_default();
    let (points, mesure, heures) = if b.en_charge() { (100 - b.pourcent, s.map(|s| s.plein), recharge) } else { (b.pourcent, s.map(|s| s.vide), tient) };
    mesure.unwrap_or_default().rythme(heures).map_or(0, |r| (r * points.max(0) as f64).round() as i64)
}

fn lire(fichier: &Path) -> Vec<Suivi> {
    let ligne = |l: &str| {
        let c: Vec<&str> = l.trim_end_matches('\r').split('\t').collect();
        let n = |i: usize| c.get(i)?.trim().parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0);
        let mesure = |i: usize| Some(Mesure { minutes: n(i)?, points: n(i + 1)? });
        Some(Suivi { nom: c[0].into(), genre: c.get(1)?.to_string(), quand: n(2)? as i64, pourcent: n(3)? as i32, charge: n(4)? > 0.0, depuis: n(5)?, entier: n(6)? > 0.0, vide: mesure(7)?, plein: mesure(9)? })
    };
    base::lire_texte(fichier, 0).unwrap_or_default().lines().filter_map(ligne).collect()
}
fn ecrire(fichier: &Path, tout: &[Suivi]) {
    let une = |s: &Suivi| format!("{}\t{}\t{}\t{}\t{}\t{:.2}\t{}\t{:.2}\t{:.2}\t{:.2}\t{:.2}\n", s.nom, s.genre, s.quand, s.pourcent, s.charge as u8, s.depuis, s.entier as u8, s.vide.minutes, s.vide.points, s.plein.minutes, s.plein.points);
    let _ = base::poser(fichier, tout.iter().map(une).collect::<String>().as_bytes());
}
/// Compte ce qui vient d'être lu, puis dit ce qui reste. `regarder` : sans rien noter.
pub fn estimer(fichier: &Path, tout: &mut [Batterie], regarder: bool) {
    let mut noter = || {
        let mut suivis = lire(fichier);
        let mut neuf = false;
        for (i, b) in tout.iter().enumerate() {
            // Deux appareils du même nom ne se distinguent pas : leurs niveaux se mélangeraient.
            let double = tout.iter().enumerate().any(|(j, x)| i != j && x.genre == b.genre && x.nom == b.nom);
            if b.veille() || double {
                continue;
            }
            match suivis.iter_mut().find(|s| s.est(b)) {
                Some(s) => neuf |= s.suivre(b),
                None => {
                    let mut s = Suivi { nom: nom_ecrit(b), genre: b.genre.clone(), ..Default::default() };
                    s.reprendre(b);
                    suivis.push(s);
                    neuf = true;
                }
            }
        }
        // Un appareil oublié depuis six mois.
        const LONGTEMPS: i64 = 180 * 86_400;
        suivis.retain(|s| base::maintenant() / 1000 - s.quand < LONGTEMPS);
        if neuf {
            ecrire(fichier, &suivis);
        }
        suivis
    };
    let ici = fichier.parent().is_some_and(|p| p.is_dir());
    let suivis = if regarder || !ici { None } else { crate::verrou::tour("OptiMonor.Temps", 1000, &mut noter) }.unwrap_or_else(|| lire(fichier));
    for b in tout.iter_mut().filter(|b| b.reste == 0 || b.en_charge()) {
        b.reste = reste(b, suivis.iter().find(|s| s.est(b)));
    }
}

/// « 40 min », « 1 h 30 », « 12 h » : une estimation, donc sans fausse précision.
pub fn duree(minutes: i64) -> String {
    let arrondi = |n: i64| ((minutes as f64 / n as f64).round() as i64 * n).max(n);
    match minutes {
        ..58 => format!("{} min", arrondi(5)),
        58..173 => match arrondi(15) {
            m if m % 60 == 0 => format!("{} h", m / 60),
            m => format!("{} h {:02}{}", m / 60, m % 60, if crate::langue::traduite() { " min" } else { "" }),
        },
        _ => format!("{} h", arrondi(60) / 60),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::base::maintenant;
    fn b(nom: &str, pourcent: i32, charge: bool, il_y_a: i64) -> Batterie {
        Batterie { nom: nom.into(), genre: "souris".into(), pourcent, charge, mesure: maintenant() - il_y_a * 60_000, ..Default::default() }
    }
    /// Une lecture toutes les `pas` minutes : les niveaux, l'un après l'autre.
    fn vie(s: &mut Suivi, pas: i64, charge: bool, niveaux: impl IntoIterator<Item = i32>) {
        for n in niveaux {
            let mesure = (s.quand + pas * 60) * 1000;
            s.suivre(&Batterie { nom: s.nom.clone(), genre: s.genre.clone(), pourcent: n, charge, mesure, ..Default::default() });
        }
    }
    fn neuf() -> Suivi {
        Suivi { nom: "Truc".into(), genre: "souris".into(), quand: 1_000_000, pourcent: 80, ..Default::default() }
    }
    #[test]
    fn mesurer() {
        let mut s = neuf();
        // Le premier morceau était déjà entamé : il ne dit rien. Ensuite, 30 minutes par point.
        vie(&mut s, 5, false, [80, 80, 79]);
        assert_eq!(s.vide, Mesure::default());
        vie(&mut s, 5, false, [79; 5]);
        for n in [78, 77, 76] {
            vie(&mut s, 5, false, [n; 6]);
        }
        assert_eq!((s.vide.points, (s.vide.minutes / s.vide.points).round()), (3.0, 30.0));
        assert_eq!(reste(&b("Truc", 76, false, 0), Some(&s)), 76 * 30);
        assert_eq!(reste(&b("Truc", 76, true, 0), Some(&s)), 0, "sa recharge n'a pas encore été mesurée");
        // Une nuit en veille au même niveau : elle ne compte pas, et le morceau en cours n'est pas perdu.
        vie(&mut s, 600, false, [76]);
        vie(&mut s, 5, false, [75]);
        assert_eq!((s.vide.points, s.entier), (4.0, true));
        assert!((s.vide.minutes / s.vide.points - 30.0).abs() < 1.5);
        // Le niveau a baissé sans nous : ce morceau-là ne dit rien.
        let avant = s.vide;
        vie(&mut s, 600, false, [60]);
        vie(&mut s, 5, false, [59]);
        assert_eq!(s.vide, avant);
        // Un niveau qui tremble.
        vie(&mut s, 5, false, [60, 59, 61, 59, 60, 59]);
        assert_eq!(s.vide, avant);
        // En charge : deux minutes par point.
        vie(&mut s, 2, true, 60..=70);
        assert_eq!((s.plein.points, s.plein.minutes), (9.0, 18.0));
        assert_eq!(reste(&b("Truc", 70, true, 0), Some(&s)), 60);
        assert_eq!(s.vide, avant, "la charge ne se mélange pas au reste");
    }
    #[test]
    fn annoncees() {
        let r = |nom: &str, n, charge| reste(&b(nom, n, charge, 0), None);
        assert_eq!((r("PRO X2 SUPERSTRIKE", 65, false), r("HyperX Cloud II Wireless", 41, false), r("Manette DualSense Edge", 45, false)), (3510, 738, 176));
        assert_eq!((r("HyperX Cloud II Wireless", 50, true), r("Manette DualSense Edge", 45, true), r("Inconnu", 50, false)), (78, 0, 0));
        assert_eq!(reste(&b("PRO X2 SUPERSTRIKE", 100, true, 0), None), 0);
        // La vraie souris, mesurée ici : 10 points en 5 h 08. L'annonce s'efface devant elle.
        let mut s = neuf();
        for _ in 0..10 {
            s.vide.ajouter(30.8, 1.0);
        }
        let a = |s: &Suivi| reste(&b("PRO X2 SUPERSTRIKE", 100, false, 0), Some(s)) / 60;
        assert_eq!(a(&s), 66);
        for _ in 0..200 {
            s.vide.ajouter(30.8, 1.0);
        }
        assert_eq!((a(&s), s.vide.points), (51, 30.0));
        s.vide.ajouter(0.1, 10.0);
        assert_eq!(a(&s), 51, "une lecture folle est écartée");
    }
    #[test]
    fn fichier() {
        let d = std::env::temp_dir().join(format!("opti-logos-temps-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("batteries-temps.tsv");
        let mut v = [b("PRO X2 SUPERSTRIKE", 50, false, 0), b("Pad", 50, false, 0), b("Pad", 70, false, 0), b("Endormi", 50, false, 30), Batterie { reste: 600, ..b("G", 50, false, 0) }];
        estimer(&f, &mut v, true);
        assert!(!f.exists() && v[0].reste == 2700, "regarder ne note rien");
        estimer(&f, &mut v, false);
        assert_eq!(lire(&f).iter().map(|s| s.nom.as_str()).collect::<Vec<_>>(), ["PRO X2 SUPERSTRIKE", "G"], "ni les doubles, ni ce qui dort");
        assert_eq!(v.iter().map(|b| b.reste).collect::<Vec<_>>(), [2700, 0, 0, 0, 600], "G HUB sait mieux");
        let mut s = lire(&f);
        s[0].vide = Mesure { minutes: 12.5, points: 3.0 };
        s.push(Suivi { nom: "Vieux".into(), genre: "souris".into(), quand: 1, ..Default::default() });
        ecrire(&f, &s);
        assert_eq!(lire(&f), s, "relu comme écrit");
        std::fs::write(&f, std::fs::read_to_string(&f).unwrap() + "abîmé\n\nA\tsouris\tzut\n").unwrap();
        v[0].mesure += 120_000;
        estimer(&f, &mut v, false);
        assert_eq!(lire(&f).len(), 2, "les lignes abîmées et l'appareil oublié s'en vont");
        assert_eq!(std::fs::read_dir(&d).unwrap().count(), 1);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn durees() {
        crate::langue::essais::en(false, || assert_eq!([1, 38, 57, 58, 60, 85, 118, 170, 176, 738, 3510].map(duree), ["5 min", "40 min", "55 min", "1 h", "1 h", "1 h 30", "2 h", "2 h 45", "3 h", "12 h", "59 h"]));
        crate::langue::essais::en(true, || assert_eq!([85, 120].map(duree), ["1 h 30 min", "2 h"]));
    }
}
