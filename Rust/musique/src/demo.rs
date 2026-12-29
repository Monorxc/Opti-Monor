//! La démonstration : des titres, des artistes et des pochettes inventés, pour voir le lecteur sans compte. Aucun ne vient de Spotify.
use crate::catalogue::*;
use crate::langue::t;
use crate::paroles::Ligne;
use crate::toile::{rvb, Image, C};

const ARTISTES: [&str; 6] = ["Les Marées Lentes", "Atelier Neuf", "Nova Calque", "Vélo Cosmique", "Sable & Verre", "Minuit Douze"];
const ALBUMS: [(&str, usize, u16); 12] = [("Phare éteint", 0, 2024), ("Carnet de pluie", 1, 2023), ("Orbites basses", 2, 2025), ("Tour du quartier", 3, 2022), ("Dunes", 4, 2021), ("Dernier métro", 5, 2026), ("Écume", 0, 2020), ("Plans de coupe", 1, 2025), ("Signal faible", 2, 2023), ("Roue libre", 3, 2026), ("Vitrail", 4, 2024), ("Néons doux", 5, 2022)];
const NOMS: [&str; 40] = [
    "Première lumière", "Le long du quai", "Sans carte", "Fenêtre ouverte", "Sept heures dix", "La pente douce", "Rouge brique", "Encore un tour", "Les pas perdus", "Papier calque",
    "Tournesol", "Moteur froid", "Traverser", "Une chaise au soleil", "Bruit blanc", "Escalier B", "Horizon plat", "Tout ralentir", "Le pont suspendu", "Lampe de poche",
    "Marée haute", "Vert bouteille", "Petite vitesse", "Rien ne presse", "Grand écart", "Ciel de craie", "Demi-tour", "Retour de vent", "Trois fois rien", "Le bruit des clés",
    "Deuxième étage", "Pluie fine", "Compte à rebours", "Le dernier virage", "Point mort", "Sous les arcades", "Veilleuse", "Contre-jour", "Au bout du fil", "Presque minuit",
];
pub const NOMBRE: usize = 72;

pub fn titre(i: usize) -> Titre {
    let a = i / 6 % ALBUMS.len();
    let (album, artiste, _) = ALBUMS[a];
    Titre {
        uri: format!("demo:{i}").into(),
        nom: NOMS[(i * 7 + i / 40) % NOMS.len()].into(),
        artistes: ARTISTES[artiste].into(),
        artiste_uri: format!("demo:artiste:{artiste}").into(),
        album: album.into(),
        album_uri: format!("demo:album:{a}").into(),
        pochette: format!("demo:{a}").into(),
        duree: 150_000 + (i as u32 * 7919 % 140) * 1000,
    }
}
fn album(a: usize) -> Carte {
    let (nom, artiste, an) = ALBUMS[a];
    Carte { uri: format!("demo:album:{a}").into(), nom: nom.into(), sous: format!("{} · {an}", ARTISTES[artiste]).into(), pochette: format!("demo:{a}").into() }
}
pub fn playlists() -> Vec<Carte> {
    [t("Fin de soirée"), t("Concentration"), t("Route de nuit"), t("Dimanche matin"), t("Sport"), t("À redécouvrir")].iter().enumerate().map(|(i, n)| Carte { uri: format!("demo:playlist:{i}").into(), nom: (*n).into(), sous: t("Playlist").into(), pochette: format!("demo:{}", 20 + i).into() }).collect()
}
pub fn albums() -> Vec<Carte> {
    (0..ALBUMS.len()).map(album).collect()
}
pub fn aimes() -> Vec<Titre> {
    (0..NOMBRE).filter(|i| i % 3 == 1).map(titre).collect()
}
pub fn liste(uri: &str) -> Liste {
    let n = uri.rsplit(':').next().and_then(|n| n.parse::<usize>().ok()).unwrap_or(0);
    if uri.starts_with("demo:album:") {
        let c = album(n % ALBUMS.len());
        return Liste { uri: uri.into(), genre: Genre::Album, nom: c.nom, sous: c.sous, pochette: c.pochette, titres: (0..6).map(|i| titre(n % ALBUMS.len() * 6 + i)).collect(), ..Default::default() };
    }
    if uri.starts_with("demo:artiste:") {
        let n = n % ARTISTES.len();
        let a: Vec<usize> = (0..ALBUMS.len()).filter(|i| ALBUMS[*i].1 == n).collect();
        return Liste { uri: uri.into(), genre: Genre::Artiste, nom: ARTISTES[n].into(), sous: t("Artiste").into(), pochette: format!("demo:{}", 40 + n).into(), titres: a.iter().flat_map(|a| (0..4).map(move |i| titre(a * 6 + i))).collect(), cartes: a.iter().map(|a| album(*a)).collect(), ..Default::default() };
    }
    let c = playlists().swap_remove(n % 6);
    Liste { uri: uri.into(), genre: Genre::Playlist, nom: c.nom, sous: c.sous, pochette: c.pochette, titres: (0..18).map(|i| titre((i * 11 + n * 5) % NOMBRE)).collect(), ..Default::default() }
}
pub fn chercher(q: &str) -> Liste {
    let m = mots(q);
    let dans = |c: &Carte| { let s = simple(&format!("{} {}", c.nom, c.sous)); m.iter().all(|m| s.contains(m.as_str())) };
    let artistes = ARTISTES.iter().enumerate().map(|(i, a)| Carte { uri: format!("demo:artiste:{i}").into(), nom: (*a).into(), sous: t("Artiste").into(), pochette: format!("demo:{}", 40 + i).into() });
    Liste { uri: format!("recherche:{q}").into(), genre: Genre::Recherche, nom: q.into(), titres: (0..NOMBRE).map(titre).filter(|t| trouve(t, &m)).take(50).collect(), cartes: artistes.chain(albums()).chain(playlists()).filter(dans).collect(), ..Default::default() }
}
/// Des paroles inventées ici, une phrase toutes les quatre secondes.
pub fn paroles(duree: u32) -> Vec<Ligne> {
    let v = [t("La ville s'éteint, une fenêtre après l'autre"), t("On garde la nôtre pour la fin"), t("Il reste un peu de bruit dans la rue"), t("Et le thé refroidit doucement"), "", t("On n'a rien prévu, c'est très bien"), t("Le temps passe à petite vitesse"), t("Demain peut attendre encore un peu"), t("Ce soir, on écoute la pluie"), ""];
    (0..duree.saturating_sub(12_000) / 4000).map(|i| Ligne { ms: 4000 + i * 4000, texte: v[i as usize % v.len()].into() }).collect()
}

