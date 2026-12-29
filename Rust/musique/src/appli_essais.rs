//! Les essais de la logique et des clics, sans fenêtre et sans Internet.
use super::*;
use crate::demo;
use std::sync::mpsc::Receiver;
use windows::Win32::UI::Input::KeyboardAndMouse::*;

fn neuve() -> (Appli, Receiver<Nouvelle>) {
    let (m, de) = Messager::nouveau(HWND::default());
    let mut a = Appli::nouvelle(HWND::default(), 1.0, std::env::temp_dir().join("opti-musique-aucun-dossier"), Reglages::default(), m).unwrap();
    a.sur_place = true;
    (a, de)
}
fn en_demo() -> Appli {
    let mut a = neuve().0;
    a.faire(Geste::Demo);
    a
}
fn peindre(a: &mut Appli, z: R) {
    a.peindre(RECT { left: z.x as i32, top: z.y as i32, right: z.droite() as i32, bottom: z.bas() as i32 }).unwrap();
}
fn tout_peindre(a: &mut Appli) {
    let z = a.fenetre();
    peindre(a, z);
}
fn clic(a: &mut Appli, x: f32, y: f32) {
    a.appuyer(x, y);
    a.relacher(x, y);
}
fn milieu(a: &Appli, g: &Geste) -> (f32, f32) {
    let z = a.zones.iter().rev().find(|z| z.geste == *g).unwrap_or_else(|| panic!("{g:?} n'est pas à l'écran")).r;
    (z.x + z.w / 2.0, z.y + z.h / 2.0)
}
fn titre(uri: &str, artistes: &str) -> Titre {
    Titre { uri: uri.into(), nom: format!("T {uri}").as_str().into(), artistes: artistes.into(), duree: 200_000, ..Default::default() }
}

