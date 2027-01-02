//! Ce qu'une relecture a trouvé, un essai par cas : des dossiers communs cochés, des données prises pour des restes, des sauvegardes trafiquées, des remises interrompues.
mod commun;
use commun::*;
use desinstaller::programmes::{self, Origine};
use desinstaller::restes::{chercher, Empreinte};
use desinstaller::supprimer::{a_remettre, remettre, supprimer, Suite};
use desinstaller::{coffre, corbeille, raccourcis, taches, Genre, Niveau, Raison, Refus, Reste, Restes};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

const MACHIN: &str = "{0F0F0F0F-1111-2222-3333-444455556666}";
fn vu(pc: &Pc, r: &Restes, chemin: &str) -> Option<(Niveau, Vec<Raison>)> {
    r.trouves.iter().find(|x| pc.court(&x.chemin).eq_ignore_ascii_case(chemin)).map(|x| (x.niveau, x.raisons.clone()))
}
fn restes_de(pc: &Pc, nom: &str) -> Restes {
    pc.chercher(&Empreinte::de(&pc.programme(nom), pc), true)
}
fn jonction(a: &Path, b: &Path) {
    assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(a).arg(b).output().unwrap().status.success());
}

// ------------------------------------------------ 1. Le dossier de l'éditeur ------

#[test]
fn dossier_de_l_editeur() {
    // « Truc » dit être installé dans « Program Files\Editeur ». « Machin », du même éditeur, y vit aussi, et ne l'écrit nulle part.
    let pc = Pc::neuf();
    let d = pc.pf().join("Editeur");
    pc.fichier(d.join("truc.exe"), 10);
    let machin = pc.fichier(d.join("Machin\\machin.exe"), 10);
    pc.ecrit("Truc", "Truc", "Editeur", Some(&d));
    pc.ecrit(MACHIN, "Machin", "Editeur SARL", None);
    raccourcis::ecrire(&pc.menus[1].join("Machin.lnk"), &machin).unwrap();
    pc.service("ServiceDeMachin", 0x10, &machin.display().to_string());
    pc.t(RUN, "Machin", &machin.display().to_string());
    let r = restes_de(&pc, "Truc");
    let (niveau, raisons) = vu(&pc, &r, "Program Files\\Editeur").unwrap();
    assert!(niveau == Niveau::Doute && raisons.contains(&Raison::ChezEditeur("Machin".into())), "{raisons:?}");
    // Ce qui mène dans ce dossier n'est pas sûr non plus : ce sont les choses de Machin.
    assert!(pc.vus(&r, Niveau::Sur).is_empty(), "{:?}", pc.vus(&r, Niveau::Sur));
    assert!(vu(&pc, &r, "ServiceDeMachin").unwrap().1.contains(&Raison::DossierDouteux));
    // Windows Installer sait où est Machin : là, c'est un refus.
    pc.composant(1, MACHIN, &machin.display().to_string());
    let r = restes_de(&pc, "Truc");
    assert!(r.laisses.contains(&(d.display().to_string(), Refus::Utilise("Posé par Windows Installer".into()))) && r.trouves.iter().all(|x| x.chemin.contains("Uninstall")), "{r:?}");
    // Un fichier partagé, écrit « C?\… », et un dossier écrit de travers.
    for f in [machin.display().to_string().replacen(':', "?", 1), machin.display().to_string().replace("\\Editeur\\", "\\\\Editeur\\.\\")] {
        pc.composant(1, MACHIN, &f);
        assert!(restes_de(&pc, "Truc").laisses.iter().any(|x| matches!(x.1, Refus::Utilise(_))), "{f}");
    }
}
#[test]
fn programme_du_nom_de_son_editeur() {
    // « Truc », de « Truc Inc. » : son dossier et sa clé portent aussi le nom de l'éditeur.
    let pc = Pc::neuf();
    let d = pc.pf().join("Truc");
    pc.fichier(d.join("truc.exe"), 10);
    pc.ecrit("Truc", "Truc", "Truc Inc.", Some(&d));
    pc.t("HKLM\\SOFTWARE\\Truc", "Dossier", &d.display().to_string());
    let sur = |r: &Restes| [vu(&pc, r, "Program Files\\Truc"), vu(&pc, r, "HKLM\\SOFTWARE\\Truc")].map(|x| x.unwrap().0);
    assert_eq!(sur(&restes_de(&pc, "Truc")), [Niveau::Sur; 2], "seul de son éditeur");
    pc.ecrit(MACHIN, "Machin", "Truc GmbH", None);
    let r = restes_de(&pc, "Truc");
    assert_eq!(sur(&r), [Niveau::Doute; 2]);
    assert!(vu(&pc, &r, "HKLM\\SOFTWARE\\Truc").unwrap().1.contains(&Raison::ChezEditeur("Machin".into())));
}
#[test]
fn dossier_sans_son_nom() {
    let pc = Pc::neuf();
    let d = pc.pf().join("Outils divers");
    pc.fichier(d.join("truc.exe"), 10);
    pc.ecrit("Truc", "Truc", "Personne d'autre", Some(&d));
    let r = restes_de(&pc, "Truc");
    assert_eq!(vu(&pc, &r, "Program Files\\Outils divers").unwrap(), (Niveau::Doute, vec![Raison::Declare, Raison::NomAbsent]));
    // Un dossier dans le sien, et un nom court qu'il a lui-même écrit : c'est bien lui.
    for (nom, d) in [("Bidule Pro", "Rangement\\Bidule Pro\\bin"), ("Git", "Git")] {
        pc.fichier(pc.pf().join(d).join("x.exe"), 10);
        pc.ecrit(nom, nom, "Personne d'autre", Some(&pc.pf().join(d)));
        assert_eq!(vu(&pc, &restes_de(&pc, nom), &format!("Program Files\\{d}")).unwrap().0, Niveau::Sur, "{nom}");
    }
}
#[test]
fn dossier_connu_de_windows_installer() {
    let pc = Pc::neuf();
    let d = pc.pf().join("Editeur\\Machin");
    let f = pc.fichier(d.join("bin\\machin.exe"), 10);
    pc.ecrit(MACHIN, "Machin", "Editeur", None);
    assert!(Empreinte::de(&pc.programme("Machin"), &pc).dossiers.is_empty());
    pc.composant(7, MACHIN, &f.display().to_string());
    pc.composant(8, MACHIN, "02:\\SOFTWARE\\Editeur\\Machin\\");
    pc.composant(9, MACHIN, &pc.pf().join("Common Files\\Editeur\\x.dll").display().to_string());
    let e = Empreinte::de(&pc.programme("Machin"), &pc);
    assert_eq!(e.dossiers, [(d.clone(), Origine::Deduit)]);
    assert_eq!(pc.dossier(&pc.chercher(&e, true), &d).unwrap().niveau, Niveau::Sur);
}

