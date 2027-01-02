//! Du début à la fin : installer, désinstaller, chercher, supprimer, remettre.
mod commun;
use commun::*;
use desinstaller::programmes::{self, Moyen, Origine};
use desinstaller::restes::{chercher, Empreinte};
use desinstaller::retrait::{self, Fin};
use desinstaller::supprimer::{a_remettre, remettre, supprimer, Suite};
use desinstaller::{raccourcis, Genre, Niveau, Raison, Refus, Reste, Restes};
use std::path::Path;
use std::sync::atomic::AtomicBool;

#[test]
fn du_debut_a_la_fin() {
    let pc = Pc::neuf();
    pc.voisin();
    let p = pc.installer("copie");
    assert_eq!((p.editeur.as_str(), p.version.as_str(), p.date, p.octets), ("Studio Essai SARL", "2.1.0", Some([2026, 3, 12]), Some(51 * 1024)));
    let e = Empreinte::de(&p, &pc);
    assert_eq!(e.dossiers, [(pc.pf().join("Studio Essai\\Fauxprog"), Origine::Declare)]);

    // Le vrai désinstallateur se ferme tout de suite et sa copie travaille 0,7 s : on l'attend.
    let mut ouverts = vec![];
    let debut = std::time::Instant::now();
    assert_eq!(retrait::lancer(&p, &pc, 0, &NON, &mut |n| ouverts.push(n.to_string())), Ok(Fin::Parti));
    assert!(debut.elapsed().as_millis() >= 700 && ouverts.iter().any(|n| n == "Au_.exe"), "{ouverts:?}");
    assert!(!retrait::present(&p, &pc) && !pc.pf().join("Studio Essai\\Fauxprog\\fauxprog.exe").exists());

    let r = pc.chercher(&e, false);
    assert_eq!(pc.vus(&r, Niveau::Sur), [
        "Cle HKLM\\SOFTWARE\\Fauxprog",
        "Cle HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\App Paths\\fauxprog.exe",
        "Demarrage HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run [Fauxprog]",
        "Dossier Program Files\\Studio Essai\\Fauxprog",
        "Raccourci ProgramData\\Menu\\Studio Essai",
        "Raccourci Roaming\\Menu\\Fauxprog.lnk",
        "Raccourci Users\\Moi\\Desktop\\Fauxprog.lnk",
        "Service FauxprogService",
        "Tache \\Studio Essai\\Mise a jour",
    ]);
    // Un nom seul, une sauvegarde, un nom proche, ses réglages : montrés, pas cochés. Ses documents : même pas vus.
    assert_eq!(pc.vus(&r, Niveau::Doute), ["Cle HKCU\\Software\\Studio Essai\\Fauxprog", "Dossier Local\\Fauxprog Extra", "Dossier Local\\Studio Essai\\Fauxprog", "Dossier ProgramData\\Fauxprog", "Dossier Roaming\\Fauxprog"]);
    assert!(r.laisses.is_empty());
    let d = r.trouves.iter().find(|x| pc.court(&x.chemin) == "Program Files\\Studio Essai\\Fauxprog").unwrap();
    assert_eq!((d.octets, d.fichiers, d.droits), (Some(50_000), 1, true));
    assert!(r.trouves.iter().any(|x| x.raisons.contains(&Raison::Personnel("Saves".into())) || x.raisons.contains(&Raison::Personnel("partie.sav".into()))));

    let avant = pc.photo();
    let surs: Vec<Reste> = r.trouves.iter().filter(|x| x.niveau == Niveau::Sur).cloned().collect();
    let sauvegarde = pc.sauvegarde();
    let s = dans(&pc, &e, &surs, false, &sauvegarde);
    assert!(s.len() == 9 && s.iter().all(|x| x.1 == Suite::Fait), "{s:?}");
    let apres = pc.chercher(&e, false);
    // Le dossier de l'éditeur reste : un de ses programmes est encore installé.
    assert!(pc.vus(&apres, Niveau::Sur).is_empty(), "{:?}", pc.vus(&apres, Niveau::Sur));
    assert!(pc.pf().join("Studio Essai\\Voisin\\voisin.exe").exists() && pc.registre.existe("HKCU\\Software\\Studio Essai\\Voisin") && pc.registre.existe(&format!("{U}\\Voisin")));
    assert!(pc.personnels[0].join("Fauxprog\\roman.docx").exists() && pc.donnees[0].join("Fauxprog\\Saves\\partie.sav").exists() && pc.bureaux[0].join("Fauxprog mais ailleurs.lnk").exists());
    assert_eq!(pc.registre.ouvrir(RUN).unwrap().valeurs().unwrap().len(), 1);
    assert_eq!(std::fs::read_dir(pc.base.join("Corbeille")).unwrap().count(), 4, "un dossier, deux raccourcis et un groupe, dans la Corbeille");

    // Le retour en arrière.
    assert_eq!(a_remettre(&sauvegarde, &pc), [true, true]);
    let coffre = pc.coffre.join(sauvegarde.file_name().unwrap());
    let (a, b) = (remettre(&sauvegarde, false, &pc).unwrap(), remettre(&coffre, true, &pc).unwrap());
    assert!(a.remis == 1 && b.remis == 4 && [&a, &b].iter().all(|r| r.laisses.is_empty() && r.rates.is_empty() && !r.reinstalle), "{a:?} {b:?}");
    let retour = pc.photo();
    // Windows range les clés par ordre alphabétique, mais les valeurs d'une clé dans leur ordre d'arrivée.
    let trie = |s: &str| {
        let mut v: Vec<String> = s.lines().map(String::from).collect();
        v.sort();
        v
    };
    assert_eq!(trie(&retour.1), trie(&avant.1), "le registre est comme avant");
    assert!(pc.base.join("Taches\\Studio Essai\\Mise a jour.xml").exists());
    // Une sauvegarde ne s'écrit jamais par-dessus une autre.
    let encore = pc.chercher(&e, false);
    let une: Vec<Reste> = encore.trouves.iter().filter(|x| x.genre == Genre::Demarrage).cloned().collect();
    assert!(supprimer(&e, &une, false, false, &pc, &sauvegarde, &mut |_| {}).is_err() && pc.registre.ouvrir(RUN).unwrap().valeurs().unwrap().len() == 2);
}

