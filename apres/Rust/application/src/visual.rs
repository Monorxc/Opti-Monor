//! Les bibliothèques Visual C++ de Microsoft : lesquelles sont là, lesquelles sont abîmées, et les remettre à neuf.
//! Une remise à neuf télécharge d'abord chez Microsoft et vérifie chaque fichier : rien n'est retiré tant que tout n'est pas prêt à être réinstallé.
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::pc::{self, Installe, Rendu};
use serde_json::json;
use crate::app::Action;
use crate::choix::Fiche;
use crate::etat::Page;
use crate::onglets::{Bloc, Droite, Ligne, Partie, Ton, B};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub const TEXTES: &[(&str, &str)] = &[
    ("Visual C++, pour ouvrir les jeux", "Visual C++, needed to open games"),
    ("Tout remettre à neuf", "Refresh them all"),
    ("Si un jeu ne s'ouvre plus, ou dit qu'il manque un fichier MSVCP, MSVCR ou VCRUNTIME. Chaque version présente est retirée, puis réinstallée depuis le site de Microsoft.", "If a game no longer opens, or says an MSVCP, MSVCR or VCRUNTIME file is missing. Each version present is removed, then installed again from Microsoft's website."),
    ("Remettre à neuf", "Refresh"),
    ("Visual C++ 2015 et après", "Visual C++ 2015 and later"),
    ("%1 bits : %2", "%1-bit: %2"),
    ("%1 bits : absente", "%1-bit: missing"),
    ("Pas sur ce PC. Un jeu qui en a besoin l'installe d'habitude lui-même.", "Not on this PC. A game that needs it usually installs it by itself."),
    ("Abîmée : il manque %1. Remets-la à neuf.", "Damaged: %1 is missing. Refresh it."),
    ("Une ancienne version est restée à côté : la remise à neuf l'enlève.", "An older version is still there: a refresh removes it."),
    ("Remettre Visual C++ à neuf ?", "Refresh Visual C++?"),
    ("Installer %1 ?", "Install %1?"),
    ("Désinstaller %1 ?", "Uninstall %1?"),
    ("Opti Monor télécharge tout chez Microsoft et vérifie chaque fichier avant de toucher à quoi que ce soit. Ferme tes jeux et tes logiciels avant. Quelques minutes, sans autre fenêtre à suivre.", "Opti Monor downloads everything from Microsoft and checks each file before touching anything. Close your games and programs first. It takes a few minutes, with no other window to follow."),
    ("Les jeux et les logiciels qui s'en servent ne s'ouvriront plus. Elle ne ralentit rien et prend très peu de place : retire-la seulement si tu sais pourquoi. Tu pourras la réinstaller ici.", "The games and programs that use it will no longer open. It slows nothing down and takes very little space: remove it only if you know why. You can install it again here."),
    ("retirée, puis réinstallée", "removed, then installed again"),
    ("réparée sur place : presque tous les logiciels s'en servent", "repaired in place: almost every program uses it"),
    ("installée", "installed"),
    ("retirée", "removed"),
    ("Désinstaller", "Uninstall"),
    ("Visual C++ : préparation", "Visual C++: getting ready"),
    ("Téléchargement chez Microsoft : %1 (%2 sur %3)", "Downloading from Microsoft: %1 (%2 of %3)"),
    ("%1 : je la retire (%2 sur %3)", "%1: removing it (%2 of %3)"),
    ("%1 : je l'installe (%2 sur %3)", "%1: installing it (%2 of %3)"),
    ("%1, %2 bits", "%1, %2-bit"),
    ("Visual C++ est remis à neuf.", "Visual C++ has been refreshed."),
    ("C'est retiré. Tu peux réinstaller cette version ici quand tu veux.", "It is removed. You can install this version again here whenever you want."),
    ("Finir la remise à neuf", "Finish refreshing"),
    ("Finir", "Finish"),
    ("Elle s'est arrêtée au milieu : il manque peut-être une version à ton PC.", "It stopped halfway: your PC may be missing a version."),
    ("Le fichier de Microsoft ne s'est pas ouvert (code %1), rien n'a été changé.", "Microsoft's file did not open (code %1), nothing was changed."),
    ("réparée sur place", "repaired in place"),
    ("toujours abîmée (code %1)", "still damaged (code %1)"),
    ("Visual C++ : tout n'a pas marché.", "Visual C++: not everything worked."),
    ("Redémarre ton PC pour finir : un fichier était en cours d'utilisation.", "Restart your PC to finish: a file was in use."),
    ("Pour ce qui a raté : redémarre ton PC, puis réessaie.", "For what failed: restart your PC, then try again."),
    ("Le fichier reçu n'est pas celui de Microsoft : il a été supprimé.", "The file received is not Microsoft's: it was deleted."),
    ("Téléchargement impossible, rien n'a été changé. %1", "Download failed, nothing was changed. %1"),
    ("toujours absente (code %1)", "still missing (code %1)"),
    ("Windows n'a pas voulu la retirer (code %1)", "Windows refused to remove it (code %1)"),
    ("en place", "in place"),
    ("Montrer sa fenêtre", "Show its window"),
    ("Sa fenêtre n'est pas encore ouverte : le téléchargement continue.", "Its window is not open yet: the download is still running."),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("visual", travailler)];

