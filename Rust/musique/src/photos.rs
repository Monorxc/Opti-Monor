//! Une image de chaque page avec la démonstration, sans ouvrir de fenêtre : pour vérifier le dessin.
use crate::appli::*;
use crate::demo;
use crate::fenetre::photographier;
use crate::images::en_png;
use crate::langue::{t, tf};
use crate::lecteur::Dit;
use crate::obtenir::Version;
use crate::reglages::{Module, Reglages};
use crate::soloist::Etape;
use crate::travail::Messager;
use std::path::Path;
use windows::Win32::Foundation::HWND;

pub fn appli(k: f32, theme: usize) -> windows::core::Result<Appli> {
    let (m, _) = Messager::nouveau(HWND::default());
    let mut a = Appli::nouvelle(HWND::default(), k, "".into(), Reglages { theme, ..Default::default() }, m)?;
    a.sur_place = true;
    Ok(a)
}
pub fn prendre(d: &Path) -> windows::core::Result<()> {
    std::fs::create_dir_all(d)?;
    let garder = |a: &mut Appli, nom: &str, w: f32, h: f32| -> windows::core::Result<()> {
        let i = photographier(a, w, h).ok_or_else(windows::core::Error::empty)?;
        en_png(&i, &d.join(format!("{nom}.png")))
    };
    let (w, h) = (1180.0, 760.0);
    garder(&mut appli(1.0, 0)?, "01-connexion", w, h)?;
    garder(&mut appli(1.0, 5)?, "02-connexion-claire", w, h)?;
    let mut a = appli(1.0, 0)?;
    a.reglages.allumes[Module::Paroles as usize] = true;
    a.reglages.allumes[Module::Egaliseur as usize] = true;
    a.faire(Geste::Demo);
    garder(&mut a, "03-accueil", w, h)?;
    a.poser_scene(demo::liste("demo:playlist:0"), 2, 61_000);
    a.faire(Geste::Aller(Page::Liste("demo:playlist:0".into())));
    a.souris = (600.0, 440.0);
    garder(&mut a, "04-playlist", w, h)?;
    a.faire(Geste::MenuTitre(3));
    garder(&mut a, "05-menu", w, h)?;
    a.menu = None;
    a.faire(Geste::Enfiler(5));
    a.faire(Geste::Montrer(Panneau::File));
    garder(&mut a, "06-file", w, h)?;
    a.bulle.clear();
    a.souris = (-1.0, -1.0);
    a.faire(Geste::Aller(Page::Liste("demo:album:4".into())));
    a.faire(Geste::Montrer(Panneau::Paroles));
    garder(&mut a, "07-album-paroles", w, h)?;
    a.panneau = None;
    a.faire(Geste::Aller(Page::Liste("demo:artiste:1".into())));
    garder(&mut a, "08-artiste", w, h)?;
    a.champ = "marée".into();
    a.lancer_recherche();
    a.focus = Some(Geste::Champ);
    garder(&mut a, "09-recherche", w, h)?;
    a.faire(Geste::Aller(Page::Modules));
    garder(&mut a, "10-modules", w, h)?;
    a.defiler(0.0, 1e6);
    garder(&mut a, "11-themes", w, h)?;
    a.faire(Geste::Egalisation(4));
    a.faire(Geste::Aller(Page::Egaliseur));
    garder(&mut a, "12-egaliseur", w, h)?;
    a.faire(Geste::Theme(5));
    a.faire(Geste::Aller(Page::Liste("demo:playlist:2".into())));
    garder(&mut a, "13-clair", w, h)?;
    a.faire(Geste::Theme(2));
    a.module(Module::Couleurs, false);
    a.faire(Geste::Aller(Page::Accueil));
    garder(&mut a, "14-braise-etroite", 760.0, 560.0)?;
    a.module(Module::Couleurs, true);
    a.forme = Forme::Mini;
    garder(&mut a, "15-mini", 400.0, 112.0)?;
    a.forme = Forme::Cinema;
    for (i, n) in ["pochette", "paroles", "horloge"].into_iter().enumerate() {
        a.faire(Geste::StyleCinema(i as u8));
        garder(&mut a, &format!("1{}-cinema-{n}", 6 + i), 1600.0, 900.0)?;
    }
    let mut a = appli(1.5, 1)?;
    a.faire(Geste::Demo);
    a.poser_scene(demo::liste("demo:album:2"), 1, 30_000);
    a.faire(Geste::Aller(Page::Liste("demo:playlist:3".into())));
    garder(&mut a, "19-grande-echelle", 1000.0, 700.0)?;
    let mut a = appli(1.0, 3)?;
    (a.compte, a.page) = (Compte::Garde, Page::Accueil);
    garder(&mut a, "20-compte-garde", 900.0, 560.0)?;
    // Les phrases longues, dans une petite fenêtre : elles se lisent en entier.
    (a.compte, a.page) = (Compte::Souci(crate::fenetre::pas_premium().into()), Page::Connexion);
    garder(&mut a, "21-connexion-refusee", 720.0, 560.0)?;
    (a.compte, a.reglages.compte, a.page) = (Compte::Garde, true, Page::Modules);
    photographier(&mut a, 720.0, 560.0);
    a.defiler(0.0, 1e6);
    garder(&mut a, "22-jeton-garde", 720.0, 560.0)?;
    a.faire(Geste::Aller(Page::Accueil));
    a.dire(tf("« %1 » ne peut pas être lu : %2", &[&"Carnet de pluie (version longue, un soir d'orage)", &t("Spotify est injoignable : vérifie ta connexion à Internet.")]));
    garder(&mut a, "23-raison-d-un-echec", 720.0, 560.0)?;

    // La mise en route de Soloist : rien, puis le programme, puis la clé, puis l'appareil.
    let mut a = appli(1.0, 0)?;
    (a.compte, a.reglages.compte, a.page) = (Compte::Connecte("Essai".into()), true, Page::Accueil);
    garder(&mut a, "24-soloist-accueil", w, h)?;
    a.faire(Geste::Aller(Page::Soloist));
    garder(&mut a, "25-soloist-debut", w, h)?;
    a.etape = Etape::Telecharge(14, 32);
    garder(&mut a, "26-soloist-telecharge", w, h)?;
    let faite = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) - 3 * 86_400;
    (a.etape, a.version, a.jalons) = (Etape::SansCle, Some(Version { nom: "2.1.0".into(), faite }), [true, false, false]);
    a.ecrire_cle("ceci-n-est-pas-une-vraie-cle");
    a.focus = Some(Geste::Cle);
    garder(&mut a, "27-soloist-cle", w, h)?;
    a.oublier_cle();
    (a.etape, a.jalons, a.focus) = (Etape::Jumelage, [true, true, false], None);
    garder(&mut a, "28-soloist-appareil", w, h)?;
    (a.etape, a.jalons) = (Etape::Pret, [true; 3]);
    garder(&mut a, "29-soloist-pret-etroit", 760.0, 560.0)?;
    a.qualite_soloist = t("très haute").into();
    a.faire(Geste::Aller(Page::Modules));
    a.jalons = [true; 3];
    garder(&mut a, "30-modules-avec-soloist", w, h)?;
    a.defiler(0.0, 1e6);
    garder(&mut a, "31-choix-du-moteur", w, h)?;
    // La clé d'un titre refusée à l'autre moteur.
    let mut a = appli(1.0, 0)?;
    a.faire(Geste::Demo);
    a.reglages.officiel = false;
    a.poser_scene(demo::liste("demo:playlist:0"), 2, 61_000);
    a.recevoir(Nouvelle::Son(a.numero, Dit::Refus));
    garder(&mut a, "32-cle-refusee", w, h)?;
    garder(&mut a, "33-cle-refusee-etroite", 720.0, 520.0)?;
    a.forme = Forme::Mini;
    garder(&mut a, "34-cle-refusee-mini", 400.0, 112.0)?;

    // Des titres qui viendraient de Spotify : leur nom, et le lien vers lui. Tout est inventé.
    let mut a = appli(1.0, 0)?;
    (a.compte, a.reglages.compte, a.etape, a.jalons) = (Compte::Connecte("Essai".into()), true, Etape::Pret, [true; 3]);
    let adresse = |g: &str, n: usize| crate::catalogue::Mot::from(format!("spotify:{g}:{n:022}"));
    let mut l = demo::liste("demo:playlist:0");
    l.uri = adresse("playlist", 0);
    l.titres.iter_mut().enumerate().for_each(|(i, x)| (x.uri, x.album_uri) = (adresse("track", i), adresse("album", i)));
    a.playlists = (0..6).map(|n| demo::liste(&format!("demo:playlist:{n}"))).enumerate().map(|(n, l)| crate::catalogue::Carte { uri: adresse("playlist", n), nom: l.nom, sous: l.sous, pochette: l.pochette }).collect();
    a.poser_scene(l.clone(), 2, 61_000);
    a.page = Page::Accueil;
    garder(&mut a, "35-spotify-accueil", w, h)?;
    a.ranger(l.clone());
    a.page = Page::Liste(l.uri.clone());
    garder(&mut a, "36-spotify-playlist", w, h)?;
    a.souris = (600.0, 440.0);
    a.faire(Geste::MenuTitre(3));
    garder(&mut a, "37-spotify-menu", w, h)?;
    a.menu = None;
    a.faire(Geste::Montrer(Panneau::File));
    garder(&mut a, "38-spotify-etroit", 760.0, 560.0)?;
    a.forme = Forme::Mini;
    garder(&mut a, "39-spotify-mini", 400.0, 112.0)?;
    a.forme = Forme::Cinema;
    garder(&mut a, "40-spotify-cinema", 1280.0, 720.0)?;
    a.reglages.cinema = 2;
    garder(&mut a, "41-spotify-horloge", 1280.0, 720.0)
}