// ------------------------------------------------------- 2. Ses données ------

#[test]
fn donnees_de_la_personne() {
    for fichiers in [
        &["data\\base\\1\\2619", "data\\PG_VERSION"][..], &["base.db"], &["truc.sqlite3"], &["vacances.mp4"], &["photo.jpg"], &["config\\comptes.json"], &["settings.ini"], &["sub\\dir\\cle.pem"], &["disques\\un.vhdx"], &["archive.zip"],
    ] {
        let pc = Pc::neuf();
        let d = pc.pf().join("Truc");
        pc.fichier(d.join("truc.exe"), 10);
        pc.ecrit("Truc", "Truc", "Editeur", Some(&d));
        assert_eq!(pc.dossier(&restes_de(&pc, "Truc"), &d).unwrap().niveau, Niveau::Sur);
        fichiers.iter().for_each(|f| drop(pc.fichier(d.join(f), 10)));
        let x = pc.dossier(&restes_de(&pc, "Truc"), &d).unwrap();
        assert!(x.niveau == Niveau::Doute && x.raisons.iter().any(|x| matches!(x, Raison::Personnel(_))), "{fichiers:?}");
    }
}
#[test]
fn noms_trop_generaux() {
    // Livrés avec le programme : dans Program Files, « config » ne dit rien à lui seul. Ailleurs, on continue d'en douter.
    for (r, niveau) in [("Program Files", Niveau::Sur), ("Program Files (x86)", Niveau::Sur), ("Users\\Moi\\AppData\\Local\\Programs", Niveau::Sur), ("Jeux", Niveau::Doute)] {
        let pc = Pc::neuf();
        let d = pc.base.join("C").join(r).join("Truc");
        for f in ["truc.exe", "Config\\defaut.json", "library\\os.py", "conf\\modele.xml", "session\\x.dll", "LICENSE.rtf", "unins000.msg"] {
            pc.fichier(d.join(f), 10);
        }
        pc.ecrit("Truc", "Truc", "Editeur", Some(&d));
        let x = pc.dossier(&restes_de(&pc, "Truc"), &d).unwrap();
        assert_eq!(x.niveau, niveau, "{r} {:?}", x.raisons);
        // Un vrai fichier à la personne dedans, et le doute revient.
        pc.fichier(d.join("Config\\sites.db"), 10);
        assert_eq!(pc.dossier(&restes_de(&pc, "Truc"), &d).unwrap().niveau, Niveau::Doute, "{r}");
    }
}
#[test]
fn appdata_toujours_en_doute() {
    // Installé dans AppData : ce qui y reste est à côté de ses réglages, même déclaré, même à son nom.
    let pc = Pc::neuf();
    for r in &pc.donnees {
        let d = r.join("Truc");
        pc.fichier(d.join("truc.exe"), 10);
        pc.ecrit("Truc", "Truc", "Editeur", Some(&d));
        let x = pc.dossier(&restes_de(&pc, "Truc"), &d).unwrap();
        assert!(x.niveau == Niveau::Doute && x.raisons.contains(&Raison::Reglages), "{r:?}");
    }
}