const MICROSOFT: &str = "Microsoft Corporation";
/// Son adresse chez Microsoft, et son empreinte (celles que publie winget). Sans empreinte : Microsoft le remplace à chaque version, sa signature suffit.
struct Fichier(&'static str, &'static str);
pub struct Genre {
    pub cle: &'static str,
    nom: &'static str,
    /// Comment la reconnaître dans les programmes installés.
    dit: &'static [&'static str],
    /// 32 bits, puis 64 bits.
    fichiers: [Fichier; 2],
    /// Ce qu'elle pose dans le dossier de Windows. Vide : Windows a aussi les siens, leur présence ne prouve rien.
    dll: &'static [&'static str],
}
pub const GENRES: &[Genre] = &[
    Genre {
        cle: "2005",
        nom: "Visual C++ 2005",
        dit: &["C++ 2005"],
        fichiers: [
            Fichier("https://download.microsoft.com/download/8/B/4/8B42259F-5D70-43F4-AC2E-4B208FD8D66A/vcredist_x86.EXE", "8648C5FC29C44B9112FE52F9A33F80E7FC42D10F3B5B42B2121542A13E44ADFD"),
            Fichier("https://download.microsoft.com/download/8/B/4/8B42259F-5D70-43F4-AC2E-4B208FD8D66A/vcredist_x64.EXE", "4487570BD86E2E1AAC29DB2A1D0A91EB63361FCAAC570808EB327CD4E0E2240D"),
        ],
        dll: &[],
    },
    Genre {
        cle: "2008",
        nom: "Visual C++ 2008",
        dit: &["C++ 2008"],
        fichiers: [
            Fichier("https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x86.exe", "8742BCBF24EF328A72D2A27B693CC7071E38D3BB4B9B44DEC42AA3D2C8D61D92"),
            Fichier("https://download.microsoft.com/download/5/D/8/5D8C65CB-C849-4025-8E95-C3966CAFD8AE/vcredist_x64.exe", "C5E273A4A16AB4D5471E91C7477719A2F45DDADB76C7F98A38FA5074A6838654"),
        ],
        dll: &[],
    },
    Genre {
        cle: "2010",
        nom: "Visual C++ 2010",
        dit: &["C++ 2010"],
        fichiers: [
            Fichier("https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x86.exe", "99DCE3C841CC6028560830F7866C9CE2928C98CF3256892EF8E6CF755147B0D8"),
            Fichier("https://download.microsoft.com/download/1/6/5/165255E7-1014-4D0A-B094-B6A430A6BFFC/vcredist_x64.exe", "F3B7A76D84D23F91957AA18456A14B4E90609E4CE8194C5653384ED38DADA6F3"),
        ],
        dll: &["msvcr100.dll", "msvcp100.dll"],
    },
    Genre {
        cle: "2012",
        nom: "Visual C++ 2012",
        dit: &["C++ 2012"],
        fichiers: [
            Fichier("https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x86.exe", "B924AD8062EAF4E70437C8BE50FA612162795FF0839479546CE907FFA8D6E386"),
            Fichier("https://download.microsoft.com/download/1/6/B/16B06F60-3B20-4FF2-B699-5E9B7962F9AE/VSU_4/vcredist_x64.exe", "681BE3E5BA9FD3DA02C09D7E565ADFA078640ED66A0D58583EFAD2C1E3CC4064"),
        ],
        dll: &["msvcr110.dll", "msvcp110.dll"],
    },
    Genre {
        cle: "2013",
        nom: "Visual C++ 2013",
        dit: &["C++ 2013"],
        fichiers: [
            Fichier("https://download.visualstudio.microsoft.com/download/pr/10912113/5da66ddebb0ad32ebd4b922fd82e8e25/vcredist_x86.exe", "53B605D1100AB0A88B867447BBF9274B5938125024BA01F5105A9E178A3DCDBD"),
            Fichier("https://download.visualstudio.microsoft.com/download/pr/10912041/cee5d6bca2ddbcd039da727bf4acb48a/vcredist_x64.exe", "A4BBA7701E355AE29C403431F871A537897C363E215CAFE706615E270984F17C"),
        ],
        dll: &["msvcr120.dll", "msvcp120.dll"],
    },
    Genre {
        cle: "v14",
        nom: "Visual C++ 2015 et après",
        dit: &["C++ v14", "C++ 2015", "C++ 2017", "C++ 2019", "C++ 2022"],
        fichiers: [Fichier("https://aka.ms/vc14/vc_redist.x86.exe", ""), Fichier("https://aka.ms/vc14/vc_redist.x64.exe", "")],
        dll: &["vcruntime140.dll", "msvcp140.dll"],
    },
];
impl Genre {
    pub fn nom(&self) -> String {
        t(self.nom)
    }
    /// Presque tous les logiciels s'en servent, même ouverts en ce moment : elle se répare, elle ne se retire pas.
    pub fn commune(&self) -> bool {
        self.cle == "v14"
    }
    /// Windows les retire lui-même (msiexec). Les suivantes ont leur propre programme, gardé sur le PC.
    fn ancienne(&self) -> bool {
        matches!(self.cle, "2005" | "2008" | "2010")
    }
}