/// Redessiner la barre d'avancement ne doit rien enlever à ce qui se clique ailleurs.
#[test]
fn cliquer_apres_un_dessin_partiel() {
    let mut a = en_demo();
    a.poser_scene(demo::liste("demo:playlist:0"), 1, 30_000);
    let pages = [Page::Accueil, Page::Liste("demo:playlist:1".into()), Page::Liste("demo:artiste:1".into()), Page::Modules, Page::Egaliseur];
    let zones = |a: &Appli| a.zones.iter().map(|z| (z.geste.clone(), z.r)).collect::<Vec<_>>();
    for p in pages {
        for panneau in [None, Some(Panneau::File), Some(Panneau::Paroles)] {
            a.aller(p.clone());
            a.panneau = panneau;
            if panneau == Some(Panneau::File) && a.file.ajoutes().is_empty() {
                (0..2).for_each(|n| a.file.ajouter(titre(&format!("demo:{n}"), "X")));
            }
            tout_peindre(&mut a);
            let avant = zones(&a);
            let z = a.z_progres;
            peindre(&mut a, z);
            assert!(avant.len() > 15 && zones(&a) == avant, "{p:?}, {panneau:?} : {} zones, puis {}", avant.len(), a.zones.len());
        }
    }
    // Pour de vrai : la seconde passe, puis un clic sur une carte, sur la suite et sur « Retirer ».
    a.aller(Page::Accueil);
    a.panneau = Some(Panneau::File);
    let z = a.z_progres;
    peindre(&mut a, z);
    let (x, y) = milieu(&a, &Geste::Retirer(1));
    clic(&mut a, x, y);
    assert_eq!(a.file.ajoutes().len(), 1);
    let voulu = a.file.suite(3).nth(1).map(|(n, t)| (n, t.uri.clone())).unwrap();
    tout_peindre(&mut a);
    peindre(&mut a, z);
    let (x, y) = milieu(&a, &Geste::Sauter(voulu.0));
    clic(&mut a, x, y);
    assert_eq!(a.file.actuel().unwrap().uri, voulu.1);
    let carte = Geste::Aller(Page::Liste(a.playlists[1].uri.clone()));
    let (x, y) = milieu(&a, &carte);
    clic(&mut a, x, y);
    assert_eq!(a.page, Page::Liste("demo:playlist:1".into()));
}
/// Des pochettes plus lourdes que la limite : demandées une fois, et plus jamais.
#[test]
fn les_pochettes_visibles_ne_se_chassent_pas() {
    let mut a = en_demo();
    a.images.budget = 1;
    let mut tours = 0;
    loop {
        tout_peindre(&mut a);
        if !a.charger_images() {
            break;
        }
        tours += 1;
        assert!(tours < 4, "elles se redemandent sans fin");
    }
    assert!(a.images.poids > 1);
    a.aller(Page::Egaliseur);
    a.playlists.clear();
    tout_peindre(&mut a);
    assert_eq!(a.images.poids, 0, "une autre page : elles s'en vont");
}
#[test]
fn une_touche_restee_enfoncee() {
    let mut a = en_demo();
    a.poser_scene(demo::liste("demo:playlist:0"), 1, 30_000);
    let f = HWND::default();
    a.clavier(VK_SPACE, false, f);
    assert_eq!(a.etat, Etat::Pause);
    a.clavier(VK_SPACE, true, f);
    assert_eq!(a.etat, Etat::Pause, "elle ne clignote pas");
    let v = a.reglages.volume;
    a.clavier(VK_M, false, f);
    a.clavier(VK_M, true, f);
    assert_eq!(a.reglages.volume, 0.0);
    a.clavier(VK_M, false, f);
    assert_eq!(a.reglages.volume, v);
    a.apres.clear();
    a.clavier(VK_F11, true, f);
    assert!(a.apres.is_empty());
    let p = a.position();
    a.clavier(VK_RIGHT, true, f);
    assert_eq!(a.position(), p + 5000, "avancer, si");
}
/// Les deux boutons de Windows ne s'inversent pas.
#[test]
fn lecture_et_pause_distinctes() {
    let mut a = en_demo();
    a.poser_scene(demo::liste("demo:playlist:0"), 1, 30_000);
    for (g, e) in [(Geste::Reprise, Etat::Joue), (Geste::Pause, Etat::Pause), (Geste::Pause, Etat::Pause), (Geste::Reprise, Etat::Joue), (Geste::Lire, Etat::Pause), (Geste::Lire, Etat::Joue)] {
        a.faire(g);
        assert_eq!(a.etat, e);
    }
}
/// Plus d'appareil de son : l'heure s'arrête, puis repart de là.
#[test]
fn l_heure_suit_le_son() {
    let mut a = en_demo();
    a.poser_scene(demo::liste("demo:playlist:0"), 1, 30_000);
    let n = a.numero;
    a.recevoir(Nouvelle::Son(n, Dit::Attend(41_000)));
    std::thread::sleep(Duration::from_millis(30));
    assert_eq!((a.position(), a.etat), (41_000, Etat::Charge));
    a.recevoir(Nouvelle::Son(n, Dit::Joue(41_200)));
    std::thread::sleep(Duration::from_millis(30));
    assert!(a.etat == Etat::Joue && (41_220..42_000).contains(&a.position()));
    a.en_pause();
    a.recevoir(Nouvelle::Son(n, Dit::Attend(45_000)));
    assert_eq!((a.position(), a.etat), (45_000, Etat::Pause), "une pause reste une pause");
}
#[test]
fn reduire_ne_perd_rien() {
    let mut a = en_demo();
    a.champ = "pluie".into();
    a.lancer_recherche();
    let n = a.liste_page().unwrap().titres.len();
    assert!(n > 0);
    a.aller(Page::Liste("demo:playlist:1".into()));
    a.faire(Geste::Retour);
    a.poser_scene(demo::liste("demo:playlist:0"), 1, 30_000);
    let avant = a.couleurs_de.clone();
    a.cacher(true);
    a.poser_scene(demo::liste("demo:playlist:0"), 2, 0);
    assert_eq!(a.images.poids, 0, "rien n'est chargé tant qu'on ne voit rien");
    a.cacher(false);
    assert_eq!(a.liste_page().map(|l| l.titres.len()), Some(n), "les résultats sont encore là");
    let ici = a.file.actuel().unwrap().pochette.clone();
    assert!(a.couleurs_de == ici && ici != avant, "les couleurs sont celles du titre d'aujourd'hui");
    // Même jetée pour gagner de la place, une recherche se refait quand on y revient.
    a.aller(Page::Accueil);
    a.listes.clear();
    a.faire(Geste::Retour);
    assert_eq!(a.liste_page().map(|l| l.titres.len()), Some(n));
}
#[test]
fn la_page_ouverte_n_est_jamais_jetee() {
    let mut a = en_demo();
    a.faire(Geste::Economie);
    a.aller(Page::Liste("demo:playlist:1".into()));
    for n in 0..5 {
        a.ranger(Liste { uri: format!("autre:{n}").into(), ..Default::default() });
        assert!(a.liste_page().is_some() && a.listes.len() == 2 && *a.listes[1].uri == *format!("autre:{n}"));
    }
}
fn dossier(n: &str, noms: &[&str]) -> PathBuf {
    let d = std::env::temp_dir().join(format!("opti-musique-appli-{n}-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    noms.iter().for_each(|f| crate::lecteur::essais::wav(&d.join(f), 100));
    d
}
fn recevoir_tout(a: &mut Appli, de: &Receiver<Nouvelle>) {
    while let Ok(n) = de.recv_timeout(Duration::from_millis(if a.fichiers.attend { 8000 } else { 300 })) {
        a.recevoir(n);
    }
    assert!(!a.fichiers.attend);
}
#[test]
fn chercher_avant_d_ouvrir_ses_fichiers() {
    let d = dossier("cherche", &["Pluie fine.wav", "Soleil.wav"]);
    let (mut a, de) = neuve();
    a.reglages.dossier = Some(d.clone());
    a.page = Page::Accueil;
    let noms = |a: &Appli| a.liste_page().unwrap().titres.iter().map(|t| t.nom.to_string()).collect::<Vec<_>>();
    a.champ = "PLUIE".into();
    a.lancer_recherche();
    assert!(a.liste_page().unwrap().attend, "« Chargement », pas « Rien trouvé »");
    recevoir_tout(&mut a, &de);
    assert!(noms(&a) == ["Pluie fine"] && !a.liste_page().unwrap().attend);
    a.champ = "soleil".into();
    a.lancer_recherche();
    assert_eq!(noms(&a), ["Soleil"]);
    a.champ = "neige".into();
    a.lancer_recherche();
    assert!(noms(&a).is_empty() && !a.liste_page().unwrap().attend);
    std::fs::remove_dir_all(&d).unwrap();
}
#[test]
fn deux_dossiers_ne_se_melangent_pas() {
    let noms: Vec<String> = (0..90).map(|n| format!("un {n:02}.wav")).collect();
    let (d, e) = (dossier("un", &noms.iter().map(|s| s.as_str()).collect::<Vec<_>>()), dossier("deux", &["deux.wav"]));
    let (mut a, de) = neuve();
    a.reglages.dossier = Some(d.clone());
    a.aller(Page::Fichiers);
    // Le premier morceau du premier dossier est déjà là quand on en choisit un autre.
    let n = de.recv_timeout(Duration::from_secs(8)).unwrap();
    a.recevoir(n);
    assert_eq!(a.fichiers.titres.len(), 40);
    a.reglages.dossier = Some(e.clone());
    a.regarder_fichiers();
    // La suite du premier, arrivée avant celle du deuxième.
    a.recevoir(Nouvelle::Fichiers(1, vec![titre("fichier:un", "")], true));
    assert!(a.fichiers.titres.is_empty() && a.fichiers.attend);
    recevoir_tout(&mut a, &de);
    assert_eq!(a.fichiers.titres.iter().map(|t| &*t.nom).collect::<Vec<_>>(), ["deux"]);
    std::fs::remove_dir_all(&d).unwrap();
    std::fs::remove_dir_all(&e).unwrap();
}
/// Sans artiste ou fenêtre réduite, rien n'est demandé au site des paroles.
#[test]
fn paroles_discretes() {
    let (mut a, de) = neuve();
    a.page = Page::Accueil;
    a.reglages.allumes[Module::Paroles as usize] = true;
    a.panneau = Some(Panneau::Paroles);
    a.file.poser("x", "x", vec![titre(r"fichier:C:\Mon journal.mp3", ""), titre(r"fichier:C:\b.mp3", "Quelqu'un")], Some(0));
    a.chercher_paroles();
    assert!(matches!(&a.paroles, Some((_, Err(_)))));
    a.cachee = true;
    a.file.avancer(true);
    a.chercher_paroles();
    assert!(de.recv_timeout(Duration::from_millis(200)).is_err() && a.paroles_demandees.ends_with("journal.mp3"), "rien n'est parti");
}
/// Un fichier de ce PC continue après « Se déconnecter », et ça se voit.
#[test]
fn deconnecter_pendant_un_fichier() {
    let mut a = neuve().0;
    (a.compte, a.reglages.compte, a.page) = (Compte::Connecte("x".into()), true, Page::Modules);
    a.file.poser("fichiers", "Musique", vec![titre(r"fichier:C:\a.mp3", "A"), titre(r"fichier:C:\b.mp3", "B")], Some(0));
    a.file.ajouter(titre("spotify:track:1", "S"));
    a.etat = Etat::Joue;
    a.faire(Geste::Deconnecter);
    assert_eq!((&a.compte, &a.page, a.etat, a.reglages.compte), (&Compte::Aucun, &Page::Accueil, Etat::Joue, false));
    assert!(a.file.actuel().unwrap().uri.ends_with("a.mp3") && a.file.ajoutes().is_empty());
    tout_peindre(&mut a);
    milieu(&a, &Geste::Lire);
}
/// Le jeton de la dernière fois peut s'effacer sans se reconnecter d'abord.
#[test]
#[cfg(feature = "spotify")]
fn effacer_un_jeton_garde() {
    let mut a = neuve().0;
    (a.compte, a.reglages.compte) = (Compte::Garde, true);
    a.aller(Page::Modules);
    tout_peindre(&mut a);
    a.defiler(0.0, 1e6);
    tout_peindre(&mut a);
    let (x, y) = milieu(&a, &Geste::Deconnecter);
    clic(&mut a, x, y);
    assert_eq!((&a.compte, &a.page, a.reglages.compte), (&Compte::Aucun, &Page::Connexion, false));
}
/// La version livrée : rien à l'écran ne mène à Spotify, sauf de quoi effacer une ancienne connexion.
#[test]
#[cfg(not(feature = "spotify"))]
fn rien_ne_mene_a_spotify() {
    let (mut a, _nouvelles) = neuve();
    a.donnees = std::env::temp_dir().join(format!("opti-musique-ancienne-{}", std::process::id()));
    std::fs::create_dir_all(&a.donnees).unwrap();
    // Les réglages d'une version d'avant, connectée.
    (a.reglages.compte, a.reglages.officiel) = (true, true);
    assert_eq!(a.page, Page::Accueil);
    a.taille = (1180.0, 3000.0);
    for p in [Page::Accueil, Page::Fichiers, Page::Recherche, Page::Modules, Page::Egaliseur] {
        a.aller(p.clone());
        tout_peindre(&mut a);
        let interdits: Vec<_> = a.zones.iter().map(|z| z.geste.clone()).filter(|g| matches!(g, Geste::Aller(Page::Connexion | Page::Soloist) | Geste::Moteur(_) | Geste::Reprendre | Geste::Deconnecter | Geste::Soloist(_) | Geste::Qualite(_))).collect();
        assert!(interdits.is_empty(), "{p:?} : {interdits:?}");
    }
    std::fs::write(a.donnees.join("musique-compte.bin"), b"ancien").unwrap();
    assert!(crate::coffre::existe(&a.donnees));
    a.aller(Page::Modules);
    tout_peindre(&mut a);
    let (x, y) = milieu(&a, &Geste::Deconnecter);
    clic(&mut a, x, y);
    assert!(!crate::coffre::existe(&a.donnees) && a.page == Page::Accueil && !a.reglages.compte);
    std::fs::remove_dir_all(&a.donnees).unwrap();
}

/// Avec Soloist prêt, et deux titres de Spotify.
fn officielle() -> (Appli, impl FnMut() -> Vec<Ordre>) {
    let mut a = neuve().0;
    let (o, e) = Officiel::d_essai();
    (a.officiel, a.etape, a.page) = (Some(o), Etape::Pret, Page::Accueil);
    (a.compte, a.reglages.compte, a.reglages.officiel) = (Compte::Connecte("x".into()), true, true);
    a.file.poser("spotify:playlist:x", "X", vec![titre("spotify:track:1", "A"), titre("spotify:track:2", "B")], Some(0));
    (a, e)
}
fn son(a: &mut Appli, d: Dit) {
    let n = a.numero;
    a.recevoir(Nouvelle::Son(n, d));
}
fn ordres(v: Vec<Ordre>) -> Vec<Demande> {
    v.into_iter().filter_map(|o| if let Ordre::Lecture(d) = o { Some(d) } else { None }).collect()
}
/// Les mêmes boutons et la même file avec Soloist.
#[test]
fn soloist_comme_l_autre() {
    let (mut a, mut e) = officielle();
    a.lancer(0, false, Duration::ZERO);
    let n = a.numero;
    assert!(matches!(&ordres(e())[..], [Demande::Jouer { numero, uri, debut: 0, en_pause: false, .. }] if *numero == n && &**uri == "spotify:track:1"));
    son(&mut a, Dit::Joue(100_000));
    assert_eq!(a.etat, Etat::Joue);
    a.faire(Geste::Lire);
    a.faire(Geste::Lire);
    a.aller_a(150_000);
    a.volume(0.25);
    assert_eq!(e(), [Ordre::Lecture(Demande::Pause(true)), Ordre::Lecture(Demande::Pause(false)), Ordre::Lecture(Demande::Aller(150_000)), Ordre::Volume(25)]);
    a.recevoir(Nouvelle::Bientot(n));
    assert_eq!(ordres(e()), [Demande::Preparer("spotify:track:2".into())]);
    // Fini bien avant l'heure, parce qu'on a passé le titre dans l'application Spotify : ce n'est pas une coupure.
    son(&mut a, Dit::Fini);
    assert!(matches!(&ordres(e())[..], [Demande::Jouer { uri, .. }] if &**uri == "spotify:track:2"));
    son(&mut a, Dit::Joue(199_000));
    son(&mut a, Dit::Fini);
    assert_eq!((a.etat, ordres(e())), (Etat::Arret, vec![Demande::Arreter(Duration::ZERO)]), "la fin de la liste, sans attendre");
    // Mis en pause et relancé depuis là-bas.
    a.lancer(0, false, Duration::ZERO);
    son(&mut a, Dit::Joue(10_000));
    son(&mut a, Dit::Pause(12_000));
    assert_eq!((a.etat, a.position()), (Etat::Pause, 12_000));
    son(&mut a, Dit::Reprend(12_500));
    assert!(a.etat == Etat::Joue && (12_500..13_000).contains(&a.position()));
    a.recevoir(Nouvelle::Volume(0.8));
    assert_eq!(a.reglages.volume, 0.8);
    assert!(!e().iter().any(|o| matches!(o, Ordre::Volume(_))), "pas renvoyé d'où il vient");
}
/// Rien ne se mélange à un titre de Spotify, quel que soit le moteur ; entre deux fichiers, le fondu reste.
#[test]
fn le_fondu_seulement_entre_fichiers() {
    let (mut a, _e) = officielle();
    a.reglages.allumes[Module::Fondu as usize] = true;
    let (s, f, h) = (titre("spotify:track:1", "A"), titre(r"fichier:C:\a.mp3", "A"), titre(r"fichier:C:\b.mp3", "B"));
    for officiel in [true, false] {
        a.reglages.officiel = officiel;
        for (v, voulu) in [([&s, &s], 0), ([&s, &f], 0), ([&f, &s], 0), ([&f, &h], 6000)] {
            a.file.poser("x", "x", v.map(|t| t.clone()).to_vec(), Some(0));
            assert_eq!(a.fondu(), voulu, "{} puis {}", v[0].uri, v[1].uri);
        }
    }
}
const ID: &str = "4uLU6hMCjMI75M1A2tKUQC";
/// D'où vient chaque titre, et le chemin vers Spotify : ouvert seulement au clic.
#[test]
fn ouvrir_dans_spotify() {
    let (mut a, _e) = officielle();
    let uri = |g: &str| Mot::from(format!("spotify:{g}:{ID}"));
    let x = Titre { album_uri: uri("album"), ..titre(&uri("track"), "A") };
    a.ranger(Liste { uri: uri("playlist"), nom: "P".into(), titres: vec![x.clone(), titre(r"fichier:C:\a.mp3", "B")], ..Default::default() });
    a.playlists = vec![Carte { uri: uri("playlist"), nom: "P".into(), ..Default::default() }];
    a.file.poser("x", "x", vec![x], Some(0));
    a.aller(Page::Liste(uri("playlist")));
    a.taille = (1180.0, 760.0);
    tout_peindre(&mut a);
    // Le titre en cours, puis la playlist ouverte.
    for g in ["track", "playlist"] {
        let (x, y) = milieu(&a, &Geste::DansSpotify(uri(g)));
        assert!(a.apres.is_empty());
        clic(&mut a, x, y);
        assert_eq!(std::mem::take(&mut a.apres), [Apres::Ouvrir(format!("https://open.spotify.com/{g}/{ID}"))]);
    }
    // Fenêtre étroite, avec la suite ouverte : le lien de la playlist reste dans la page.
    (a.taille, a.panneau) = ((760.0, 560.0), Some(Panneau::File));
    tout_peindre(&mut a);
    let (x, y) = milieu(&a, &Geste::DansSpotify(uri("playlist")));
    assert_eq!(a.trouver(x, y).unwrap().geste, Geste::DansSpotify(uri("playlist")));
    (a.taille, a.panneau) = ((1180.0, 760.0), None);
    tout_peindre(&mut a);
    // Les menus : un titre, un fichier de ce PC, une playlist et l'album du titre en cours.
    let lien = |a: &Appli| a.menu.as_ref().unwrap().lignes.iter().find_map(|l| if let Geste::DansSpotify(u) = &l.1 { Some(u.clone()) } else { None });
    for (sous, voulu) in [(Geste::Jouer(0), Some(uri("track"))), (Geste::Jouer(1), None), (Geste::Aller(Page::Liste(uri("playlist"))), Some(uri("playlist"))), (Geste::Aller(Page::Liste(uri("album"))), Some(uri("album")))] {
        a.menu = None;
        let z = a.zones.iter().find(|z| z.geste == sous).unwrap().r;
        let g = a.menu_sous((z.x + 3.0, z.y + 3.0)).unwrap();
        a.faire(g);
        assert_eq!(lien(&a), voulu, "{sous:?}");
    }
    assert!(a.apres.is_empty());
    // Partout où il se voit, sans rien pour un fichier de ce PC.
    a.menu = None;
    for f in [Forme::Mini, Forme::Cinema] {
        a.forme = f;
        tout_peindre(&mut a);
        milieu(&a, &Geste::DansSpotify(uri("track")));
    }
    a.file.poser("x", "x", vec![titre(r"fichier:C:\a.mp3", "B")], Some(0));
    tout_peindre(&mut a);
    assert!(!a.zones.iter().any(|z| matches!(z.geste, Geste::DansSpotify(_))));
}
#[test]
fn les_coins_des_pochettes() {
    use crate::pages::coins;
    let s = "image:300=ab";
    assert_eq!([coins(s, 40.0, 9.0), coins(s, 88.0, 14.0), coins(s, 163.0, 14.0), coins(s, 500.0, 28.0)], [4.0, 4.0, 8.0, 8.0]);
    assert_eq!((coins(s, 160.0, 80.0), coins(r"fichier:C:\a.mp3", 40.0, 9.0)), (80.0, 9.0), "un artiste reste rond, un fichier garde nos coins");
}
#[test]
fn choisi_dans_l_application_spotify() {
    let (mut a, mut e) = officielle();
    let v = Voix::nouvelle(Duration::ZERO);
    a.file.poser("x", "x", vec![titre(r"fichier:C:\a.mp3", "A")], Some(0));
    (a.voix, a.etat) = (Some(v.clone()), Etat::Joue);
    a.recevoir(Nouvelle::Ailleurs(titre("spotify:track:9", "Z")));
    assert!(v.ordres().arret, "le fichier se tait");
    let n = a.numero;
    assert_eq!(e(), [Ordre::Suivre(n, "spotify:track:9".into())], "rien n'arrête celui qui commence");
    son(&mut a, Dit::Joue(1000));
    assert!(a.etat == Etat::Joue && &*a.file.actuel().unwrap().uri == "spotify:track:9");
    a.suivant();
    a.precedent();
    assert_eq!(e(), [Ordre::Passer(true), Ordre::Passer(false)], "la suite est chez Spotify");
    a.file.ajouter(titre("spotify:track:2", "B"));
    a.recevoir(Nouvelle::Bientot(n));
    a.suivant();
    assert!(matches!(&ordres(e())[..], [Demande::Preparer(u), Demande::Jouer { uri, .. }] if u == uri), "sauf ce qui a été ajouté ici");
}
/// Pas encore mis en route : dit une fois, avec un bouton, sans sauter un seul titre.
#[test]
fn soloist_a_mettre_en_route() {
    let mut a = neuve().0;
    (a.compte, a.page) = (Compte::Connecte("x".into()), Page::Accueil);
    assert!(a.reglages.officiel, "conseillé d'office");
    a.file.poser("spotify:playlist:x", "X", vec![titre("spotify:track:1", "A"), titre("spotify:track:2", "B")], Some(0));
    a.lancer(0, false, Duration::ZERO);
    assert_eq!((a.etat, &*a.file.actuel().unwrap().uri), (Etat::Arret, "spotify:track:1"));
    tout_peindre(&mut a);
    let (x, y) = milieu(&a, &Geste::Aller(Page::Soloist));
    clic(&mut a, x, y);
    assert!(a.page == Page::Soloist && a.avis.is_none());
    tout_peindre(&mut a);
    tout_peindre(&mut a);
    for g in [Pas::Prendre, Pas::PageOfficielle, Pas::Fichier, Pas::PageCle] {
        milieu(&a, &Geste::Soloist(g));
    }
    let non = [Geste::Soloist(Pas::Coller), Geste::Soloist(Pas::Demarrer), Geste::Soloist(Pas::Oublier)];
    assert!(!a.zones.iter().any(|z| non.contains(&z.geste)), "une étape après l'autre");
    // Les pages de Spotify s'ouvrent dans le navigateur, seulement au clic, et seulement ces deux-là.
    a.faire(Geste::Soloist(Pas::PageOfficielle));
    a.faire(Geste::Soloist(Pas::PageCle));
    assert_eq!(a.apres, ["https://developer.spotify.com/documentation/soloist/reference/downloads-and-updates", "https://developer.spotify.com/dashboard/soloist"].map(|p| Apres::Ouvrir(p.into())));
}
/// La clé : cachée, bornée, et partie de la mémoire dès qu'on la donne ou qu'on quitte la page.
#[test]
fn ecrire_sa_cle() {
    let (mut a, mut e) = officielle();
    a.jalons = [true, false, false];
    a.page = Page::Soloist;
    tout_peindre(&mut a);
    let (x, y) = milieu(&a, &Geste::Cle);
    clic(&mut a, x, y);
    assert_eq!(a.focus, Some(Geste::Cle));
    let place = a.cle.as_ptr();
    a.ecrire_cle("abc é-DEF\n");
    assert_eq!(a.cle, b"abc-DEF");
    a.clavier(VK_M, false, HWND::default());
    assert!(a.reglages.volume > 0.0, "une lettre n'est pas un raccourci");
    a.clavier(VK_BACK, false, HWND::default());
    tout_peindre(&mut a);
    a.clavier(VK_RETURN, false, HWND::default());
    assert_eq!(e(), [Ordre::Cle(Cle::nouvelle(b"abc-DE").unwrap())]);
    assert!(a.cle.is_empty() && a.focus.is_none());
    a.ecrire_cle(&"x".repeat(9000));
    assert_eq!((a.cle.len(), a.cle.as_ptr()), (4096, place), "jamais recopiée ailleurs");
    a.aller(Page::Accueil);
    assert!(a.cle.is_empty() && unsafe { std::slice::from_raw_parts(place, 4096) }.iter().all(|c| *c == 0));
}
/// Sa version s'arrête bientôt, puis s'est arrêtée : dit avant, avec le bouton pour la suivante.
#[test]
fn quatre_vingt_dix_jours() {
    let jour = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() / 86_400;
    let v = |age: u64| Some(Version { nom: "2.1.0".into(), faite: (jour - age) * 86_400 });
    let (mut a, _e) = officielle();
    a.recevoir(Nouvelle::Soloist(Etape::Demarre, v(10)));
    a.recevoir(Nouvelle::Soloist(Etape::Pret, v(10)));
    assert!(a.avis.is_none() && a.bientot_finie().is_none());
    a.recevoir(Nouvelle::Soloist(Etape::Demarre, v(80)));
    a.recevoir(Nouvelle::Soloist(Etape::Pret, v(80)));
    assert!(matches!(a.bientot_finie(), Some(8..=10)) && a.avis.take().unwrap().boutons[0].1 == Geste::Soloist(Pas::Prendre));
    a.recevoir(Nouvelle::Soloist(Etape::Pret, v(80)));
    assert!(a.avis.is_none(), "une seule fois");
    a.lancer(0, false, Duration::ZERO);
    a.recevoir(Nouvelle::Soloist(Etape::Souci(Panne::Expire, "x".into()), v(91)));
    son(&mut a, Dit::Coupe("x".into()));
    assert!(a.etat == Etat::Arret && a.avis.as_ref().unwrap().boutons[0].1 == Geste::Soloist(Pas::Prendre) && a.bulle.is_empty());
    assert_eq!(&*a.file.actuel().unwrap().uri, "spotify:track:1");
}
/// Égaliseur et fondu : expliqués, et toujours là pour les fichiers de ce PC.
#[test]
#[cfg(feature = "spotify")]
fn les_modules_avec_soloist() {
    let (mut a, _e) = officielle();
    a.aller(Page::Modules);
    a.taille = (1180.0, 3000.0);
    tout_peindre(&mut a);
    for g in [Geste::Module(Module::Egaliseur), Geste::Module(Module::Fondu), Geste::Moteur(true), Geste::Aller(Page::Soloist)] {
        milieu(&a, &g);
    }
    assert!(!a.zones.iter().any(|z| matches!(z.geste, Geste::Qualite(_))), "c'est lui qui la choisit");
    a.faire(Geste::Module(Module::Egaliseur));
    assert!(a.reglages.allume(Module::Egaliseur));
}

#[cfg(feature = "spotify")]
mod avec_spotify {
    use super::*;
    use crate::spotify::Espion;

    /// Connecté, avec deux titres de Spotify puis un fichier de ce PC à la main.
    fn liee() -> (Appli, Espion) {
        let mut a = neuve().0;
        let (l, e) = Lien::d_essai();
        a.lien = Some(l);
        (a.compte, a.reglages.compte, a.page) = (Compte::Connecte("x".into()), true, Page::Accueil);
        a.reglages.officiel = false;
        a.file.poser("spotify:playlist:x", "X", vec![titre("spotify:track:1", "A"), titre("spotify:track:2", "B")], Some(0));
        (a, e)
    }
    /// La clé refusée : arrêt net sur ce titre, et un clic pour l'autre moteur, qui reprend au même endroit.
    #[test]
    fn la_cle_refusee() {
        let (mut a, mut e) = liee();
        let (o, mut s) = Officiel::d_essai();
        (a.officiel, a.etape) = (Some(o), Etape::Repos);
        a.lancer(42_000, false, D0);
        e.demandes();
        son(&mut a, Dit::Refus);
        assert_eq!((a.etat, &*a.file.actuel().unwrap().uri, e.demandes()), (Etat::Arret, "spotify:track:1", vec![Demande::Arreter(D0)]), "aucun titre sauté");
        assert_eq!(a.position(), 42_000);
        tout_peindre(&mut a);
        let (x, y) = milieu(&a, &Geste::Moteur(true));
        clic(&mut a, x, y);
        assert!(a.reglages.officiel && a.avis.is_none());
        assert!(matches!(&ordres(s())[..], [Demande::Jouer { debut: 42_000, uri, .. }] if &**uri == "spotify:track:1"));
        // Et retour : Soloist s'arrête, librespot reprend la main au même endroit.
        son(&mut a, Dit::Joue(50_000));
        a.faire(Geste::Moteur(false));
        assert!(a.officiel.is_none() && a.etat == Etat::Arret && (50_000..51_000).contains(&a.position()));
        a.sur_place = false;
        a.lire_ou_pause();
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { debut: 50_000..51_000, .. }]));
    }
    fn joue(a: &mut Appli, ms: u32) {
        let n = a.numero;
        a.recevoir(Nouvelle::Son(n, Dit::Joue(ms)));
    }
    fn fini(a: &mut Appli) {
        let n = a.numero;
        a.recevoir(Nouvelle::Son(n, Dit::Fini));
    }
    const D0: Duration = Duration::ZERO;

    #[test]
    fn double_clic_sur_se_connecter() {
        let mut a = neuve().0;
        let (l, mut e) = Lien::d_essai();
        a.lien = Some(l);
        tout_peindre(&mut a);
        let (x, y) = milieu(&a, &Geste::Connecter);
        for _ in 0..2 {
            clic(&mut a, x, y);
            tout_peindre(&mut a);
        }
        assert_eq!((&a.compte, e.demandes()), (&Compte::EnCours, vec![Demande::Connecter(true)]));
        // Plus tard, « Annuler » annule ; ce qui arrive ensuite ne compte plus.
        a.clic = None;
        clic(&mut a, x, y);
        assert_eq!((&a.compte, e.demandes()), (&Compte::Aucun, vec![Demande::Annuler]));
        a.recevoir(Nouvelle::Compte(Compte::Connecte("x".into())));
        a.recevoir(Nouvelle::Playlists(vec![Carte::default()]));
        assert!(a.compte == Compte::Aucun && a.playlists.is_empty() && !a.reglages.compte);
    }
    /// Internet coupé au milieu d'un titre : librespot annonce une fin. On reste dessus, et on reprend là.
    #[test]
    fn une_fin_trop_tot() {
        let (mut a, mut e) = liee();
        a.sur_place = false;
        a.lancer(0, false, D0);
        joue(&mut a, 60_000);
        e.demandes();
        fini(&mut a);
        assert_eq!((a.etat, a.position() / 1000, &*a.file.actuel().unwrap().uri), (Etat::Arret, 60, "spotify:track:1"));
        assert!(!a.bulle.is_empty() && e.demandes() == [Demande::Arreter(D0)]);
        a.lire_ou_pause();
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { debut: 60_000..61_000, uri, .. }] if &**uri == "spotify:track:1"));
        // Même chose quand le titre ne peut pas se charger parce que tout est coupé.
        let n = a.numero;
        a.recevoir(Nouvelle::Son(n, Dit::Coupe("coupé".into())));
        assert_eq!((a.etat, a.position() / 1000, &*a.file.actuel().unwrap().uri), (Etat::Arret, 60, "spotify:track:1"));
        a.recevoir(Nouvelle::Son(n, Dit::Joue(5)));
        assert_eq!(a.etat, Etat::Arret, "un mot en retard ne relance rien");
        // Relancé, il finit encore au même endroit : c'était sa vraie fin, et la suite se joue.
        a.lire_ou_pause();
        joue(&mut a, 60_500);
        e.demandes();
        fini(&mut a);
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { debut: 0, uri, .. }] if &**uri == "spotify:track:2"));
    }
    /// La vraie fin : sans trou entre deux titres de Spotify, et sans couper la dernière demi-seconde du dernier.
    #[test]
    fn la_derniere_demi_seconde() {
        let (mut a, mut e) = liee();
        a.lancer(0, false, D0);
        joue(&mut a, 199_600);
        e.demandes();
        fini(&mut a);
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { uri, .. }] if &**uri == "spotify:track:2"));
        joue(&mut a, 199_600);
        fini(&mut a);
        assert!(e.demandes().is_empty() && a.etat == Etat::Joue, "la réserve se finit");
        a.minuterie(T_FIN);
        assert_eq!((a.etat, a.position(), e.demandes()), (Etat::Arret, 0, vec![Demande::Arreter(D0)]));
    }
    /// De Spotify vers un fichier, puis l'inverse : le titre qui part baisse, et se tait dès la pause.
    #[test]
    fn jamais_de_fondu_avec_spotify() {
        let six = Duration::from_secs(6);
        let (mut a, mut e) = liee();
        a.file.ajouter(titre(r"fichier:C:\a.mp3", "A"));
        a.lancer(0, false, D0);
        joue(&mut a, 194_000);
        e.demandes();
        assert!(a.file.avancer(false));
        a.lancer(0, false, six);
        assert_eq!(e.demandes(), [Demande::Arreter(D0)], "le titre de Spotify se tait avant le fichier");
        a.lire_ou_pause();
        assert_eq!((a.etat, e.demandes()), (Etat::Pause, vec![]));
        // Un fichier joue, un autre s'éteint encore : les deux se taisent avant le titre de Spotify.
        let (v, w) = (Voix::nouvelle(D0), Voix::nouvelle(D0));
        (a.voix, a.partante) = (Some(v.clone()), Some(w.clone()));
        assert!(a.file.avancer(false));
        a.lancer(0, false, six);
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { fondu: D0, .. }]) && v.ordres().arret && w.ordres().arret);
        // D'un titre de Spotify à l'autre.
        joue(&mut a, 1000);
        a.lancer(0, false, six);
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { fondu: D0, .. }]));
    }
    #[test]
    fn deconnecter_pendant_un_titre_de_spotify() {
        let (mut a, mut e) = liee();
        a.reglages.hasard = true;
        a.reglages.repeter = 1;
        a.lancer(0, false, D0);
        joue(&mut a, 1000);
        a.faire(Geste::Deconnecter);
        assert_eq!((&a.page, a.etat, a.file.vide(), a.file.hasard, a.file.repeter), (&Page::Connexion, Etat::Arret, true, true, Repeter::Tout));
        assert_eq!(e.demandes().last(), Some(&Demande::Deconnecter));
        a.recevoir(Nouvelle::Compte(Compte::Connecte("x".into())));
        a.recevoir(Nouvelle::Liste(Liste::default()));
        assert!(a.compte == Compte::Aucun && a.listes.is_empty());
    }
}