#[test]
fn fichiers_temporaires() {
    let pc = Pc::neuf();
    let t = pc.temporaires[0].clone();
    for n in ["Truc", "Truc du voisin", "Microsoft", "Autre"] {
        pc.fichier(t.join(n).join("reste.tmp"), 10);
    }
    pc.fichier(t.join("Autre\\Truc\\x.tmp"), 10);
    let d = pc.programmes[0].join("Truc");
    pc.fichier(d.join("truc.exe"), 10);
    pc.ecrit("Truc", "Truc", "Editeur", Some(&d));
    let r = restes_de(&pc, "Truc");
    // Proposé, jamais coché d'avance ; et lui seul : ni un nom qui ressemble, ni un dossier plus profond.
    let x = pc.dossier(&r, &t.join("Truc")).unwrap();
    assert!(x.niveau == Niveau::Doute && x.raisons == [Raison::Nom] && !x.droits, "{:?}", x.raisons);
    assert_eq!(r.trouves.iter().filter(|x| Path::new(&x.chemin).starts_with(&t)).count(), 1);
    // Il part à la Corbeille, mais ne prouve rien : ce qui pointe dedans n'est pas forcément à ce programme.
    let autres = Default::default();
    assert_eq!((desinstaller::refus::dossier(&t.join("Truc"), &pc, &autres), desinstaller::refus::preuve(&t.join("Truc"), &pc, &autres)), (Ok(()), Err(Refus::Partage)));
    assert!(desinstaller::refus::dossier(&t, &pc, &autres).is_err() && desinstaller::refus::dossier(&t.join("Microsoft"), &pc, &autres).is_err());
}

// -------------------------------------------- 3. Les bibliothèques de jeux ------

#[test]
fn bibliotheques_de_jeux() {
    for (lanceur, jeux) in [
        ("GOG Galaxy", "Games"), ("GOG Galaxy", "GAMES"), ("Ubisoft", "Ubisoft Game Launcher\\games"), ("Ubisoft\\Ubisoft Game Launcher", "games"), ("Steam", "steamapps"), ("Steam", "SteamApps\\common"), ("SteamLibrary", "steamapps"), ("Epic Games", "Un jeu"), ("Riot Games", "Un jeu"), ("EA GAMES", "Un jeu"), ("Lanceur inconnu", "Jeux"),
    ] {
        let pc = Pc::neuf();
        let d = pc.pf().join(lanceur);
        pc.fichier(d.join(jeux).join("Aventure\\aventure.exe"), 10);
        let nom = d.file_name().unwrap().to_string_lossy().to_string();
        pc.ecrit("Lanceur", &nom, "Un éditeur", Some(&d));
        let r = restes_de(&pc, &nom);
        assert!(r.laisses.contains(&(d.display().to_string(), Refus::Bibliotheque)) && pc.dossier(&r, &d).is_none(), "{lanceur} {jeux} {r:?}");
    }
    // Vide, elle n'a rien à protéger.
    let pc = Pc::neuf();
    let d = pc.pf().join("Lanceur");
    pc.fichier(d.join("x.exe"), 1);
    std::fs::create_dir(d.join("Games")).unwrap();
    pc.ecrit("Lanceur", "Lanceur", "Un éditeur", Some(&d));
    assert!(pc.dossier(&restes_de(&pc, "Lanceur"), &d).is_some());
}

// ------------------------------------------- 4, 5, 7, 13, 14. La sauvegarde ------