// ------------------------------------------------------------- Ce qui est là ------

/// Une version, en 32 ou en 64 bits.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Une {
    pub cle: String,
    pub x64: bool,
    /// Vide : pas là. Plusieurs : une ancienne est restée.
    pub versions: Vec<String>,
    /// Les fichiers qu'elle devrait avoir posés, et qui n'y sont pas.
    pub manque: Vec<String>,
    /// Sa remise à neuf s'est arrêtée au milieu : le PC s'est éteint, par exemple.
    pub coupee: bool,
}
fn trouver(g: &Genre, x64: bool, tous: &[Installe]) -> Vec<Installe> {
    tous.iter()
        .filter(|i| i.cle.starts_with("HKLM:") && i.nom.starts_with("Microsoft Visual C++") && i.nom.contains("Redistributable") && !i.nom.to_lowercase().contains("arm64"))
        .filter(|i| i.nom.to_lowercase().contains("x64") == x64 && g.dit.iter().any(|d| i.nom.contains(d)))
        .cloned()
        .collect()
}
fn fichiers_absents(g: &Genre, x64: bool, versions: &[String]) -> Vec<String> {
    // Opti Monor est un programme 64 bits : System32 est bien le dossier 64 bits.
    let ou = PathBuf::from(pc::systeme32("")).join(if x64 { "." } else { "..\\SysWOW64" });
    // Arrivé avec la 14.20, en 64 bits seulement.
    let recente = g.commune() && x64 && versions.iter().any(|v| v.split('.').nth(1).and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n >= 20));
    g.dll.iter().copied().chain(recente.then_some("vcruntime140_1.dll")).filter(|f| !ou.join(f).is_file()).map(String::from).collect()
}
fn lire_une(g: &Genre, x64: bool, tous: &[Installe]) -> Une {
    let versions: Vec<String> = trouver(g, x64, tous).into_iter().map(|i| i.version).collect();
    // Sans elle, ses fichiers n'ont pas à être là.
    let manque = if versions.is_empty() { vec![] } else { fichiers_absents(g, x64, &versions) };
    Une { cle: g.cle.into(), x64, versions, manque, coupee: false }
}
/// Toutes, dans l'ordre de `GENRES`, 32 bits puis 64 bits.
pub fn lire() -> Vec<Une> {
    let tous = pc::installes();
    let coupees = pc::lire_texte(EN_COURS, VERSIONS);
    GENRES.iter().flat_map(|g| [lire_une(g, false, &tous), lire_une(g, true, &tous)]).map(|u| Une { coupee: coupees.split(',').any(|c| c == u.cle), ..u }).collect()
}
/// Les versions en train d'être remises à neuf, notées avant le premier retrait et effacées à la fin : si le PC s'éteint au milieu, l'onglet propose de finir. Dans une partie de Windows que seul un administrateur peut écrire.
const EN_COURS: &str = "HKLM:\\SOFTWARE\\Opti Monor Visual C++";
const VERSIONS: &str = "Versions";

fn restantes(notees: &str, garder: &dyn Fn(&str) -> bool, plus: &[&str]) -> Vec<String> {
    GENRES.iter().map(|g| g.cle).filter(|c| plus.contains(c) || notees.split(',').any(|x| x == *c) && garder(c)).map(String::from).collect()
}
fn noter(garder: &dyn Fn(&str) -> bool, plus: &[&str]) -> Rendu<()> {
    let v = restantes(&pc::lire_texte(EN_COURS, VERSIONS), garder, plus);
    if v.is_empty() { pc::enlever_cle(EN_COURS) } else { pc::ecrire(EN_COURS, VERSIONS, &pc::Reg::Texte(v.join(","))) }
}

