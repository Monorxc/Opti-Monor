//! Lit les vrais appareils du PC et leurs programmes, sans rien régler. Pour comparer avant et après un essai.
#![allow(dead_code)]
use super::audio::*;
use super::modele::*;

pub fn lire(son: &Son) -> Vec<Appareil> {
    let mut v = vec![];
    for (mut x, mut p) in son.ouvrir() {
        for (cle, pids, prise) in p.chercher(son.chemin).unwrap_or_default() {
            let (vol, muet) = prise.volume().unwrap_or((1.0, false));
            let ouvert = prise.ouvert();
            x.apps.push(App { nom: nom_programme(&cle), systeme: cle == SYSTEME, cle, pids, vol, muet, ouvert, pic: prise.pic(), ..Default::default() });
        }
        v.push(x);
    }
    v
}

/// Une seconde de son en boucle. `force` 0 : muet. Sinon 8 Hz, environ -54 dB : Windows le mesure, personne ne l'entend.
pub fn wav(force: f32) -> Vec<u8> {
    let mut w = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\xbb\0\0\0\x77\x01\0\x02\0\x10\0data".to_vec();
    w.extend(96000u32.to_le_bytes());
    for i in 0..48000 {
        w.extend((((i as f32 * 8.0 * std::f32::consts::TAU / 48000.0).sin() * force) as i16).to_le_bytes());
    }
    let n = (w.len() - 8) as u32;
    w[4..8].copy_from_slice(&n.to_le_bytes());
    w
}
pub const INAUDIBLE: f32 = 65.0;