/// Un programme désinstallé, avec son dossier, sa clé, son service et sa tâche supprimés. Rend sa sauvegarde du compte et celle du PC.
fn tout_supprime(pc: &Pc) -> (Empreinte, PathBuf, PathBuf) {
    let e = Empreinte::de(&pc.installer("copie"), pc);
    std::fs::remove_file(pc.pf().join("Studio Essai\\Fauxprog\\uninst.exe")).unwrap();
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.genre != Genre::Raccourci && (x.genre != Genre::Dossier || x.chemin.starts_with(&pc.pf().display().to_string()))).collect();
    let s = pc.sauvegarde();
    assert!(dans(pc, &e, &v, true, &s).iter().all(|x| x.1 == Suite::Fait));
    let c = pc.coffre.join(s.file_name().unwrap());
    (e, s, c)
}
#[test]
fn seulement_depuis_le_coffre() {
    let pc = Pc::neuf();
    let (e, s, c) = tout_supprime(&pc);
    // La partie de tout le PC, recopiée dans le dossier du compte : n'importe quel programme a pu l'y écrire.
    for f in ["registre-pc.reg", "taches-pc.txt", "programme-pc.txt"] {
        std::fs::copy(c.join(f), s.join(f)).unwrap();
    }
    assert!(remettre(&s, true, &pc).is_err() && !pc.registre.existe(&format!("{S}\\FauxprogService")));
    // Et on ne supprime pas non plus sans le coffre.
    let v = vec![Reste { genre: Genre::Cle, chemin: "HKLM\\SOFTWARE\\Fauxprog".into(), valeur: String::new(), octets: None, fichiers: 0, niveau: Niveau::Doute, raisons: vec![], droits: true }];
    assert!(supprimer(&e, &v, true, true, &pc, &pc.sauvegarde(), &mut |_| {}).is_err());
    // Un coffre où quelqu'un d'autre peut maintenant écrire ne sert plus.
    let droits = |m: &str| assert!(std::process::Command::new("icacls").arg(&c).args([m, "*S-1-5-32-545:(M)"]).output().unwrap().status.success());
    droits("/grant");
    assert!(remettre(&c, true, &pc).is_err() && !pc.registre.existe(&format!("{S}\\FauxprogService")));
    std::process::Command::new("icacls").arg(&c).args(["/remove", "*S-1-5-32-545"]).output().unwrap();
    assert!(remettre(&c, true, &pc).unwrap().remis > 0 && pc.registre.existe(&format!("{S}\\FauxprogService")));
}
#[test]
fn ne_remet_que_ce_qui_n_existe_plus() {
    let pc = Pc::neuf();
    let (_, _, c) = tout_supprime(&pc);
    // Entre-temps, un autre a pris le nom du service et celui de la tâche.
    pc.service("FauxprogService", 0x10, "C:\\Autre\\a.exe");
    let autre = taches::Tache { chemin: "\\Studio Essai\\Mise a jour".into(), xml: "<Task><Exec><Command>C:\\Autre\\a.exe</Command></Exec></Task>".into() };
    taches::remettre(&pc, &autre).unwrap();
    let r = remettre(&c, true, &pc).unwrap();
    assert_eq!(r.laisses, [format!("{S}\\FauxprogService"), autre.chemin.clone()]);
    assert!(r.rates.is_empty() && r.remis >= 2, "le reste revient : {r:?}");
    assert_eq!(pc.registre.ouvrir(&format!("{S}\\FauxprogService")).unwrap().texte("ImagePath"), "C:\\Autre\\a.exe");
    assert!(taches::lire(&pc).unwrap().contains(&autre));
}
#[test]
fn remise_interrompue() {
    let pc = Pc::neuf();
    let (_, s, c) = tout_supprime(&pc);
    // La première fois s'est arrêtée au milieu : une clé à moitié écrite, la tâche déjà là.
    pc.t("HKLM\\SOFTWARE\\Fauxprog", "", "");
    pc.registre.supprimer_valeur("HKLM\\SOFTWARE\\Fauxprog", "").unwrap();
    pc.t(&format!("{U}\\Fauxprog"), "DisplayName", "Fauxprog 2.1.0 (x64)");
    pc.registre.ecrire_nombre_essai(&format!("{S}\\FauxprogService"), "Type", 0x10).unwrap();
    let r = remettre(&c, true, &pc).unwrap();
    assert!(!r.reinstalle && r.rates.is_empty() && r.laisses.is_empty(), "{r:?}");
    assert!(pc.registre.existe("HKLM\\SOFTWARE\\Fauxprog\\Reglages") && pc.programme("Fauxprog 2.1.0 (x64)").editeur == "Studio Essai SARL");
    // Tout est déjà là : recommencer ne change rien, et n'est pas une erreur.
    let photo = pc.photo();
    assert_eq!(remettre(&c, true, &pc).unwrap(), r);
    assert_eq!(pc.photo(), photo);
    // Un fichier illisible n'est pas « remis », et n'empêche pas le reste.
    let (_, _, c) = tout_supprime(&Pc::neuf()).clone();
    assert!(!c.exists());
    std::fs::write(s.join("taches-compte.txt"), "coupé au mili").unwrap();
    let r = remettre(&s, false, &pc).unwrap();
    assert!(r.rates.len() == 1 && r.remis == 2, "{r:?}");
    std::fs::write(s.join("registre-compte.reg"), "n'importe quoi").unwrap();
    assert_eq!(remettre(&s, false, &pc).unwrap().rates.len(), 2);
}
#[test]
fn supprime_a_moitie() {
    // Son dossier ne part pas, mais son registre est parti : il y a bien quelque chose à remettre.
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.niveau == Niveau::Sur && x.genre != Genre::Raccourci).collect();
    let _tenu = std::fs::OpenOptions::new().read(true).share_mode(1).open(pc.pf().join("Studio Essai\\Fauxprog\\bin\\gros.bin")).unwrap();
    let s = pc.sauvegarde();
    let r = dans(&pc, &e, &v, true, &s);
    assert!(r.iter().any(|x| matches!(x.1, Suite::Rate(_))) && r.iter().any(|x| x.1 == Suite::Fait), "{r:?}");
    assert_eq!(a_remettre(&s, &pc), [true, true]);
    // Il est toujours dans la liste de Windows : on peut encore le désinstaller.
    let ligne = format!("{U}\\Fauxprog");
    let de = |r: &[(String, Suite)]| r.iter().find(|x| x.0 == ligne).unwrap().1.clone();
    assert!(de(&r) == Suite::Refuse(Refus::DossierReste) && pc.registre.existe(&ligne));
    assert!(!pc.registre.existe("HKLM\\SOFTWARE\\Fauxprog"), "le reste est bien parti");
    // Le fichier est fermé : cette fois tout part, sa ligne aussi.
    drop(_tenu);
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.niveau == Niveau::Sur).collect();
    let r = les_deux(&pc, &e, &v, true);
    assert!(de(&r) == Suite::Fait && !pc.registre.existe(&ligne) && !pc.pf().join("Studio Essai\\Fauxprog").exists(), "{r:?}");
}
#[test]
fn sa_ligne_seule() {
    // Cochée sans son dossier : elle reste. Son dossier parti, ou à un autre programme aussi : elle part.
    let pc = Pc::neuf();
    let d = pc.pf().join("Truc");
    pc.fichier(d.join("truc.exe"), 10);
    pc.ecrit("Truc", "Truc", "Editeur", Some(&d));
    let e = Empreinte::de(&pc.programme("Truc"), &pc);
    let ligne = || -> Vec<Reste> { pc.chercher(&e, true).trouves.into_iter().filter(|x| x.genre == Genre::Cle).collect() };
    assert_eq!(les_deux(&pc, &e, &ligne(), true)[0].1, Suite::Refuse(Refus::DossierReste));
    pc.ecrit("Autre", "Un tout autre", "Quelqu'un", Some(&d));
    assert_eq!(les_deux(&pc, &e, &ligne(), true)[0].1, Suite::Fait);
    let pc = Pc::neuf();
    pc.ecrit("Truc", "Truc", "Editeur", Some(&pc.pf().join("Truc")));
    let e = Empreinte::de(&pc.programme("Truc"), &pc);
    let v = pc.chercher(&e, true).trouves;
    assert_eq!(les_deux(&pc, &e, &v, true)[0].1, Suite::Fait);
}
#[test]
fn droits_des_cles() {
    // Une clé que tout le monde peut lire et une fermée : elles reviennent comme elles étaient, pas avec les droits du dessus.
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let (k, dedans) = ("HKLM\\SOFTWARE\\Fauxprog", "HKLM\\SOFTWARE\\Fauxprog\\Reglages");
    let ordinaires = pc.registre.arbre(k).unwrap();
    droits(&pc, k, "D:P(A;CI;KA;;;OW)(A;CI;KA;;;SY)(A;CI;KR;;;WD)");
    droits(&pc, dedans, "D:(A;;KA;;;OW)(A;;KR;;;BU)");
    let avant = pc.registre.arbre(k).unwrap();
    assert!(avant != ordinaires && avant.droits.contains("D:P"));
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.chemin == k).collect();
    let s = pc.sauvegarde();
    assert!(dans(&pc, &e, &v, true, &s)[0].1 == Suite::Fait && !pc.registre.existe(k));
    let c = pc.coffre.join(s.file_name().unwrap());
    // Il y a deux clés, donc deux lignes : une en plus, et tout est refusé pour les droits, pas pour le reste.
    let f = c.join("droits-pc.txt");
    let bon = std::fs::read(&f).unwrap();
    std::fs::write(&f, [&bon[..], format!("HKEY_CURRENT_USER\\{}\\HKLM\\SOFTWARE\\Autre\u{1}D:\u{2}", pc.cle).as_bytes()].concat()).unwrap();
    let r = remettre(&c, true, &pc).unwrap();
    assert!(r.remis == 1 && r.rates.len() == 1 && r.rates[0].1.contains("changée"), "{r:?}");
    assert_ne!(pc.registre.arbre(k).unwrap(), avant);
    // Recommencer finit le travail : la clé est déjà là, seuls ses droits manquent.
    std::fs::write(&f, bon).unwrap();
    assert!(remettre(&c, true, &pc).unwrap().rates.is_empty());
    assert_eq!(pc.registre.arbre(k).unwrap(), avant);
}
#[test]
fn coffre_prepare_par_un_autre() {
    let pc = Pc::neuf();
    std::fs::create_dir_all(pc.coffre.join("essai-0")).unwrap();
    std::fs::write(pc.coffre.join("essai-0\\registre-pc.reg"), "piège").unwrap();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.genre == Genre::Service).collect();
    let s = pc.sauvegarde();
    assert!(dans(&pc, &e, &v, true, &s)[0].1 == Suite::Fait);
    let c = coffre::racine(&pc).join(s.file_name().unwrap());
    assert!(!c.starts_with(&pc.coffre) && c.join("registre-pc.reg").is_file() && a_remettre(&s, &pc)[1]);
    assert!(remettre(&pc.coffre.join("essai-0"), true, &pc).is_err(), "l'ancien ne sert jamais");
    assert_eq!(remettre(&c, true, &pc).unwrap().remis, 1);
}
#[test]
fn planificateur_muet() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.genre == Genre::Tache).collect();
    assert_eq!(v.len(), 1);
    std::fs::remove_dir_all(pc.base.join("Taches")).unwrap();
    assert!(taches::lire(&pc).unwrap().is_empty() && pc.chercher(&e, true).trouves.iter().all(|x| x.genre != Genre::Tache));
    std::fs::write(pc.base.join("Taches"), "").unwrap();
    assert!(taches::lire(&pc).is_err() && chercher(&e, &pc, true, &NON) == Err(Refus::Illisible));
    assert!(supprimer(&e, &v, true, true, &pc, &coffre::neuf("muet", &pc).unwrap().dossier, &mut |_| {}).is_err());
}
#[test]
fn service_que_windows_enleve_encore() {
    let pc = Pc::neuf();
    let (_, _, c) = tout_supprime(&pc);
    let k = format!("{S}\\FauxprogService");
    pc.registre.ecrire_nombre_essai(&k, "Type", 0x10).unwrap();
    pc.registre.ecrire_nombre_essai(&k, "DeleteFlag", 1).unwrap();
    let r = remettre(&c, true, &pc).unwrap();
    assert!(r.rates.len() == 1 && r.rates[0].0 == k && r.rates[0].1.contains("redémarre"), "{r:?}");
    // Après le redémarrage, Windows l'a enlevé : il revient.
    pc.registre.supprimer_cle(&k).unwrap();
    assert!(remettre(&c, true, &pc).unwrap().rates.is_empty() && pc.registre.existe(&k));
    // La marque, sauvegardée avec lui, n'est jamais remise.
    let pc = Pc::neuf();
    pc.service("FauxprogService", 0x10, "x");
    pc.registre.ecrire_nombre_essai(&k, "DeleteFlag", 1).unwrap();
    let (_, _, c) = tout_supprime(&pc);
    let r = remettre(&c, true, &pc).unwrap();
    assert!(r.rates.is_empty() && pc.registre.ouvrir(&k).unwrap().nombre("DeleteFlag").is_none() && pc.registre.ouvrir(&k).unwrap().nombre("Type") == Some(0x10), "{r:?}");
}
#[test]
fn reinstalle_entre_temps() {
    let pc = Pc::neuf();
    let (_, s, c) = tout_supprime(&pc);
    // La version d'après, sous un autre numéro.
    pc.ecrit(MACHIN, "Fauxprog 3.0.0 (x64)", "Studio Essai SARL", None);
    let avant = pc.photo();
    for (d, droits) in [(&s, false), (&c, true)] {
        let r = remettre(d, droits, &pc).unwrap();
        assert!(r.reinstalle && r.remis == 0, "{r:?}");
    }
    assert_eq!(pc.photo(), avant);
    pc.registre.supprimer_cle(&format!("{U}\\{MACHIN}")).unwrap();
    // La même clé, mais plus la même version.
    pc.ecrit("Fauxprog", "Fauxprog 3.0.0 (x64)", "Studio Essai SARL", None);
    assert!(remettre(&c, true, &pc).unwrap().reinstalle);
    // Une autre édition, déjà installée quand on a supprimé, ne compte pas.
    let pc = Pc::neuf();
    pc.ecrit("Fauxprog32", "Fauxprog 2.1.0 (x86)", "Studio Essai SARL", None);
    let (_, _, c) = tout_supprime(&pc);
    let r = remettre(&c, true, &pc).unwrap();
    assert!(!r.reinstalle && r.remis >= 3, "{r:?}");
}