// --------------------------------------------------------------- Le travail ------

/// 0 : fait. 3010 et 1641 : fait, un redémarrage finira. 1638 : une plus récente est déjà là. 1605 et 1614 : elle n'y était plus.
fn bon(code: i32) -> bool {
    matches!(code, 0 | 3010 | 1641 | 1638 | 1605 | 1614)
}
/// Lance un programme d'installation sans fenêtre. Windows n'en fait qu'une à la fois : s'il est occupé (1618), on attend un peu.
fn faire(exe: &str, args: &[&str]) -> i32 {
    let mut code = -1;
    for _ in 0..12 {
        code = pc::faire_commande(exe, args, 900).map_or(-1, |s| s.code);
        if code != 1618 {
            break;
        }
        std::thread::sleep(Duration::from_secs(10));
    }
    code
}
fn numero(cle: &str) -> Option<&str> {
    let n = cle.rsplit('\\').next()?;
    let dedans = n.strip_prefix('{')?.strip_suffix('}')?;
    (dedans.len() == 36 && dedans.bytes().all(|c| c.is_ascii_hexdigit() || c == b'-')).then_some(n)
}
/// Le programme que Microsoft a gardé sur le PC pour la retirer ou la réparer. Seulement s'il est encore bien signé.
fn garde(i: &Installe) -> Option<String> {
    let f = i.retrait.strip_prefix('"')?.split('"').next()?;
    (Path::new(f).is_file() && pc::organisation(Path::new(f)).as_deref() == Some(MICROSOFT)).then(|| f.to_string())
}
fn retirer(g: &Genre, i: &Installe, neuf: Option<&Path>) -> i32 {
    if g.ancienne() {
        return numero(&i.cle).map_or(-1, |n| faire(&pc::systeme32("msiexec.exe"), &["/X", n, "/qn", "/norestart"]));
    }
    // Le programme gardé a pu disparaître : celui qui vient d'être téléchargé sait la retirer aussi.
    match garde(i).or_else(|| neuf.map(|f| f.display().to_string())) {
        Some(f) => faire(&f, &["/uninstall", "/quiet", "/norestart"]),
        None => -1,
    }
}
/// Le paquet 2005 se déplie d'abord : Windows installe ensuite ce qu'il contient. Fait avant tout retrait, pour ne rien enlever si le paquet ne s'ouvre pas.
fn deplier(f: &Path) -> Rendu<PathBuf> {
    let ou = f.with_extension("");
    let msi = ou.join("vcredist.msi");
    effet(&format!("dossier {}", ou.display()), || std::fs::create_dir_all(&ou))?;
    let code = faire(&f.display().to_string(), &["/Q", "/C", &format!("/T:{}", ou.display())]);
    if pc::a_blanc() || (bon(code) && msi.is_file()) { Ok(msi) } else { Err(tf("Le fichier de Microsoft ne s'est pas ouvert (code %1), rien n'a été changé.", &[&code])) }
}
/// `reparer` : seulement si elle est là. Sinon, Windows refuserait et elle resterait absente.
fn installer(g: &Genre, f: &Path, reparer: bool) -> i32 {
    let exe = f.display().to_string();
    match g.cle {
        "2005" => faire(&pc::systeme32("msiexec.exe"), &[if reparer { "/fvomus" } else { "/i" }, &exe, "/qn", "/norestart"]),
        "2008" => faire(&exe, &["/qn", "/norestart"]),
        "2010" if !reparer => faire(&exe, &["/quiet", "/norestart"]),
        _ => faire(&exe, &[if reparer { "/repair" } else { "/install" }, "/quiet", "/norestart"]),
    }
}
/// Un dossier que seuls les administrateurs peuvent remplir : personne ne peut y glisser un autre fichier avant qu'il soit lancé. Effacé à la fin.
struct Reserve(PathBuf);
impl Reserve {
    fn nouvelle() -> Rendu<Reserve> {
        let systeme = PathBuf::from(pc::systeme32(""));
        let d = systeme.parent().unwrap_or(Path::new("C:\\Windows")).join(format!("OptiMonorVC{}", std::process::id()));
        effet(&format!("dossier {}", d.display()), || std::fs::create_dir(&d))?;
        Ok(Reserve(d))
    }
}
impl Drop for Reserve {
    fn drop(&mut self) {
        let _ = effet(&format!("effacer {}", self.0.display()), || std::fs::remove_dir_all(&self.0));
    }
}
fn recevoir(f: &Fichier, vers: &Path) -> Rendu<()> {
    if pc::a_blanc() {
        std::thread::sleep(Duration::from_millis(150));
        return effet(&format!("recevoir {}", f.0), || Ok::<(), String>(()));
    }
    pc::telecharger(f.0, vers, &mut |_, _| true).map_err(|e| tf("Téléchargement impossible, rien n'a été changé. %1", &[&e]))?;
    let bon = if f.1.is_empty() { pc::organisation(vers).as_deref() == Some(MICROSOFT) } else { crate::remplacer::empreinte(vers).is_some_and(|e| e.eq_ignore_ascii_case(f.1)) };
    if bon {
        return Ok(());
    }
    let _ = std::fs::remove_file(vers);
    Err(tf("Téléchargement impossible, rien n'a été changé. %1", &[&t("Le fichier reçu n'est pas celui de Microsoft : il a été supprimé.")]))
}
fn nom_de(g: &Genre, x64: bool) -> String {
    tf("%1, %2 bits", &[&g.nom(), &if x64 { 64 } else { 32 }])
}
/// `{ "Quoi": "refaire" | "retirer", "Versions": ["2010"] }`. Rend `{ "Faits": [{ "Nom", "Ok", "Texte" }], "Redemarrer": bool }`.
fn travailler(arg: &Value, _: &Dossier, suivre: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let voulues: Vec<String> = liste(&arg["Versions"]).into_iter().map(mot).collect();
    let genres: Vec<&Genre> = GENRES.iter().filter(|g| voulues.iter().any(|v| v == g.cle)).collect();
    let retrait = mot(&arg["Quoi"]) == "retirer";
    let (mut faits, mut redemarrer) = (vec![], false);
    let avant = pc::installes();
    if retrait {
        let v: Vec<(&Genre, bool, Installe)> = genres.iter().filter(|g| !g.commune()).flat_map(|g| [false, true].map(|x| (*g, x))).flat_map(|(g, x)| trouver(g, x, &avant).into_iter().map(move |i| (g, x, i))).collect();
        for (n, (g, x64, i)) in v.iter().enumerate() {
            suivre(json!(tf("%1 : je la retire (%2 sur %3)", &[&nom_de(g, *x64), &(n + 1), &v.len()])));
            let code = retirer(g, i, None);
            redemarrer |= matches!(code, 3010 | 1641);
            let reste = !pc::a_blanc() && trouver(g, *x64, &pc::installes()).iter().any(|r| r.cle == i.cle);
            if !reste {
                let _ = noter(&|cle| cle != g.cle, &[]);
            }
            faits.push(json!({ "Nom": nom_de(g, *x64), "Ok": !reste, "Texte": if reste { tf("Windows n'a pas voulu la retirer (code %1)", &[&code]) } else { t("retirée") } }));
        }
        return Ok(json!({ "Quoi": "retirer", "Faits": faits, "Redemarrer": redemarrer }));
    }
    let v: Vec<(&Genre, bool)> = genres.iter().flat_map(|g| [(*g, false), (*g, true)]).collect();
    let reserve = Reserve::nouvelle()?;
    let ici = |g: &Genre, x64: bool| reserve.0.join(format!("vc{}_{}.exe", g.cle, if x64 { "x64" } else { "x86" }));
    // Tout d'abord ici, et vérifié : si Internet se coupe, rien n'a encore été retiré.
    let mut prets = vec![];
    for (n, (g, x64)) in v.iter().enumerate() {
        suivre(json!(tf("Téléchargement chez Microsoft : %1 (%2 sur %3)", &[&nom_de(g, *x64), &(n + 1), &v.len()])));
        let f = ici(g, *x64);
        recevoir(&g.fichiers[*x64 as usize], &f)?;
        prets.push(if g.cle == "2005" { deplier(&f)? } else { f });
    }
    noter(&|_| true, &genres.iter().map(|g| g.cle).collect::<Vec<_>>())?;
    for (n, ((g, x64), f)) in v.iter().zip(&prets).enumerate() {
        let rang = n + 1;
        let mut coincee = false;
        if !g.commune() {
            let siennes = trouver(g, *x64, &avant);
            for i in &siennes {
                suivre(json!(tf("%1 : je la retire (%2 sur %3)", &[&nom_de(g, *x64), &rang, &v.len()])));
                redemarrer |= matches!(retirer(g, i, Some(f)), 3010 | 1641);
            }
            // Windows n'a pas voulu la retirer : elle se répare sur place.
            coincee = !pc::a_blanc() && trouver(g, *x64, &pc::installes()).iter().any(|r| siennes.iter().any(|i| i.cle == r.cle));
        }
        suivre(json!(tf("%1 : je l'installe (%2 sur %3)", &[&nom_de(g, *x64), &rang, &v.len()])));
        let mut code = installer(g, f, coincee);
        redemarrer |= matches!(code, 3010 | 1641);
        let etat = lire_une(g, *x64, &pc::installes());
        if !coincee && (g.commune() || !bon(code) || etat.versions.is_empty() || !etat.manque.is_empty()) {
            // Une plus récente est déjà là : c'est son propre programme qui sait la réparer. Absente : c'est une installation qu'il faut refaire.
            let la = !etat.versions.is_empty();
            let sien = trouver(g, *x64, &pc::installes()).iter().find_map(garde).filter(|_| la && !g.ancienne());
            let second = installer(g, sien.as_deref().map_or(f, Path::new), la);
            redemarrer |= matches!(second, 3010 | 1641);
            // Le premier refus dit pourquoi ; le second n'en est souvent que la suite.
            if bon(code) {
                code = second;
            }
        }
        let fin = lire_une(g, *x64, &pc::installes());
        let ok = pc::a_blanc() || (!fin.versions.is_empty() && fin.manque.is_empty() && (!coincee || bon(code)));
        let texte = match (ok, fin.versions.is_empty()) {
            (true, _) => t(if coincee { "réparée sur place" } else { "en place" }),
            (_, true) => tf("toujours absente (code %1)", &[&code]),
            _ => tf("toujours abîmée (code %1)", &[&code]),
        };
        faits.push(json!({ "Nom": nom_de(g, *x64), "Ok": ok, "Texte": texte }));
    }
    // Ratée, ou coupée une autre fois : elle reste notée, et l'onglet propose toujours de finir.
    let tous = pc::installes();
    let _ = noter(&|cle| !pc::a_blanc() && GENRES.iter().find(|g| g.cle == cle).is_some_and(|g| [false, true].iter().any(|x| { let u = lire_une(g, *x, &tous); u.versions.is_empty() || !u.manque.is_empty() })), &[]);
    Ok(json!({ "Faits": faits, "Redemarrer": redemarrer }))
}