#[test]
fn annule() {
    let pc = Pc::neuf();
    let p = pc.installer("annuler");
    let avant = pc.photo();
    assert_eq!(retrait::lancer(&p, &pc, 0, &NON, &mut |_| {}), Ok(Fin::Encore));
    assert_eq!(pc.photo(), avant);
}

#[test]
fn ne_plus_attendre() {
    let pc = Pc::neuf();
    let p = pc.installer("copie");
    assert_eq!(retrait::lancer(&p, &pc, 0, &AtomicBool::new(true), &mut |_| {}), Ok(Fin::Arrete));
    while retrait::present(&p, &pc) {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
}

#[test]
fn forcer() {
    let pc = Pc::neuf();
    pc.installer("copie");
    std::fs::remove_file(pc.pf().join("Studio Essai\\Fauxprog\\uninst.exe")).unwrap();
    let p = pc.programme("Fauxprog 2.1.0 (x64)");
    assert!(matches!(p.moyen, Moyen::Perdu(_)) && !p.retirable());
    let e = Empreinte::de(&p, &pc);
    let r = pc.chercher(&e, true);
    // Le programme est encore là, mais son dossier part avec : sa ligne et ses raccourcis sont sûrs.
    let surs = pc.vus(&r, Niveau::Sur);
    assert!(surs.contains(&format!("Cle {U}\\Fauxprog")) && surs.contains(&"Dossier Program Files\\Studio Essai\\Fauxprog".into()) && surs.len() == 10, "{surs:?}");
    let v: Vec<Reste> = r.trouves.iter().filter(|x| x.niveau == Niveau::Sur).cloned().collect();
    assert!(les_deux(&pc, &e, &v, true).iter().all(|x| x.1 == Suite::Fait));
    assert!(programmes::lire(&pc).unwrap().is_empty() && !pc.pf().join("Studio Essai\\Fauxprog").exists());
    // Plus aucun programme de cet éditeur : son dossier vide devient un reste sûr.
    assert!(pc.vus(&pc.chercher(&e, true), Niveau::Sur).contains(&"Dossier Program Files\\Studio Essai".into()));
}

#[test]
fn dossier_a_un_autre() {
    // Le cas « Steam » : un autre programme encore installé vit dans le dossier.
    let pc = Pc::neuf();
    pc.installer("copie");
    let d = pc.pf().join("Studio Essai\\Fauxprog");
    pc.t(&format!("{U}\\Jeu"), "DisplayName", "Jeu tout autre");
    pc.t(&format!("{U}\\Jeu"), "SystemComponent", "x");
    pc.t(&format!("{U}\\Jeu"), "InstallLocation", &d.join("jeux\\Jeu").display().to_string());
    let e = Empreinte::de(&pc.programme("Fauxprog 2.1.0 (x64)"), &pc);
    let r = pc.chercher(&e, true);
    let u = Refus::Utilise("Jeu tout autre".into());
    assert!(r.laisses.contains(&(d.display().to_string(), u.clone())), "{:?}", r.laisses);
    assert!(!r.trouves.iter().any(|x| Path::new(&x.chemin).starts_with(&d) || d.starts_with(&x.chemin)));
    // Et rien ne sert de preuve : ni service, ni tâche, ni raccourci.
    assert!(!r.trouves.iter().any(|x| matches!(x.genre, Genre::Service | Genre::Tache | Genre::Raccourci | Genre::Demarrage)));
    // Même demandé de force, avec un reste fabriqué.
    let faux = Reste { genre: Genre::Dossier, chemin: d.display().to_string(), valeur: String::new(), octets: None, fichiers: 0, niveau: Niveau::Doute, raisons: vec![], droits: true };
    assert_eq!(les_deux(&pc, &e, &[faux], true)[0].1, Suite::Refuse(Refus::Absent));
    assert!(d.exists());
}

#[test]
fn homonyme_et_nature() {
    let pc = Pc::neuf();
    pc.installer("copie");
    pc.t(&format!("{U}\\Fauxprog Studio"), "DisplayName", "Fauxprog Studio");
    let e = Empreinte::de(&pc.programme("Fauxprog 2.1.0 (x64)"), &pc);
    let r = pc.chercher(&e, true);
    assert!(pc.vus(&r, Niveau::Sur).is_empty() && r.trouves.iter().all(|x| x.raisons.contains(&Raison::Homonyme("Fauxprog Studio".into()))));
    let pc = Pc::neuf();
    let mut p = pc.installer("copie");
    for (nature, raison) in [(desinstaller::Nature::Partage, Raison::ProgrammePartage), (desinstaller::Nature::Pilote, Raison::ProgrammePilote)] {
        p.nature = nature;
        let r = pc.chercher(&Empreinte::de(&p, &pc), true);
        assert!(!r.trouves.is_empty() && r.trouves.iter().all(|x| x.niveau == Niveau::Doute && x.raisons.contains(&raison)));
    }
    p.nature = desinstaller::Nature::Windows;
    assert_eq!(chercher(&Empreinte::de(&p, &pc), &pc, true, &NON), Err(Refus::Windows));
}

#[test]
fn installe_dans_ses_documents() {
    // Le cas « Folding@home » : le programme dit être installé dans Documents.
    let pc = Pc::neuf();
    pc.installer("copie");
    let k = format!("{U}\\Fauxprog");
    for d in [pc.personnels[0].clone(), pc.profil.clone(), pc.base.join("C"), pc.pf().into(), pc.donnees[1].clone(), pc.pf().join("Common Files"), pc.windows.join("Fauxprog")] {
        std::fs::create_dir_all(&d).unwrap();
        pc.t(&k, "InstallLocation", &d.display().to_string());
        pc.t(&k, "DisplayIcon", "");
        pc.t(&k, "UninstallString", "");
        let e = Empreinte::de(&pc.programme("Fauxprog 2.1.0 (x64)"), &pc);
        let r = pc.chercher(&e, true);
        assert!(r.laisses.iter().any(|x| x.0 == d.display().to_string()), "{d:?} {:?}", r.laisses);
        assert!(!r.trouves.iter().any(|x| d.starts_with(&x.chemin)), "{d:?}");
        assert!(!r.trouves.iter().any(|x| matches!(x.genre, Genre::Service | Genre::Tache | Genre::Raccourci | Genre::Demarrage)), "{d:?} ne prouve rien");
    }
    // Un vrai sous-dossier de Documents : montré, jamais coché.
    pc.t(&k, "InstallLocation", &pc.personnels[0].join("Fauxprog").display().to_string());
    let r = pc.chercher(&Empreinte::de(&pc.programme("Fauxprog 2.1.0 (x64)"), &pc), true);
    let x = r.trouves.iter().find(|x| x.chemin.ends_with("Documents\\Fauxprog")).unwrap();
    assert!(x.niveau == Niveau::Doute && x.raisons.contains(&Raison::ChezElle));
}

#[test]
fn liens() {
    let pc = Pc::neuf();
    let p = pc.installer("copie");
    let e = Empreinte::de(&p, &pc);
    let (d, vrai) = (pc.pf().join("Studio Essai\\Fauxprog"), pc.base.join("C\\Vrai"));
    let r = pc.chercher(&e, true);
    let x: Vec<Reste> = r.trouves.iter().filter(|x| x.chemin == d.display().to_string()).cloned().collect();
    assert_eq!(x.len(), 1);
    // Entre la recherche et la suppression, son dossier devient une jonction vers autre chose.
    std::fs::rename(&d, &vrai).unwrap();
    let jonction = |a: &Path, b: &Path| assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(a).arg(b).output().unwrap().status.success());
    jonction(&d, &vrai);
    assert_eq!(les_deux(&pc, &e, &x, true)[0].1, Suite::Refuse(Refus::Absent));
    assert!(vrai.join("bin\\gros.bin").exists());
    let r = pc.chercher(&e, true);
    assert!(r.laisses.contains(&(d.display().to_string(), Refus::Lien)) && !r.trouves.iter().any(|x| x.genre == Genre::Raccourci));
    // Une jonction au-dessus.
    std::fs::remove_dir(&d).unwrap();
    let editeur = pc.pf().join("Studio Essai");
    std::fs::remove_dir_all(&editeur).unwrap();
    std::fs::create_dir(pc.base.join("C\\Autre")).unwrap();
    std::fs::rename(&vrai, pc.base.join("C\\Autre\\Fauxprog")).unwrap();
    jonction(&editeur, &pc.base.join("C\\Autre"));
    assert!(pc.chercher(&e, true).laisses.contains(&(d.display().to_string(), Refus::Lien)));
    std::fs::remove_dir(&editeur).unwrap();
    // Un lien dedans : montré, pas coché.
    let l = pc.donnees[2].join("Studio Essai\\Fauxprog");
    jonction(&l.join("ailleurs"), &pc.base.join("C\\Autre"));
    let r = pc.chercher(&e, true);
    let x = r.trouves.iter().find(|x| x.chemin == l.display().to_string()).unwrap();
    assert!(x.niveau == Niveau::Doute && x.raisons.contains(&Raison::ContientLien));
    // Coché quand même par la personne : la jonction part, pas ce qu'elle montre.
    assert_eq!(les_deux(&pc, &e, &[x.clone()], true)[0].1, Suite::Fait);
    assert!(!l.exists() && pc.base.join("C\\Autre\\Fauxprog\\bin\\gros.bin").exists());
    std::fs::remove_dir(std::fs::read_dir(pc.base.join("Corbeille")).unwrap().flatten().next().unwrap().path().join("ailleurs")).unwrap();
}

