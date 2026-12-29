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
        a.file.poser("spotify:playlist:x", "X", vec![titre("spotify:track:1", "A"), titre("spotify:track:2", "B")], Some(0));
        (a, e)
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
    fn fondus_melanges() {
        let six = Duration::from_secs(6);
        let (mut a, mut e) = liee();
        a.file.ajouter(titre(r"fichier:C:\a.mp3", "A"));
        a.lancer(0, false, D0);
        joue(&mut a, 194_000);
        e.demandes();
        assert!(a.file.avancer(false));
        a.lancer(0, false, six);
        assert_eq!(e.demandes(), [Demande::Arreter(six)], "il baisse au lieu de finir à plein volume");
        a.lire_ou_pause();
        assert_eq!((a.etat, e.demandes()), (Etat::Pause, vec![Demande::Arreter(D0)]));
        let v = Voix::nouvelle(D0);
        a.voix = Some(v.clone());
        assert!(a.file.avancer(false));
        a.lancer(0, false, six);
        assert!(matches!(&e.demandes()[..], [Demande::Jouer { .. }]) && !v.ordres().arret);
        a.lire_ou_pause();
        assert!(v.ordres().arret && e.demandes() == [Demande::Pause(true)]);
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