// ------------------------------------------------- Dans l'onglet Mises à jour ------

fn action(quoi: &str, v: Value) -> Action {
    Action::faire(Page::Maj, quoi, v)
}
fn demande(quoi: &str, versions: &[&str]) -> Value {
    json!({ "Quoi": quoi, "Versions": versions })
}
/// Le groupe de lignes. `libre` : aucune autre installation n'est en cours.
pub fn partie(etat: &[Une], libre: bool) -> Partie {
    let coupees: Vec<&str> = GENRES.iter().filter(|g| etat.iter().any(|u| u.cle == g.cle && u.coupee)).map(|g| g.cle).collect();
    let presentes: Vec<&str> = GENRES.iter().filter(|g| etat.iter().any(|u| u.cle == g.cle && (u.coupee || !u.versions.is_empty()))).map(|g| g.cle).collect();
    let abimee = etat.iter().any(|u| !u.manque.is_empty());
    let mut v = vec![];
    if !coupees.is_empty() {
        v.push(Ligne::nouvelle(t("Finir la remise à neuf"), t("Elle s'est arrêtée au milieu : il manque peut-être une version à ton PC.")).ton(Ton::Alerte).bouton(B::plein(t("Finir"), action("voir-vc", demande("refaire", &coupees))).si(libre)));
    }
    if !presentes.is_empty() {
        let b = if abimee { B::plein(t("Tout remettre à neuf"), action("voir-vc", demande("refaire", &presentes))) } else { B::simple(t("Tout remettre à neuf"), action("voir-vc", demande("refaire", &presentes))) };
        v.push(Ligne::nouvelle(t("Tout remettre à neuf"), t("Si un jeu ne s'ouvre plus, ou dit qu'il manque un fichier MSVCP, MSVCR ou VCRUNTIME. Chaque version présente est retirée, puis réinstallée depuis le site de Microsoft.")).bouton(b.si(libre)).mots("redistribuable redistributable vcredist runtime dll msvcp140 vcruntime140 c++"));
    }
    for g in GENRES {
        let siennes: Vec<&Une> = etat.iter().filter(|u| u.cle == g.cle).collect();
        let la = siennes.iter().any(|u| !u.versions.is_empty());
        let bits = |u: &Une| if u.x64 { 64 } else { 32 };
        let detail = if la {
            siennes.iter().map(|u| if u.versions.is_empty() { tf("%1 bits : absente", &[&bits(u)]) } else { tf("%1 bits : %2", &[&bits(u), &u.versions.join(" + ")]) }).collect::<Vec<_>>().join(", ")
        } else {
            t("Pas sur ce PC. Un jeu qui en a besoin l'installe d'habitude lui-même.")
        };
        let mut l = Ligne::nouvelle(g.nom(), detail);
        let manque: Vec<String> = siennes.iter().flat_map(|u| u.manque.iter().map(|m| format!("{m} ({} bits)", bits(u)))).collect();
        if !manque.is_empty() {
            l = l.note(tf("Abîmée : il manque %1. Remets-la à neuf.", &[&manque.join(", ")]), Ton::Alerte);
        } else if siennes.iter().any(|u| u.versions.len() > 1) {
            l = l.note(t("Une ancienne version est restée à côté : la remise à neuf l'enlève."), Ton::Discret);
        }
        if la && !g.commune() {
            l = l.bouton(B::simple(t("Désinstaller"), action("voir-vc", demande("retirer", &[g.cle]))).nom(format!("{} {}", t("Désinstaller"), g.nom())).si(libre));
        }
        let texte = t(if la { "Remettre à neuf" } else { "Installer" });
        v.push(l.bouton(B::simple(texte.clone(), action("voir-vc", demande("refaire", &[g.cle]))).nom(format!("{texte} {}", g.nom())).si(libre)));
    }
    Partie::lignes(t("Visual C++, pour ouvrir les jeux"), v)
}
/// Ce qui va se passer, avant de le faire.
pub fn question(arg: &Value, etat: &[Une]) -> Fiche {
    let (retrait, versions) = (mot(&arg["Quoi"]) == "retirer", liste(&arg["Versions"]).into_iter().map(mot).collect::<Vec<_>>());
    let la = |g: &Genre| etat.iter().any(|u| u.cle == g.cle && !u.versions.is_empty());
    let genres: Vec<&Genre> = GENRES.iter().filter(|g| versions.iter().any(|v| v == g.cle)).collect();
    let neuve = genres.iter().all(|g| !la(g));
    let lignes = genres
        .iter()
        .map(|g| {
            let ce = if retrait { "retirée" } else if !la(g) { "installée" } else if g.commune() { "réparée sur place : presque tous les logiciels s'en servent" } else { "retirée, puis réinstallée" };
            Ligne::nouvelle(g.nom(), t(ce))
        })
        .collect();
    let nom = genres.first().map(|g| g.nom()).unwrap_or_default();
    let (titre, texte, bouton) = if retrait {
        (tf("Désinstaller %1 ?", &[&nom]), "Les jeux et les logiciels qui s'en servent ne s'ouvriront plus. Elle ne ralentit rien et prend très peu de place : retire-la seulement si tu sais pourquoi. Tu pourras la réinstaller ici.", "Désinstaller")
    } else {
        let titre = if neuve { tf("Installer %1 ?", &[&nom]) } else { t("Remettre Visual C++ à neuf ?") };
        (titre, "Opti Monor télécharge tout chez Microsoft et vérifie chaque fichier avant de toucher à quoi que ce soit. Ferme tes jeux et tes logiciels avant. Quelques minutes, sans autre fenêtre à suivre.", if neuve { "Installer" } else { "Remettre à neuf" })
    };
    Fiche { titre, texte: t(texte), blocs: vec![Bloc::Lignes(lignes)], boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t(bouton), true, action("vc", arg.clone()))], ..Default::default() }
}
/// Le compte rendu, à la fin.
pub fn bilan(r: &Value) -> Fiche {
    let faits = liste(&r["Faits"]);
    let rate = faits.iter().any(|f| !vrai(&f["Ok"]));
    let lignes = faits
        .iter()
        .map(|f| {
            let (nom, texte) = (mot(&f["Nom"]), mot(&f["Texte"]));
            if vrai(&f["Ok"]) { Ligne::nouvelle(nom, "").droite(Droite::Etat(texte, Ton::Bien)) } else { Ligne::nouvelle(nom, texte).ton(Ton::Alerte) }
        })
        .collect();
    let mut texte = t(if rate { "Visual C++ : tout n'a pas marché." } else if mot(&r["Quoi"]) == "retirer" { "C'est retiré. Tu peux réinstaller cette version ici quand tu veux." } else { "Visual C++ est remis à neuf." });
    if vrai(&r["Redemarrer"]) {
        texte = format!("{texte} {}", t("Redémarre ton PC pour finir : un fichier était en cours d'utilisation."));
    } else if rate {
        texte = format!("{texte} {}", t("Pour ce qui a raté : redémarre ton PC, puis réessaie."));
    }
    Fiche { titre: "Visual C++".into(), texte, blocs: vec![Bloc::Lignes(lignes)], boutons: vec![(t("Fermer"), true, Action::FermerVolet)], ..Default::default() }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn un(nom: &str, version: &str, cle: &str) -> Installe {
        Installe { nom: nom.into(), version: version.into(), cle: format!("HKLM:\\x\\{cle}"), ..Default::default() }
    }
    #[test]
    fn les_reconnaitre() {
        let tous = [
            un("Microsoft Visual C++ 2005 Redistributable", "8.0.61001", "{710f4c1c-cc18-4c49-8cbf-51240c89a1a2}"),
            un("Microsoft Visual C++ 2005 Redistributable (x64)", "8.0.61000", "a"),
            un("Microsoft Visual C++ 2008 Redistributable - x86 9.0.30729.17", "9.0.30729", "b"),
            un("Microsoft Visual C++ 2008 Redistributable - x86 9.0.30729.6161", "9.0.30729.6161", "c"),
            un("Microsoft Visual C++ 2010  x64 Redistributable - 10.0.40219", "10.0.40219", "d"),
            un("Microsoft Visual C++ 2012 x64 Minimum Runtime - 11.0.61030", "11.0.61030", "e"),
            un("Microsoft Visual C++ 2022 X64 Debug Runtime - 14.52.37029", "14.52.37029", "f"),
            un("Microsoft Visual C++ v14 Redistributable (x64) - 14.52.37029", "14.52.37029.0", "g"),
            un("Microsoft Visual C++ 2015-2022 Redistributable (x86) - 14.40.1", "14.40.1", "h"),
            un("Microsoft Visual C++ 2015-2022 Redistributable (Arm64) - 14.40.1", "14.40.1", "i"),
        ];
        let dit: Vec<String> = GENRES.iter().flat_map(|g| [false, true].map(|x| format!("{}{}={}", g.cle, if x { "x64" } else { "x86" }, trouver(g, x, &tous).iter().map(|i| i.version.as_str()).collect::<Vec<_>>().join("+")))).filter(|s| !s.ends_with('=')).collect();
        assert_eq!(dit, ["2005x86=8.0.61001", "2005x64=8.0.61000", "2008x86=9.0.30729+9.0.30729.6161", "2010x64=10.0.40219", "v14x86=14.40.1", "v14x64=14.52.37029.0"]);
        assert_eq!(numero(&tous[0].cle), Some("{710f4c1c-cc18-4c49-8cbf-51240c89a1a2}"));
        assert!(numero("HKLM:\\x\\{710f4c1c-cc18-4c49-8cbf-51240c89a1a2} /i x").is_none() && numero("HKLM:\\x\\a").is_none());
    }
    #[test]
    fn adresses() {
        for f in GENRES.iter().flat_map(|g| &g.fichiers) {
            assert!(f.0.starts_with("https://") && f.0.split('/').nth(2).is_some_and(|h| h.ends_with("microsoft.com") || h == "aka.ms"), "{}", f.0);
            assert!(f.1.len() == 64 || (f.1.is_empty() && f.0.contains("aka.ms")), "{}", f.0);
        }
    }
    /// Coupée au milieu : absente, mais proposée quand même.
    #[test]
    fn finir() {
        // La 2010 coupée avant-hier reste notée pendant qu'on refait la 2013, et après si elle manque toujours.
        assert_eq!(restantes("2010", &|_| true, &["2013"]), ["2010", "2013"]);
        assert_eq!(restantes("2010,2013", &|c| c == "2010", &[]), ["2010"]);
        assert!(restantes("", &|_| true, &[]).is_empty());
        crate::langue::forcer(None);
        let u = |cle: &str, coupee, versions: &[&str]| Une { cle: cle.into(), coupee, versions: versions.iter().map(|v| v.to_string()).collect(), ..Default::default() };
        let dit = format!("{:?}", partie(&[u("2010", true, &[]), u("2013", false, &["12.0"])], true));
        assert!(dit.contains("Finir la remise à neuf") && dit.contains("2010") && !format!("{:?}", partie(&[u("2010", false, &[])], true)).contains("Finir"));
        assert_eq!(fichiers_absents(&GENRES[0], true, &[]), Vec::<String>::new());
    }
    #[test]
    #[ignore = "lit ce PC"]
    fn ce_pc() {
        for u in lire() {
            println!("{u:?}");
        }
        for i in pc::installes().iter().filter(|i| i.nom.contains("Redistributable")) {
            println!("{} -> {:?} {:?}", i.nom, numero(&i.cle), garde(i));
        }
    }
}