// --------------------------------- 10. Les chemins des autres, et des pilotes ------

#[test]
fn chemins_ecrits_autrement() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let d = pc.pf().join("Studio Essai\\Fauxprog");
    pc.fichier(d.join("sous\\Jeu\\jeu.exe"), 5);
    let raccourci = pc.base.join("C\\Raccourci");
    jonction(&raccourci, &d);
    let s = d.display().to_string();
    let ecrits = [format!("{s}\\\\sous\\\\Jeu"), format!("{s}\\.\\sous\\.\\Jeu\\"), s.replace('\\', "/") + "/sous/Jeu", raccourci.join("sous\\Jeu").display().to_string(), raccourci.join("sous\\Pas encore là").display().to_string()];
    for f in &ecrits {
        pc.t(&format!("{U}\\Jeu"), "DisplayName", "Jeu tout autre");
        pc.t(&format!("{U}\\Jeu"), "InstallLocation", f);
        let r = pc.chercher(&e, true);
        assert!(r.laisses.contains(&(s.clone(), Refus::Utilise("Jeu tout autre".into()))), "{f} {:?}", r.laisses);
    }
    pc.registre.supprimer_cle(&format!("{U}\\Jeu")).unwrap();
    // Le pilote que Windows charge depuis ce dossier.
    pc.fichier(d.join("fp.sys"), 9);
    for f in [format!("\\??\\{s}\\\\fp.sys"), format!("\\??\\{s}\\.\\fp.sys"), format!("\\??\\{}", raccourci.join("fp.sys").display())] {
        pc.service("UnPilote", 1, &f);
        let r = pc.chercher(&e, true);
        assert!(r.laisses.contains(&(s.clone(), Refus::Pilote)), "{f} {:?}", r.laisses);
    }
    std::fs::remove_dir(&raccourci).unwrap();
}

