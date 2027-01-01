//! Onglet Confidentialité : ce que Windows et les applis envoient ou retiennent. Même contenu que Confidentialite.ps1.
//! Les réglages de Windows attendent « Appliquer les paramètres », comme ceux de Réglages ; ceux des applis changent tout de suite, comme dans Applis.
use super::*;
use crate::choix::{Partie as Quoi, Valeur};
use crate::moteur::{Lu, Reglages};
use crate::pc;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};

pub const TEXTES: &[(&str, &str)] = &[("Module trouvé : celui de %1.", "Module found: %1."), ("Module trouvé : celui d'%1.", "Module found: %1.")];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

#[derive(Default)]
pub struct Ici {
    cherche: bool,
    /// Les applis avec un module de rapport et le nom de ce module, cherchées une fois par ouverture d'Opti Monor.
    rapporteurs: Option<Vec<(String, String)>>,
}

// ------------------------------------------------ Chercher (lecture seule) ------

const A_ELLE: &str = "module à elle";
/// Un fichier livré avec une appli, dont le seul rôle est d'envoyer un rapport quand elle plante.
fn module(fichier: &str) -> Option<&'static str> {
    let n = fichier.to_lowercase();
    if !n.ends_with(".exe") && !n.ends_with(".dll") {
        return None;
    }
    let commence = |v: &[&str]| v.iter().any(|x| n.starts_with(x));
    let sien = ["crash_report", "crashreport", "crash_sender", "crashsender", "crash_handler", "crashhandler", "crash_dump", "crashdump"];
    Some(match () {
        _ if commence(&["crashpad_handler", "crashpad_wer", "crashpad."]) => "Crashpad",
        _ if n.contains("sentry") => "Sentry",
        _ if commence(&["bssndrpt", "bugsplat"]) => "BugSplat",
        _ if commence(&["unitycrashhandler"]) => "Unity",
        _ if commence(&["crashreportclient"]) => "Unreal Engine",
        _ if sien.iter().any(|x| n.contains(x)) => A_ELLE,
        _ => return None,
    })
}
/// Le module trouvé dans ce dossier. Trois niveaux suffisent, et un très gros dossier ne doit pas faire attendre.
/// `autres` : les dossiers des autres applis. Les jeux de Steam sont dans celui de Steam, mais ne sont pas Steam.
fn chercher(dossier: &Path, autres: &[String]) -> Option<&'static str> {
    let mut file = VecDeque::from([(dossier.to_path_buf(), 0)]);
    let mut vus = 0;
    while let Some((d, niveau)) = file.pop_front().filter(|_| vus < 600) {
        vus += 1;
        let Ok(v) = std::fs::read_dir(&d) else { continue }; // un dossier protégé : les autres suffisent
        let mut dossiers: Vec<PathBuf> = vec![];
        for x in v.flatten() {
            let Ok(genre) = x.file_type() else { continue };
            if genre.is_dir() {
                dossiers.push(x.path());
            } else if let Some(m) = module(&x.file_name().to_string_lossy()) {
                return Some(m);
            }
        }
        if niveau < 3 {
            file.extend(dossiers.into_iter().filter(|d| !autres.iter().any(|a| a.eq_ignore_ascii_case(&d.to_string_lossy()))).map(|d| (d, niveau + 1)));
        }
    }
    None
}
fn dossiers_installes() -> Vec<(String, String)> {
    let racine = |v: &str| pc::etendre(v).to_lowercase();
    let trop = ["%ProgramFiles%", "%ProgramFiles(x86)%", "%ProgramData%", "%LOCALAPPDATA%", "%APPDATA%"].map(racine);
    let windows = racine("%SystemRoot%");
    pc::installes().into_iter().filter(|a| pc::lire_nombre(&a.cle, "SystemComponent") != Some(1)).filter_map(|a| {
        let mut d = a.dossier.clone();
        if d.is_empty() {
            // Souvent, seule l'icône dit où est l'appli : « C:\...\appli.exe,0 ».
            let i = a.icone.trim_matches(['"', ' ']);
            let i = i.rsplit_once(',').filter(|x| x.1.trim_start_matches('-').chars().all(|c| c.is_ascii_digit())).map_or(i, |x| x.0).trim_matches('"');
            if i.to_lowercase().ends_with(".exe") {
                d = Path::new(i).parent()?.display().to_string();
            }
        }
        let d = d.replace('/', "\\").trim_end_matches('\\').to_string();
        let bas = d.to_lowercase();
        // Ni un disque entier, ni Windows, ni un dossier qui contient toutes les applis.
        (d.len() > 3 && d.as_bytes()[1] == b':' && !bas.starts_with(&windows) && !trop.contains(&bas)).then_some((a.nom, d))
    }).collect()
}
fn rapporteurs() -> Vec<(String, String)> {
    let applis = dossiers_installes();
    let mut v: Vec<(String, String)> = vec![];
    for (nom, d) in &applis {
        if v.iter().any(|x| x.0 == *nom) {
            continue;
        }
        let dedans = format!("{}\\", d.to_lowercase());
        let autres: Vec<String> = applis.iter().filter(|a| a.1.to_lowercase().starts_with(&dedans)).map(|a| a.1.clone()).collect();
        if let Some(m) = chercher(Path::new(d), &autres) {
            v.push((nom.clone(), m.into()));
        }
    }
    v.sort_by_key(|x| x.0.to_lowercase());
    v
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        // Un réglage changé dans l'appli elle-même se voit à chaque retour ici.
        c.agir(Action::faire(Page::Applis, "voir-relire", Value::Null));
        if self.rapporteurs.is_none() && !self.cherche {
            self.cherche = true;
            c.faire("rapporteurs", rapporteurs);
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("Ce que Windows et tes applis envoient ou retiennent sur toi. Un interrupteur allumé veut dire que c'est activé. Rien n'est coupé sans ton accord. Pour Windows, « Revenir à mon état d'origine », dans Réglages, remet tout comme avant.");
        let Some(regs) = e.lu::<Reglages>() else { return Contenu { intro, ..Default::default() } };
        let libre = e.libre();
        // Ce qui est encore activé, d'après ce que le PC a vraiment.
        let actif = |l: &Lu| matches!(l, Lu::Active | Lu::Partiel);
        let windows: Vec<Lu> = regs.catalogue.tous().filter(|r| r.page == Page::Confidentialite).map(|r| regs.lu(&r.id)).filter(|l| *l != Lu::Absent).collect();
        let applis = applis::vie_privee(e);
        let reglables: Vec<Lu> = applis.iter().filter_map(|a| a.lu).filter(|l| *l != Lu::Absent).collect();
        let guides = applis.iter().filter(|a| a.lu.is_none()).count();
        let (w, a) = (windows.iter().filter(|l| actif(l)).count(), reglables.iter().filter(|l| actif(l)).count());
        let total = w + a;
        let illisibles = windows.iter().chain(&reglables).filter(|l| **l == Lu::Inconnu).count();
        let titre = match (total, illisibles) {
            (2.., _) => tf("%1 réglages sont encore activés", &[&total]),
            (1, _) => t("1 réglage est encore activé"),
            (_, 0) => t("Tout ce qui se coupe ici est coupé"),
            _ => t("Tout ce qui se lit ici est coupé"),
        };
        let mut phrases = vec![tf("Activés dans Windows : %1 sur %2", &[&w, &windows.len()])];
        if !reglables.is_empty() {
            phrases.push(tf("Dans tes applis : %1 sur %2", &[&a, &reglables.len()]));
        }
        match illisibles {
            0 => {}
            1 => phrases.push(t("Un réglage n'a pas pu être lu")),
            n => phrases.push(tf("%1 réglages n'ont pas pu être lus", &[&n])),
        }
        let mut detail = format!("{}.", phrases.join(". "));
        match guides {
            0 => {}
            1 => detail += &t(" Et une appli à vérifier toi-même."),
            n => detail += &tf(" Et %1 applis à vérifier toi-même.", &[&n]),
        }
        let (icone, ton) = if total + illisibles > 0 { ('\u{E7BA}', Ton::Alerte) } else { ('\u{E73E}', Ton::Bien) };
        let mut bilan = Ligne::nouvelle(titre, detail).signe(icone, ton);
        // Ces réglages valent pour tout le PC, pas pour un profil.
        if w > 0 && e.vue_active() {
            bilan = bilan.bouton(B::plein(t("Tout couper dans Windows"), Action::faire(Page::Confidentialite, "couper", Value::Null)).si(libre));
        }
        let mut parties = vec![Partie::lignes("", vec![bilan])];
        parties.extend(reglages::groupes(e, Page::Confidentialite));
        if !applis.is_empty() {
            parties.push(Partie::lignes(t("Tes applis"), applis.iter().map(|a| a.ligne.clone()).collect()));
        }
        // Une appli déjà réglée plus haut n'est pas montrée deux fois.
        let autres: Vec<Ligne> = self.rapporteurs.iter().flatten().filter(|r| !applis.iter().any(|a| a.nom == r.0)).map(|(nom, m)| {
            let quoi = match m.as_str() {
                A_ELLE => t("Module trouvé : le sien."),
                m if m.starts_with(['A', 'E', 'I', 'O', 'U', 'Y', 'É']) => tf("Module trouvé : celui d'%1.", &[&m]),
                m => tf("Module trouvé : celui de %1.", &[&m]),
            };
            Ligne::nouvelle(nom, quoi)
        }).collect();
        let texte = t(match (&self.rapporteurs, autres.is_empty()) {
            (None, _) => "Je regarde dans les dossiers de tes applis...",
            (_, true) => "Aucune autre appli avec un module de rapport connu.",
            _ => "Ces applis contiennent un module qui peut envoyer un rapport quand elles plantent. Opti Monor ne peut pas dire s'il est actif : regarde dans leurs paramètres. Ne supprime pas ces fichiers, l'appli pourrait ne plus s'ouvrir.",
        });
        parties.push(Partie::lignes(t("Rapports de plantage dans tes autres applis"), autres).texte(texte));
        parties.push(Partie::nouvelle("", vec![Bloc::Texte(t("Et Opti Monor ? Il n'envoie aucune donnée sur toi. Il va sur Internet seulement pour chercher des mises à jour, installer ce que tu demandes ou ouvrir un site."), Ton::Discret), Bloc::Texte(t("Dans son lecteur de musique, quand les paroles sont affichées, lrclib.net reçoit le titre, l'artiste, l'album et la durée. Wikipédia reçoit le nom de l'artiste, seulement quand tu ouvres sa page."), Ton::Discret)]));
        Contenu { intro, filtre: true, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, _: &Value, c: &mut Ctx) {
        if quoi == "couper" {
            // Prépare tout, puis montre ce que ça change : rien n'est fait avant l'accord.
            let Some(r) = c.e.lu::<Reglages>().cloned() else { return };
            for x in r.catalogue.tous().filter(|x| x.page == Page::Confidentialite && matches!(r.lu(&x.id), Lu::Active | Lu::Partiel)) {
                c.e.mettre(Quoi::Reglage, &x.id, Some(Valeur::Texte("Desactive".into())));
            }
            c.agir(Action::Appliquer(None));
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, _: &mut Ctx) {
        if quoi == "rapporteurs" {
            self.rapporteurs = prendre(r);
            self.cherche = false;
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn les_modules_de_rapport() {
        assert_eq!(["crashpad_handler.exe", "Sentry.dll", "BsSndRpt64.exe", "UnityCrashHandler64.exe", "CrashReportClient.exe", "MyCrash_Sender.exe", "crash.txt", "jeu.exe"].map(module), [Some("Crashpad"), Some("Sentry"), Some("BugSplat"), Some("Unity"), Some("Unreal Engine"), Some(A_ELLE), None, None]);
        let d = std::env::temp_dir().join(format!("opti-modules-{}", std::process::id()));
        let jeu = d.join("jeux\\un");
        std::fs::create_dir_all(&jeu).unwrap();
        std::fs::write(jeu.join("sentry.dll"), "").unwrap();
        assert_eq!(chercher(&d, &[]), Some("Sentry"));
        assert_eq!(chercher(&d, &[jeu.display().to_string().to_uppercase()]), None, "le dossier d'un autre");
        std::fs::remove_dir_all(d).unwrap();
    }
}