#[test]
fn change_entre_temps() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let l = pc.pf().join("Studio Essai\\Fauxprog");
    let x: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.chemin == l.display().to_string()).collect();
    assert_eq!(x[0].niveau, Niveau::Sur);
    // Une sauvegarde arrive après que la personne a dit oui.
    pc.fichier(l.join("Saves\\partie.sav"), 3);
    assert!(les_deux(&pc, &e, &x, true)[0].1 == Suite::Refuse(Refus::Change) && l.join("Saves\\partie.sav").exists());
}

#[test]
fn programme_ouvert() {
    let pc = Pc::neuf();
    let p = pc.installer("copie");
    let e = Empreinte::de(&p, &pc);
    // Une copie de ce programme d'essai, ouverte depuis son dossier.
    let d = pc.donnees[2].join("Studio Essai\\Fauxprog");
    std::fs::copy(std::env::current_exe().unwrap(), d.join("ouvert.exe")).unwrap();
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(d.join("ouvert.exe")).args(["--ignored", "dormir"]).env("ESSAI_DORMIR", "1").creation_flags(0x0800_0000).stdout(std::process::Stdio::null()).spawn().unwrap();
    let r = pc.chercher(&e, true);
    c.kill().unwrap();
    c.wait().unwrap();
    assert!(r.laisses.contains(&(d.display().to_string(), Refus::Ouvert("ouvert.exe".into()))), "{:?}", r.laisses);
}
#[test]
#[ignore = "seulement pour l'essai du programme ouvert"]
fn dormir() {
    if std::env::var_os("ESSAI_DORMIR").is_some() {
        std::thread::sleep(std::time::Duration::from_secs(20));
    }
}