// ------------------------------------------------------- 11. La Corbeille ------

#[test]
fn place_dans_la_corbeille() {
    let pc = Pc::neuf();
    pc.place(1);
    let mut v = vec![];
    for n in ["Aaaa", "Bbbb"] {
        let d = pc.pf().join(n);
        pc.fichier(d.join("x.bin"), 600_000);
        pc.ecrit(n, n, n, Some(&d));
        v.push((Empreinte::de(&pc.programme(n), &pc), d));
    }
    // Chacun tient, les deux ensemble non : on le sait avant la confirmation.
    let taille = |v: &[&PathBuf]| corbeille::prete(&v.iter().map(|d| (d.as_path(), Some(600_000))).collect::<Vec<_>>(), &pc);
    let disque = v[0].1.display().to_string()[..2].to_string();
    assert_eq!((taille(&[&v[0].1]), taille(&[&v[0].1, &v[1].1])), (Ok(()), Err(Refus::Place(disque.clone()))));
    assert_eq!(corbeille::prete(&[(&v[0].1, None)], &pc), Err(Refus::Corbeille), "taille inconnue");
    // Et une deuxième fois juste avant : le premier part, le deuxième n'a plus la place.
    let part = |(e, d): &(Empreinte, PathBuf)| les_deux(&pc, e, &[pc.dossier(&pc.chercher(e, true), d).unwrap()], true)[0].1.clone();
    assert_eq!((part(&v[0]), part(&v[1])), (Suite::Fait, Suite::Refuse(Refus::Place(disque.clone()))));
    // La taille du moment, pas celle de la recherche.
    std::fs::remove_dir_all(pc.base.join("Corbeille")).unwrap();
    let x = pc.dossier(&pc.chercher(&v[1].0, true), &v[1].1).unwrap();
    pc.fichier(v[1].1.join("y.bin"), 600_000);
    assert_eq!(les_deux(&pc, &v[1].0, &[x], true)[0].1, Suite::Refuse(Refus::Place(disque)));
    // Pas de réglage lisible, ou « supprimer immédiatement » : refusé.
    let k = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume\\faux";
    pc.place(1000);
    assert!(corbeille::prete(&[(&v[1].1, Some(1))], &pc).is_ok());
    pc.registre.ecrire_nombre_essai(k, "NukeOnDelete", 1).unwrap();
    assert_eq!(corbeille::prete(&[(&v[1].1, Some(1))], &pc), Err(Refus::Corbeille));
    pc.registre.supprimer_cle(k).unwrap();
    assert_eq!((corbeille::prete(&[(&v[1].1, Some(1))], &pc), part(&v[1])), (Err(Refus::Corbeille), Suite::Refuse(Refus::Corbeille)));
    assert!(v[1].1.join("x.bin").exists());
}