/// Une pochette dessinée d'après son numéro : trois couleurs et une forme simple.
pub fn pochette(n: u32, px: u32) -> Image {
    const P: [[u32; 3]; 8] = [[0x0f2a4a, 0x3fa7c9, 0xf6d9a8], [0x3a1552, 0xc74f8e, 0xffc37d], [0x0d3b32, 0x4bb58a, 0xf2efc0], [0x5a1c1c, 0xe0713c, 0xffe0a3], [0x1c1f4f, 0x6c74e0, 0xf3b6d6], [0x2b2b30, 0x8f95a3, 0xf0f0ec], [0x4a3208, 0xd9a227, 0xfff1c9], [0x0b3a52, 0x2fc0b8, 0xffe9d6]];
    let [a, b, c] = P[n as usize * 5 % 8 + 0].map(rvb);
    let forme = n / 2 % 5;
    let k = 1.0 / px.max(1) as f32;
    let doux = |d: f32| (0.5 - d / k).clamp(0.0, 1.0);
    let g = n as f32 * 0.7;
    let px_ = (0..px * px).map(|i| {
        let (x, y) = (((i % px) as f32 + 0.5) * k, ((i / px) as f32 + 0.5) * k);
        let mut t = a.vers(b, (x * g.cos().abs() + y * 0.8).clamp(0.0, 1.0));
        let (dx, dy) = (x - 0.5, y - 0.5);
        let part = match forme {
            0 => doux(dx.hypot(y - 0.42) - 0.24),
            1 => (0..4).map(|i| doux((y - 0.62 - i as f32 * 0.09 - (x * 7.0 + g + i as f32).sin() * 0.04).abs() - 0.012)).fold(0.0, f32::max),
            2 => doux((dx.hypot(dy) - 0.27).abs() - 0.05),
            3 => doux((dx + dy).abs() * 0.707 - 0.10),
            _ => doux((dx.abs() - 0.16).max(dy.abs() - 0.28)),
        };
        t = t.vers(c, part * 0.92);
        let o = |c: f32| (c * 255.0 + 0.5) as u32;
        0xff00_0000 | o(t.0) << 16 | o(t.1) << 8 | o(t.2)
    }).collect();
    let _: C = a;
    Image { w: px, h: px, px: px_ }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn tout_existe() {
        assert!((0..NOMBRE).map(titre).all(|t| !t.nom.is_empty() && t.duree >= 150_000));
        assert_eq!((liste("demo:album:3").titres.len(), liste("demo:artiste:2").cartes.len(), liste("demo:playlist:1").titres.len()), (6, 2, 18));
        let r = chercher("dunes");
        assert!(r.titres.len() == 6 && r.cartes.len() == 1 && chercher("zzz").titres.is_empty());
        let p = paroles(60_000);
        assert!(p.windows(2).all(|l| l[1].ms - l[0].ms == 4000) && paroles(1000).is_empty());
        assert_ne!(pochette(0, 32), pochette(1, 32));
    }
}