#[test]
fn programme_encore_la() {
    let pc = Pc::neuf();
    let p = pc.installer("copie");
    // Pas de restes pour un programme installé, sauf si on force.
    assert_eq!(chercher(&Empreinte::de(&p, &pc), &pc, false, &NON), Err(Refus::Installe));
    // Un autre est dans son dossier : le dossier reste, donc sa ligne ne se coche pas non plus. Sans elle, il ne pourrait plus se désinstaller.
    pc.t(&format!("{U}\\Jeu"), "DisplayName", "Jeu tout autre");
    pc.t(&format!("{U}\\Jeu"), "InstallLocation", &pc.pf().join("Studio Essai\\Fauxprog\\jeux").display().to_string());
    let r = pc.chercher(&Empreinte::de(&p, &pc), true);
    let k = r.trouves.iter().find(|x| x.chemin == format!("{U}\\Fauxprog")).unwrap();
    assert!(k.niveau == Niveau::Doute && k.raisons == [Raison::SaCle, Raison::CibleEncoreLa]);
    // Un programme de Windows Installer dont on ne connaît pas le dossier : pareil.
    pc.t(&format!("{U}\\{{0F0F0F0F-1111-2222-3333-444455556666}}"), "DisplayName", "Inconnu au bataillon");
    pc.t(&format!("{U}\\{{0F0F0F0F-1111-2222-3333-444455556666}}"), "UninstallString", "MsiExec.exe /X{0F0F0F0F-1111-2222-3333-444455556666}");
    let r = pc.chercher(&Empreinte::de(&pc.programme("Inconnu au bataillon"), &pc), true);
    assert!(r.trouves.len() == 1 && r.trouves[0].niveau == Niveau::Doute);
}