// ------------------------------------------- 12, 16. Les tâches et les comptes ------

#[test]
fn taches_et_services_a_part() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let exe = pc.pf().join("Studio Essai\\Fauxprog\\fauxprog.exe");
    let t = |nom: &str, plus: &str, action: &str| taches::remettre(&pc, &taches::Tache { chemin: format!("\\{nom}"), xml: format!("<Task>{plus}<Actions Context=\"Author\"><Exec><Command>\"{}\"</Command></Exec>{action}</Actions></Task>", exe.display()) }).unwrap();
    t("Normale", "<LogonType>InteractiveToken</LogonType>", "");
    t("Mot de passe", "<LogonType>Password</LogonType>", "");
    t("Autre chose", "<UserId>S-1-5-18</UserId>", "<ComHandler><ClassId>{X}</ClassId></ComHandler>");
    pc.service("ServiceACompte", 0x10, &exe.display().to_string());
    pc.t(&format!("{S}\\ServiceACompte"), "ObjectName", ".\\Quelqu'un");
    pc.t(&format!("{S}\\FauxprogService"), "ObjectName", "NT AUTHORITY\\LocalService");
    let r = pc.chercher(&e, true);
    assert_eq!((vu(&pc, &r, "\\Normale").unwrap().0, vu(&pc, &r, "FauxprogService").unwrap().0), (Niveau::Sur, Niveau::Sur));
    for n in ["\\Mot de passe", "ServiceACompte"] {
        let (niveau, raisons) = vu(&pc, &r, n).unwrap();
        assert!(niveau == Niveau::Doute && raisons.contains(&Raison::MotDePasse), "{n}");
    }
    assert!(vu(&pc, &r, "\\Autre chose").is_none(), "elle ne fait pas que lancer ce programme");
}

// ------------------------------------------------- 15. Une lecture ratée ------

