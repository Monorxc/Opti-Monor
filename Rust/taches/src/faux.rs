//! Pour les photos : des programmes inventés, avec de quoi remplir chaque page. Rien ici ne vient du PC. Jamais dans une version livrée.
use crate::demarrage::{Entree, Source};
use crate::fiches::Lue;
use crate::perf::{Carte, Disque, Perf, Reseau};
use crate::releve::{Cle, Consignes, Fenetre, Proc, Releve};
use crate::services::{Depart, Etat, Service};
use crate::toile::Image;
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::Duration;

const M: f64 = 1048576.0;
/// Le fichier, son nom lisible, son éditeur, sa couleur.
const PROGRAMMES: [(&str, &str, &str, u32); 21] = [
    (r"C:\Programmes\Navigateur\navigateur.exe", "Navigateur", "Exemple", 0x3b82f6),
    (r"C:\Jeux\Course de nuit\course.exe", "Course de nuit", "Studio Exemple", 0xe2583e),
    (r"C:\Programmes\Dessin\dessin.exe", "Atelier de dessin", "Exemple", 0xc026d3),
    (r"C:\Programmes\Notes\notes.exe", "Carnet de notes", "Exemple", 0xf59e0b),
    (r"C:\Programmes\Musique\lecteur.exe", "Lecteur de musique", "Exemple", 0x10b981),
    (r"C:\Programmes\Tableur\tableur.exe", "Tableur", "Exemple", 0x16a34a),
    (r"C:\Windows\explorer.exe", "Explorateur Windows", "Microsoft Corporation", 0xeab308),
    (r"C:\Programmes\Synchro\synchro.exe", "Synchronisation des fichiers", "Exemple", 0x0ea5e9),
    (r"C:\Programmes\Synchro\envoi.exe", "Envoi des fichiers", "Exemple", 0x0ea5e9),
    (r"C:\Programmes\Discussion\discussion.exe", "Discussion", "Exemple", 0x6366f1),
    (r"C:\Programmes\Opti Monor\Application\Lanceur\Barre.exe", "Barre d'Opti Monor", "Monorxc", 0x8b5cf6),
    (r"C:\Programmes\Pilote\son.exe", "Réglages du son", "Exemple", 0x64748b),
    (r"C:\Programmes\Pilote\clavier.exe", "Lumières du clavier", "Exemple", 0xec4899),
    (r"C:\Windows\System32\svchost.exe", "Processus hôte", "Microsoft Corporation", 0x7c8798),
    (r"C:\Windows\System32\dwm.exe", "Gestionnaire de fenêtres", "Microsoft Corporation", 0x7c8798),
    (r"C:\Windows\System32\csrss.exe", "Processus d'exécution client-serveur", "Microsoft Corporation", 0x7c8798),
    (r"C:\Windows\System32\lsass.exe", "Autorité de sécurité", "Microsoft Corporation", 0x7c8798),
    (r"C:\Windows\System32\services.exe", "Applications Services et Contrôleur", "Microsoft Corporation", 0x7c8798),
    (r"C:\Windows\System32\winlogon.exe", "Ouverture de session Windows", "Microsoft Corporation", 0x7c8798),
    (r"C:\Windows\System32\spoolsv.exe", "Impression", "Microsoft Corporation", 0x7c8798),
    (r"C:\Programmes\Archives\archives.exe", "Archives", "Exemple", 0xd97706),
];
/// Une valeur qui bouge doucement autour de la sienne, toujours pareil d'une fois à l'autre.
fn vague(t: u32, n: u32, v: f64) -> f64 {
    let (t, n) = (t as f64, n as f64);
    (v * (1.0 + 0.28 * (t * 0.31 + n * 1.7).sin() + 0.17 * (t * 0.83 + n * 0.9).sin())).max(0.0)
}
fn procs(t: u32) -> Vec<Proc> {
    // Programme, père, processeur, mémoire, disque, réseau, carte, fenêtre.
    type L = (usize, u32, f64, f64, f64, f64, f64, &'static str);
    let l: [L; 34] = [
        (17, 0, 0.1, 9.2, 0.0, 0.0, 0.0, ""), (15, 0, 0.0, 2.4, 0.0, 0.0, 0.0, ""), (18, 0, 0.0, 3.1, 0.0, 0.0, 0.0, ""), (16, 0, 0.1, 14.8, 0.0, 0.0, 0.0, ""), (14, 1002, 1.1, 96.4, 0.0, 0.0, 3.2, ""),
        (6, 0, 0.6, 142.7, 0.1, 0.0, 0.4, "Images"), (1, 1005, 31.4, 3684.2, 12.6, 0.4, 87.5, "Course de nuit"), (0, 1005, 1.2, 312.5, 0.3, 0.1, 0.8, "Recettes de cuisine - Navigateur"), (0, 1007, 3.6, 486.9, 0.0, 2.4, 0.0, ""), (0, 1007, 0.4, 174.3, 0.0, 0.0, 4.1, ""), (0, 1007, 0.8, 226.0, 0.0, 0.0, 0.0, ""), (0, 1007, 0.1, 88.6, 0.0, 0.0, 0.0, ""),
        (2, 1005, 4.3, 862.4, 1.8, 0.0, 6.3, "Affiche.dessin - Atelier de dessin"), (3, 1005, 0.0, 24.1, 0.0, 0.0, 0.0, "Courses.txt - Carnet de notes"), (4, 1005, 0.7, 118.3, 0.0, 0.3, 0.0, "Lecteur de musique"), (5, 1005, 0.0, 205.8, 0.0, 0.0, 0.0, "Budget.tab - Tableur"),
        (7, 1005, 0.3, 76.2, 2.7, 0.9, 0.0, ""), (8, 1016, 0.2, 31.5, 0.8, 1.6, 0.0, ""), (9, 1005, 0.5, 264.0, 0.0, 0.1, 0.0, ""), (9, 1018, 0.2, 141.9, 0.0, 0.0, 0.6, ""), (10, 1005, 0.2, 21.4, 0.0, 0.0, 0.3, ""), (11, 1005, 0.0, 18.7, 0.0, 0.0, 0.0, ""), (12, 1005, 0.1, 26.3, 0.0, 0.0, 0.0, ""),
        (13, 1000, 0.2, 38.4, 0.1, 0.0, 0.0, "Audio Windows"), (13, 1000, 0.1, 22.6, 0.0, 0.2, 0.0, "Client DNS"), (13, 1000, 0.0, 12.9, 0.0, 0.0, 0.0, "Journal d'événements Windows"), (13, 1000, 0.3, 64.2, 1.1, 0.0, 0.0, "Windows Update"), (13, 1000, 0.0, 9.8, 0.0, 0.0, 0.0, "Thèmes"), (13, 1000, 0.0, 17.5, 0.0, 0.0, 0.0, "Recherche Windows"), (13, 1000, 0.0, 6.3, 0.0, 0.0, 0.0, "Horloge Windows"), (13, 1000, 0.1, 28.1, 0.0, 0.0, 0.0, "Gestion du réseau"), (19, 1000, 0.0, 11.2, 0.0, 0.0, 0.0, "Spouleur d'impression"), (13, 1000, 0.0, 8.8, 0.0, 0.0, 0.0, "Pare-feu Windows"),
        (20, 1005, 0.0, 19.6, 0.0, 0.0, 0.0, "Vacances.zip - Archives"),
    ];
    l.iter().enumerate().map(|(i, x)| {
        let (n, chemin) = (i as u32, PROGRAMMES[x.0].0);
        let nom = chemin.rsplit('\\').next().unwrap();
        let service = x.1 == 1000;
        let vital = matches!(x.0, 14..=18) && x.0 != 14;
        Proc {
            // De faux numéros, plus hauts que ceux de Windows, et une date qui n'existe pas : rien de vrai ne peut être visé.
            cle: Cle { pid: 1000 + n, cree: 1 + n as i64 },
            pere: x.1,
            nom: nom.into(),
            session: (x.1 != 1000 && i > 4) as u32,
            fils: 4 + n * 7 % 61,
            suspendu: false,
            cpu: vague(t, n, x.2) as f32,
            memoire: (vague(t / 9, n, x.3 * 0.1) + x.3 * 0.9).max(1.0) as u64 * M as u64 + 300_000 * n as u64,
            disque: vague(t, n + 3, x.4) * M,
            reseau: Some(vague(t, n + 5, x.5) * M),
            gpu: vague(t, n + 7, x.6).min(97.0) as f32,
            chemin: Some(Arc::new(PathBuf::from(chemin))),
            paquet: None,
            vital,
            ligne: Some(format!("\"{chemin}\"{}", if x.0 == 13 { " -k netsvcs -p" } else { "" }).into()),
            sid: Some(Arc::new(vec![if i < 5 || service { 1 } else { 2 }])),
            services: Arc::new(if service { vec![x.7.to_string()] } else { vec![] }),
            fenetres: if service || x.7.is_empty() { vec![] } else { vec![Fenetre { f: 0, titre: x.7.into(), figee: i == 33 }] },
        }
    }).collect()
}
fn perf(t: u32) -> Perf {
    Perf {
        cpu: vague(t, 1, 46.0).min(100.0) as f32,
        coeurs: (0..16).map(|c| vague(t, c * 3 + 2, if c % 5 == 0 { 78.0 } else { 14.0 + c as f64 * 3.0 }).min(100.0) as f32).collect(),
        total: 32 << 30,
        pris: ((14.2 + vague(t / 5, 3, 0.6)) * 1073741824.0) as u64,
        valide: 21 << 30,
        limite: 38 << 30,
        cache: 9 << 30,
        disques: vec![
            Disque { numero: 0, nom: "Exemple SSD 1 To".into(), lettres: "C:".into(), taille: 1_000_204_886_016, usage: vague(t, 4, 14.0) as f32, lu: vague(t, 5, 16.0) * M, ecrit: vague(t, 6, 5.0) * M },
            Disque { numero: 1, nom: "Exemple SSD 2 To".into(), lettres: "D:".into(), taille: 2_000_398_934_016, usage: vague(t, 9, 3.0) as f32, lu: vague(t, 8, 2.0) * M, ecrit: vague(t, 7, 0.4) * M },
        ],
        reseaux: vec![Reseau { id: 1, nom: "Ethernet".into(), materiel: "Carte réseau d'exemple".into(), recu: vague(t, 10, 5.2) * M, envoye: vague(t, 11, 1.1) * M, vitesse: 2_500_000_000 }],
        cartes: vec![Carte { luid: 7, nom: "Carte graphique d'exemple".into(), usage: vague(t, 12, 78.0).min(99.0) as f32, moteurs: vec![("3D".into(), vague(t, 12, 78.0).min(99.0) as f32), ("VideoDecode".into(), 4.0), ("Copy".into(), 2.0)], memoire: 7 << 30, total: 12 << 30, degres: Some(61.0 + (t % 3) as f32) }],
        nombre: 34,
        fils: 1086,
        prises: 25_314,
        depuis: 3 * 86_400 + 5 * 3600 + 1260 + t as u64,
    }
}
pub fn suivre(c: Arc<Consignes>, dire: impl Fn(Releve) + Send + 'static) {
    std::thread::spawn(move || {
        // Une minute de courbe tout de suite, puis au rythme choisi.
        for t in 0u32.. {
            if c.fin.load(Ordering::Relaxed) {
                return;
            }
            dire(Releve { procs: procs(t), perf: perf(t), premier: t == 0 });
            if t > 62 {
                std::thread::sleep(Duration::from_millis(c.rythme.load(Ordering::Relaxed) as u64));
            }
        }
    });
}
pub fn processeur() -> (String, u32, u32, u32) {
    ("Processeur d'exemple, 8 cœurs".into(), 3800, 8, 16)
}
pub fn compte(s: &[u8]) -> Option<String> {
    match s {
        [1] => Some("Système".into()),
        [2] => Some("Camille".into()),
        _ => None,
    }
}
/// Un carré de couleur, avec une forme claire dedans : aucune vraie marque.
pub fn fiche(p: &Path, cote: u32) -> Option<Lue> {
    let (i, x) = PROGRAMMES.iter().enumerate().find(|x| Path::new(x.1 .0) == p)?;
    let c = cote.max(8);
    let (w, rayon) = (c as f32, c as f32 * 0.26);
    let px = (0..c * c).map(|n| {
        let (px, py) = ((n % c) as f32 + 0.5, (n / c) as f32 + 0.5);
        let (dx, dy) = ((px - w / 2.0).abs() - (w / 2.0 - rayon - 0.5), (py - w / 2.0).abs() - (w / 2.0 - rayon - 0.5));
        let bord = rayon - dx.max(0.0).hypot(dy.max(0.0)) - dx.max(dy).min(0.0).max(-rayon) * 0.0;
        let a = (bord + 0.5).clamp(0.0, 1.0);
        let (u, v) = ((px / w - 0.5).abs(), (py / w - 0.5).abs());
        let dedans = match i % 4 {
            0 => (u * u + v * v).sqrt() < 0.22,
            1 => u < 0.09 && v < 0.28 || v < 0.09 && u < 0.28,
            2 => u + v < 0.28,
            _ => v < 0.24 && u < 0.24 && (py / w * 10.0) as u32 % 3 != 1,
        };
        let ton = 1.12 - 0.3 * py / w;
        let m = |s: u32| {
            let k = if dedans { 246.0 } else { ((x.3 >> s & 255) as f32 * ton).min(255.0) };
            (k * a + 0.5) as u32
        };
        ((a * 255.0 + 0.5) as u32) << 24 | m(16) << 16 | m(8) << 8 | m(0)
    }).collect();
    Some(Lue { nom: x.1.into(), editeur: x.2.into(), image: Some(Image { w: c, h: c, px }) })
}
pub fn entrees() -> Vec<Entree> {
    [(9, Source::CU, true, "--discret"), (4, Source::CU, false, ""), (7, Source::CU, true, "--fond"), (11, Source::LM, true, "/arriere-plan"), (12, Source::LM32, true, ""), (10, Source::DossierCU, true, ""), (3, Source::DossierLM, false, "")].into_iter().map(|(n, source, actif, mots)| {
        let p = PROGRAMMES[n];
        Entree { source, nom: p.1.into(), commande: format!("\"{}\" {mots}", p.0).trim().into(), fichier: Some(p.0.into()), paquet: None, actif, verrou: false }
    }).collect()
}
pub fn services() -> Vec<Service> {
    use Depart::*;
    [("Audiosrv", "Audio Windows", 1023, Auto), ("Dnscache", "Client DNS", 1024, Auto), ("EventLog", "Journal d'événements Windows", 1025, Auto), ("wuauserv", "Windows Update", 1026, Manuel), ("Themes", "Thèmes", 1027, Auto), ("WSearch", "Recherche Windows", 1028, AutoDiffere), ("W32Time", "Horloge Windows", 1029, Manuel), ("netprofm", "Gestion du réseau", 1030, Manuel), ("Spooler", "Spouleur d'impression", 1031, Auto), ("mpssvc", "Pare-feu Windows", 1032, Auto), ("Fax", "Télécopie", 0, Manuel), ("RemoteRegistry", "Registre à distance", 0, Coupe), ("bthserv", "Prise en charge du Bluetooth", 0, Manuel), ("BITS", "Transfert intelligent en arrière-plan", 0, AutoDiffere), ("SynchroExemple", "Synchronisation des fichiers", 1016, Auto)].into_iter().map(|(nom, affichage, pid, depart)| Service { nom: nom.into(), affichage: affichage.into(), etat: if pid == 0 { Etat::Arrete } else { Etat::EnMarche }, pid, depart, arretable: pid != 0 }).collect()
}