#[test]
fn pilote_dans_le_dossier() {
    // Le cas des anti-triche : le pilote de démarrage est dans le dossier du programme.
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let d = pc.pf().join("Studio Essai\\Fauxprog");
    pc.fichier(d.join("fp.sys"), 9);
    // Un fichier de pilote que Windows ne connaît pas (ou plus) : un doute.
    let r = pc.chercher(&e, true);
    let x = r.trouves.iter().find(|x| x.chemin == d.display().to_string()).unwrap().clone();
    assert!(x.niveau == Niveau::Doute && x.raisons.contains(&Raison::ContientPilote) && pc.vus(&r, Niveau::Sur).iter().all(|x| x.contains("Software") || x.contains("SOFTWARE\\Fauxprog")), "{:?}", pc.vus(&r, Niveau::Sur));
    // Windows s'en sert : jamais, même coché.
    pc.service("FauxprogPilote", 1, &format!("\\??\\{}", d.join("fp.sys").display()));
    let r = pc.chercher(&e, true);
    assert!(r.laisses.contains(&(d.display().to_string(), Refus::Pilote)) && r.laisses.contains(&("FauxprogPilote".into(), Refus::Pilote)));
    assert_eq!(les_deux(&pc, &e, &[x], true)[0].1, Suite::Refuse(Refus::Absent));
    assert!(d.exists() && pc.registre.existe(&format!("{S}\\FauxprogPilote")));
}