/// Interdit de lire cette clé, le temps d'un essai.
struct Interdite<'a>(&'a Pc, String);
impl<'a> Interdite<'a> {
    fn neuve(pc: &'a Pc, cle: &str) -> Self {
        droits(pc, cle, "D:P(D;;KR;;;WD)(A;;KA;;;OW)");
        Interdite(pc, cle.into())
    }
}
/// Donne ces droits à une clé du faux PC.
fn droits(pc: &Pc, cle: &str, s: &str) {
    use windows::Win32::Security::{Authorization::*, *};
    use windows::Win32::System::Registry::*;
    use windows_core::HSTRING;
    unsafe {
        let mut k = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, &HSTRING::from(format!("{}\\{cle}", pc.cle)), None, REG_SAM_FLAGS(0x0004_0000), &mut k).ok().unwrap();
        let mut d = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(s), SDDL_REVISION_1, &mut d, None).unwrap();
        RegSetKeySecurity(k, DACL_SECURITY_INFORMATION, d).ok().unwrap();
        let _ = RegCloseKey(k);
    }
}
impl Drop for Interdite<'_> {
    fn drop(&mut self) {
        droits(self.0, &self.1, "D:(A;;KA;;;WD)");
    }
}
#[test]
fn liste_illisible() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let surs: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.niveau == Niveau::Sur && !x.droits).collect();
    // Un autre programme dont la ligne ne se lit pas : il a peut-être un dossier à protéger, donc rien ne part.
    pc.ecrit("Secret", "Secret", "Quelqu'un", Some(&pc.pf().join("Studio Essai\\Fauxprog")));
    {
        let _non = Interdite::neuve(&pc, &format!("{U}\\Secret"));
        assert!(programmes::lire_tous(&pc).is_err() && programmes::lire(&pc).unwrap().iter().any(|p| p.nom.starts_with("Fauxprog")));
        assert_eq!(chercher(&e, &pc, true, &NON), Err(Refus::Illisible));
        assert!(supprimer(&e, &surs, true, false, &pc, &pc.sauvegarde(), &mut |_| {}).is_err());
    }
    pc.registre.supprimer_cle(&format!("{U}\\Secret")).unwrap();
    // Toute la liste.
    {
        let _non = Interdite::neuve(&pc, U);
        assert!(programmes::lire(&pc).is_err() && chercher(&e, &pc, true, &NON) == Err(Refus::Illisible));
    }
    // Sa propre ligne : dans le doute, il est encore installé.
    {
        let _non = Interdite::neuve(&pc, &format!("{U}\\Fauxprog"));
        assert_eq!(chercher(&e, &pc, false, &NON), Err(Refus::Installe));
    }
    // Un service illisible est peut-être un pilote de ce dossier : plus aucun dossier n'est sûr.
    pc.service("Cache", 1, "x");
    let _non = Interdite::neuve(&pc, &format!("{S}\\Cache"));
    let r = pc.chercher(&e, true);
    assert!(r.trouves.iter().filter(|x| x.genre == Genre::Dossier).all(|x| x.niveau == Niveau::Doute && x.raisons.contains(&Raison::PasToutVu)));
}

// ------------------------------------------------- 17, 18. Les autres doutes ------

#[test]
fn nouveau_doute_sur_un_doute() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let d = pc.donnees[1].join("Fauxprog");
    let x = pc.dossier(&pc.chercher(&e, true), &d).unwrap();
    assert_eq!(x.niveau, Niveau::Doute);
    // La personne a coché ce dossier douteux. Puis un programme au même nom s'installe : ce n'est plus la même question.
    pc.ecrit("Autre", "Fauxprog Studio", "Quelqu'un", None);
    assert_eq!(les_deux(&pc, &e, &[x], true)[0].1, Suite::Refuse(Refus::Change));
    assert!(d.exists());
    let x = pc.dossier(&pc.chercher(&e, true), &d).unwrap();
    assert_eq!(les_deux(&pc, &e, &[x], true)[0].1, Suite::Fait, "redemandé, et la personne a dit oui");
}
#[test]
fn registre_du_compte() {
    let pc = Pc::neuf();
    pc.installer("copie");
    let d = pc.pf().join("Studio Essai\\Fauxprog").display().to_string();
    pc.t("HKCU\\Software\\Fauxprog", "Dossier", &d);
    let r = restes_de(&pc, "Fauxprog 2.1.0 (x64)");
    for c in ["HKCU\\Software\\Fauxprog", "HKCU\\Software\\Studio Essai\\Fauxprog"] {
        let (niveau, raisons) = vu(&pc, &r, c).unwrap();
        assert!(niveau == Niveau::Doute && raisons.contains(&Raison::Reglages), "{c}");
    }
    assert_eq!(vu(&pc, &r, "HKLM\\SOFTWARE\\Fauxprog").unwrap().0, Niveau::Sur);
}
#[test]
fn coffre_sans_le_faux_pc() {
    // Rien, dans ces essais, ne crée le vrai dossier de ProgramData.
    let l = desinstaller::Lieux::du_pc();
    let etait = l.coffre.exists();
    let pc = Pc::neuf();
    drop(coffre::neuf("un", &pc).unwrap());
    assert!(pc.coffre.join("un").is_dir() && l.coffre.exists() == etait);
}
