//! Mesures en lecture seule sur ce PC. Aucun nom n'est écrit, sauf avec « noms ».
use desinstaller::{boutique, dossiers, programmes, restes, Lieux, Niveau};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};
fn main() {
    let noms = std::env::args().any(|a| a == "noms");
    let ms = |d: Duration| format!("{:.1} ms", d.as_secs_f64() * 1000.0);
    let non = AtomicBool::new(false);
    let t = Instant::now();
    let l = Lieux::du_pc();
    println!("lieux : {}", ms(t.elapsed()));
    let mut v = vec![];
    for i in 0..5 {
        let t = Instant::now();
        v = programmes::lire(&l).unwrap();
        println!("liste {i} : {} programmes en {}", v.len(), ms(t.elapsed()));
    }
    let t = Instant::now();
    let b = boutique::lire().unwrap();
    println!("Store : {} applications en {}", b.len(), ms(t.elapsed()));
    if noms {
        v.iter().chain(&b).for_each(|p| println!("P\t{}\t{}\t{:?}\t{:?}", p.nom, p.version, p.nature, std::mem::discriminant(&p.moyen)));
    }
    let mut temps = vec![];
    for p in &v {
        let e = restes::Empreinte::de(p, &l);
        let t = Instant::now();
        let r = restes::chercher(&e, &l, true, &non);
        temps.push(t.elapsed());
        if noms {
            println!("\n## {} | {} | {:?} | {:?}", p.nom, p.editeur, p.moyen, e.dossiers);
            match r {
                Err(x) => println!("   refus {x:?}"),
                Ok(r) => {
                    r.trouves.iter().for_each(|x| println!("   {} {:?} {} {} {:?} {:?}", if x.niveau == Niveau::Sur { "[x]" } else { "[ ]" }, x.genre, x.chemin, x.valeur, x.octets, x.raisons));
                    r.laisses.iter().for_each(|x| println!("   --- {} : {:?}", x.0, x.1));
                }
            }
        }
    }
    temps.sort();
    println!("restes, {} recherches : médiane {}, 9 sur 10 sous {}, la plus longue {}", temps.len(), ms(temps[temps.len() / 2]), ms(temps[temps.len() * 9 / 10]), ms(temps[temps.len() - 1]));
    let t = Instant::now();
    let d: Vec<_> = v.iter().filter(|p| p.octets.is_none()).filter_map(|p| programmes::dossiers(p, &l).first().map(|d| (p.cle.clone(), d.0.clone()))).collect();
    dossiers::mesurer(&d, &non, &|_, _| {});
    println!("tailles qui manquaient : {} dossiers en {}", d.len(), ms(t.elapsed()));
}