#[test]
fn groupe_du_menu() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let g = pc.menus[1].join("Studio Essai");
    let groupe = |r: &Restes| r.trouves.iter().any(|x| x.chemin == g.display().to_string());
    pc.fichier(g.join("Site web.url"), 5);
    assert!(groupe(&pc.chercher(&e, true)));
    // Un raccourci vers un autre programme, ou autre chose qu'un raccourci : seulement le sien.
    raccourcis::ecrire(&g.join("Autre.lnk"), &pc.pf().join("Autre\\a.exe")).unwrap();
    assert!(!groupe(&pc.chercher(&e, true)));
    std::fs::remove_file(g.join("Autre.lnk")).unwrap();
    pc.fichier(g.join("notes.txt"), 5);
    let r = pc.chercher(&e, true);
    assert!(!groupe(&r) && r.trouves.iter().any(|x| x.chemin == g.join("Fauxprog.lnk").display().to_string()));
}

#[test]
fn sauvegarde_abimee() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| x.genre == Genre::Cle && !x.droits).collect();
    let s = pc.sauvegarde();
    assert_eq!(dans(&pc, &e, &v, true, &s)[0].1, Suite::Fait);
    let f = s.join("registre-compte.reg");
    let bon = desinstaller::registre::lire_reg(&std::fs::read(&f).unwrap()).unwrap();
    let base = format!("HKEY_CURRENT_USER\\{}", pc.cle);
    for ajout in [format!("[-{base}\\HKCU\\Software\\Studio Essai]"), format!("[{base}\\HKLM\\SOFTWARE\\Truc]"), format!("[{base}\\HKCU\\Software\\Microsoft\\Truc]"), "[HKEY_CURRENT_USER\\Environment]".into(), "\"x\"=-".into(), format!("\r[{base}\\HKCU\\Software\\Autre]"), format!(" [{base}\\HKCU\\Software\\Autre]")] {
        std::fs::write(&f, desinstaller::registre::octets_reg(&format!("{bon}{ajout}\r\n"))).unwrap();
        let r = remettre(&s, false, &pc).unwrap();
        assert!(r.remis == 0 && r.rates.len() == 1, "{ajout} {r:?}");
    }
    assert!(!pc.registre.existe("HKCU\\Software\\Studio Essai\\Fauxprog"));
    std::fs::write(&f, desinstaller::registre::octets_reg(&bon)).unwrap();
    assert_eq!(remettre(&s, false, &pc).unwrap().remis, 1);
    assert!(pc.registre.existe("HKCU\\Software\\Studio Essai\\Fauxprog"));
}

#[test]
fn sans_sauvegarde_rien_ne_part() {
    let pc = Pc::neuf();
    let e = Empreinte::de(&pc.installer("copie"), &pc);
    let v: Vec<Reste> = pc.chercher(&e, true).trouves.into_iter().filter(|x| !x.droits).collect();
    let avant = pc.photo();
    assert!(supprimer(&e, &v, true, false, &pc, &pc.base.join("absent"), &mut |_| {}).is_err());
    assert_eq!(pc.photo(), avant);
}
