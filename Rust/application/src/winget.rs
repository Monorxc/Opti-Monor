//! winget, l'outil de Microsoft : ce qu'il sait mettre à jour, et l'installation d'un logiciel. Il prend le programme chez l'éditeur, vérifie que c'est le bon fichier, puis ouvre son installation : rien ne s'installe en silence.
use crate::donnees::*;
use crate::langue::tf;
use crate::pc::{self, Rendu, Sortie};
use serde_json::{json, Map};
use std::time::Duration;

/// Pour lire. Pendant un essai, les réponses viennent du dossier `faux-web` : « winget_upgrade », « winget_7zip.7zip ».
fn demander(args: &[&str]) -> Rendu<Sortie> {
    let suite = ["--source", "winget", "--accept-source-agreements", "--disable-interactivity"];
    if pc::a_blanc() {
        let nom = args.iter().rev().find(|a| !a.starts_with("--")).unwrap_or(&"");
        let _ = effet(&format!("winget {}", args.join(" ")), || Ok::<(), String>(()));
        let f = std::env::current_exe().unwrap_or_default().with_file_name("faux-web").join(format!("winget_{nom}"));
        return Ok(std::fs::read(f).map_or(Sortie { code: 0x8A15_000Fu32 as i32, texte: String::new(), erreur: String::new() }, |o| Sortie { code: 0, texte: pc::decoder(&o), erreur: String::new() }));
    }
    pc::commande("winget.exe", &[args, &suite].concat(), 120)
}
/// Il a fait son travail. Les deux derniers codes : rien trouvé, rien à mettre à jour.
fn a_repondu(s: &Sortie) -> bool {
    matches!(s.code as u32, 0 | 0x8A15_0014 | 0x8A15_002B)
}
/// Il trébuche parfois (8A150001) quand il refait sa liste pendant qu'une autre recherche la lit : une deuxième demande suffit. Resté muet jusqu'au bout de l'attente, il n'est pas relancé.
fn insister(pause: Duration, demande: impl Fn() -> Rendu<Sortie>) -> Rendu<Sortie> {
    let r = demande();
    if !r.as_ref().is_ok_and(|s| !a_repondu(s)) {
        return r;
    }
    std::thread::sleep(pause);
    demande()
}
/// Son tableau, dans la langue de Windows. Chaque ligne se lit par la fin : le nom, l'identifiant (toujours avec un point), la version installée, la version disponible.
pub fn tableau(texte: &str) -> Vec<Value> {
    let mut v = vec![];
    let mut dedans = false;
    for l in texte.lines().map(|l| l.trim_end().rsplit('\r').next().unwrap_or("")) {
        if l.len() >= 20 && l.bytes().all(|c| c == b'-') {
            dedans = true;
            continue;
        }
        let mut reste = l;
        let mut dernier = || {
            let mot = reste.split_whitespace().next_back()?;
            reste = reste[..reste.rfind(mot)?].trim_end();
            Some(mot)
        };
        let (Some(apres), Some(avant), Some(mut id)) = (dernier(), dernier(), dernier()) else { continue };
        let mut ici = avant.to_string();
        if id == "<" || id == ">" {
            ici = format!("avant {avant}");
            let Some(x) = dernier() else { continue };
            id = x;
        }
        // Un identifiant coupé par des points de suspension ne servirait à rien.
        if dedans && !reste.is_empty() && id.contains('.') && id.split('.').all(|x| !x.is_empty()) && !id.ends_with('…') {
            v.push(json!({ "Id": id, "Nom": reste, "Version": ici, "Derniere": apres }));
        }
    }
    v
}
/// Les outils rangés dans un dossier, sans installation : winget ne les met pas à jour, mais il connaît leur dernière version. Pas encore d'inventaire : tous ceux du catalogue.
fn portables(catalogue: &Value, inventaire: &Value) -> Vec<String> {
    let outils = crate::inventaire::outils(catalogue).into_iter().filter(|o| vrai(&o["Winget"]) && o["Cle"] != "Spicetify");
    let utiles = outils.filter(|o| {
        let copie = liste(&inventaire[mot(&o["Cle"])]).first().copied();
        !inventaire.is_object() || copie.is_some_and(|c| !vrai(&c["Installe"]) && !crate::inventaire::dans_winget(&mot(&c["Fichier"])))
    });
    utiles.filter_map(|o| liste(&o["Winget"]).first().map(|x| mot(x))).collect()
}
/// La version écrite après l'identifiant.
fn version_de(id: &str, texte: &str) -> Option<String> {
    texte.lines().find_map(|l| {
        let mots: Vec<&str> = l.split_whitespace().collect();
        let i = mots.iter().position(|m| m.eq_ignore_ascii_case(id)).filter(|i| *i > 0)?;
        mots.get(i + 1).filter(|v| v.starts_with(|c: char| c.is_ascii_digit())).map(|v| v.to_string())
    })
}
/// La date de sa liste : « 2026.1227.1530.12 » → « 2026-12-27 ». Elle ne se rafraîchit plus quand Windows Update est bloqué.
fn date_de(paquet: &str) -> Option<String> {
    let v: Vec<&str> = paquet.split('_').nth(1)?.split('.').collect();
    let (an, jour) = (v.first()?, v.get(1)?);
    if an.len() != 4 || !(3..=4).contains(&jour.len()) {
        return None;
    }
    let (mois, jour) = jour.split_at(jour.len() - 2);
    Some(format!("{an}-{:02}-{jour}", mois.parse::<u32>().ok()?))
}
/// Celle que Microsoft donne aujourd'hui : « 2026.1228.1425.53 ». Le fichier fait 4 Mo : seul son en-tête est demandé.
fn version_en_ligne() -> Option<String> {
    let r = pc::web("https://cdn.winget.microsoft.com/cache/source2.msix", "Range: bytes=0-0", 6).ok()?;
    entete(&r.entetes, "x-ms-meta-SourceVersion")
}
fn entete(tous: &str, nom: &str) -> Option<String> {
    tous.lines().filter_map(|l| l.split_once(':')).find(|(n, _)| n.trim().eq_ignore_ascii_case(nom)).map(|(_, v)| v.trim().to_string())
}
/// La liste déjà sur ce PC, sans lancer winget. D'un jour passé : winget la rafraîchit d'abord. Windows peut refuser la nouvelle : celle d'avant sert quand même, et `refus` garde son jour, pour ne pas attendre le même refus toute la journée. `None` : elle manque, ou elle a changé de forme.
fn directe(ids: &[String], refus: &str) -> Option<Value> {
    use crate::liste_winget as l;
    let ici = || crate::spotify::paquets(l::FAMILLE).iter().filter_map(|p| date_de(p)).max();
    let (avant, mut refuse) = (ici()?, None);
    if let Some(v) = version_en_ligne().and_then(|v| date_de(&format!("_{v}"))).filter(|v| *v > avant) {
        if v != refus {
            let _ = pc::commande("winget.exe", &["source", "update", "--name", "winget", "--disable-interactivity"], 60);
        }
        refuse = (ici()? < v).then_some(v);
    }
    let base = l::Liste::ouvrir(&l::fichier()?)?;
    let v: Vec<Value> = base.en_retard(&l::presents()).into_iter().map(|x| json!({ "Id": x.id, "Nom": x.nom, "Version": x.version, "Derniere": x.derniere })).collect();
    let connues: Map<String, Value> = ids.iter().filter_map(|id| Some((id.clone(), json!(base.derniere(id)?)))).collect();
    let mut r = json!({ "Liste": v, "Connues": connues, "Index": ici()? });
    if let Some(x) = refuse {
        r["Refus"] = json!(x);
    }
    Some(r)
}
/// Pour `mises-a-jour.json`. Une erreur est rendue en français : c'est ainsi qu'elle s'enregistre.
pub fn chercher(d: &Dossier) -> Rendu<Value> {
    if !crate::maj::winget_present() {
        return Err("winget n'est pas sur ce PC".into());
    }
    let ids = portables(&crate::inventaire::catalogue(d), &d.lire("outils.json"));
    // Pendant un essai, les réponses sont celles du dossier `faux-web`.
    if let Some(v) = if pc::a_blanc() { None } else { directe(&ids, &mot(&d.lire("mises-a-jour.json")["Winget"]["Refus"])) } {
        return Ok(v);
    }
    let pause = Duration::from_secs(if pc::a_blanc() { 0 } else { 2 });
    let (tout, connues) = std::thread::scope(|s| {
        let tout = s.spawn(|| demander(&["upgrade"]));
        // Deux à la fois : il est lent à démarrer, et il lit la même liste.
        let moities: Vec<_> = ids.chunks(ids.len().div_ceil(2).max(1)).map(|v| s.spawn(move || v.iter().filter_map(|id| Some((id.clone(), version_de(id, &insister(pause, || demander(&["search", "--id", id, "--exact"])).ok()?.texte)?))).collect::<Vec<_>>())).collect();
        let connues: Map<String, Value> = moities.into_iter().flat_map(|m| m.join().unwrap_or_default()).map(|(k, v)| (k, json!(v))).collect();
        (tout.join().unwrap_or_else(|_| Err("?".into())), connues)
    });
    // Cette fois, il est tout seul.
    let mut tout = tout?;
    if !a_repondu(&tout) {
        tout = insister(pause, || demander(&["upgrade"]))?;
    }
    let (liste, code) = (tableau(&tout.texte), format!("{:08X}", tout.code));
    if liste.is_empty() && !a_repondu(&tout) {
        return Err(format!("winget n'a pas répondu, code {code}"));
    }
    let index = crate::spotify::paquets(crate::liste_winget::FAMILLE).iter().filter_map(|p| date_de(p)).max();
    Ok(json!({ "Liste": liste, "Connues": connues, "Index": index }))
}

/// Lance l'installation et attend sa fin ; rend le code de winget. La fenêtre de l'éditeur s'ouvre (`--interactive`), mais winget ne pose pas de question lui-même : sans fenêtre, il attendrait une réponse sans fin. Fermer Opti Monor ne l'arrête pas.
/// La personne ne veut plus attendre : l'installation, elle, continue ou reste ouverte.
pub const LAISSEE: i32 = i32::MIN;
pub fn installer(d: &Dossier, id: &str, nouveau: bool, laisser: &std::sync::atomic::AtomicBool) -> Rendu<i32> {
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let args = [if nouveau { "install" } else { "upgrade" }, "--id", id, "--exact", "--source", "winget", "--interactive", "--disable-interactivity", "--accept-source-agreements"];
    if pc::a_blanc() {
        let _ = effet(&format!("winget {}", args.join(" ")), || Ok::<(), String>(()));
        std::thread::sleep(Duration::from_millis(2500));
        return Ok(0);
    }
    // Lancée par winget, la fenêtre de l'installation s'ouvrirait derrière la nôtre.
    let _guet = crate::devant::Guet::lancer();
    let sortie = std::fs::File::create(d.donnee("winget.txt")).map_err(|e| e.to_string())?;
    let mut p = Command::new("winget.exe").args(args).creation_flags(0x0800_0000).stdin(Stdio::null()).stdout(sortie).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    loop {
        if let Some(s) = p.try_wait().map_err(|e| e.to_string())? {
            return Ok(s.code().unwrap_or(-1));
        }
        if laisser.load(std::sync::atomic::Ordering::Relaxed) {
            return Ok(LAISSEE);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}
/// Ce que veut dire la fin de winget.
pub fn bilan(nom: &str, code: i32) -> String {
    if code == LAISSEE {
        return tf("%1 : Opti Monor ne l'attend plus. Si son installation est encore ouverte, finis-la ou ferme-la avant d'en lancer une autre.", &[&nom]);
    }
    let modele = match format!("{code:08X}").as_str() {
        "00000000" => "%1 : installation terminée.",
        "8A150011" => "%1 : l'éditeur a changé son fichier depuis, winget l'a refusé par sécurité. Passe par le site.",
        "80190194" | "8A150014" => "%1 : winget ne trouve plus cette version. Passe par le site.",
        "8A15002B" => "%1 : winget n'a rien de plus récent.",
        "80072EE2" | "80072EE7" | "80072EFD" | "80072EFE" => "%1 : le téléchargement n'a pas abouti. Vérifie ta connexion à Internet, puis réessaie.",
        "8A150041" => "%1 : l'éditeur demande d'accepter ses conditions. Passe par le site pour les lire.",
        _ => "%1 : l'installation n'est pas allée au bout. Si tu ne l'as pas annulée, passe par le site.",
    };
    tf(modele, &[&nom])
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn son_tableau() {
        let v = tableau("\r   - \r   \\ \rÉchec de la tentative de mise à jour de la source : winget\r\n\
            Nom                                              ID                                             Version            Disponible\r\n\
            -------------------------------------------------------------------------------------------------------------------------------------\r\n\
            7-Zip 26.02 (x64)                                7zip.7zip                                      26.02              26.03\r\n\
            HWiNFO® 64                                       REALiX.HWiNFO                                  8.48               8.54\r\n\
            Microsoft Windows Desktop Runtime - 8.0.19 (x64) Microsoft.DotNet.DesktopRuntime.8              8.0.19             8.0.31\r\n\
            Ubisoft Connect                                  Ubisoft.Connect                                < 174.0.0.13368    174.0.0.13368\r\n\
            Un nom beaucoup trop long pour la fenêtre        Editeur.Logiciel.Au.Nom.Coup…                  1.0                2.0\r\n\
            19 mises à niveau disponibles.\r\n\
            2 package(s) a(ont) des numéros de version qui ne peuvent pas être déterminés. Utilisez --include-unknown pour afficher tous les résultats.\r\n");
        let dit: Vec<String> = v.iter().map(|x| ["Nom", "Id", "Version", "Derniere"].map(|k| mot(&x[k])).join("|")).collect();
        assert_eq!(dit, ["7-Zip 26.02 (x64)|7zip.7zip|26.02|26.03", "HWiNFO® 64|REALiX.HWiNFO|8.48|8.54", "Microsoft Windows Desktop Runtime - 8.0.19 (x64)|Microsoft.DotNet.DesktopRuntime.8|8.0.19|8.0.31", "Ubisoft Connect|Ubisoft.Connect|avant 174.0.0.13368|174.0.0.13368"]);
        assert!(tableau("Aucun package installé ne correspond aux critères.").is_empty());
    }
    #[test]
    fn ce_qui_est_demande() {
        let cat = crate::inventaire::essais::vrai_catalogue();
        if cat.is_null() {
            return;
        }
        let ici = json!({ "Geek": [{ "Fichier": "C:\\x\\geek.exe", "Version": "1.4", "Installe": false }], "Autoruns": [{ "Fichier": "C:\\x\\WinGet\\Packages\\a\\Autoruns64.exe", "Installe": false }], "HWiNFO": [{ "Installe": true }], "UserDiag": [{ "Installe": false }], "Occt": [] });
        assert_eq!(portables(&cat, &ici), ["GeekUninstaller.GeekUninstaller"], "seulement ceux qu'il ne suit pas");
        let tous = portables(&cat, &Value::Null);
        assert!(tous.len() > 10 && !tous.iter().any(|x| x.starts_with("Spicetify")));
        assert_eq!(version_de("GeekUninstaller.GeekUninstaller", "Nom ID Version\n-----\nGeek Uninstaller GeekUninstaller.GeekUninstaller 1.6.1.201"), Some("1.6.1.201".into()));
        assert_eq!((entete("HTTP/1.1 206 OK\r\nX-Ms-Meta-SourceVersion: 2026.1228.1425.53\r\n", "x-ms-meta-SourceVersion"), entete("HTTP/1.1 200 OK", "x")), (Some("2026.1228.1425.53".into()), None));
        assert_eq!(version_de("Rien.Rien", "Aucun package ne correspond aux critères."), None);
        assert_eq!((date_de("Microsoft.Winget.Source_2026.1227.1530.12_neutral__8wekyb3d8bbwe"), date_de("Microsoft.Winget.Source_2026.903.1.2_neutral__x"), date_de("x")), (Some("2026-12-27".into()), Some("2026-09-03".into()), None));
    }
    #[test]
    fn une_deuxieme_fois() {
        let essai = |codes: &[u32]| {
            let n = std::cell::Cell::new(0);
            let r = insister(Duration::ZERO, || {
                n.set(n.get() + 1);
                codes.get(n.get() - 1).map(|c| Sortie { code: *c as i32, texte: String::new(), erreur: String::new() }).ok_or("muet".into())
            });
            (n.get(), r.map(|s| s.code as u32))
        };
        assert_eq!(essai(&[0x8A15_0001, 0]), (2, Ok(0)));
        assert_eq!(essai(&[0x8A15_0001, 0x8A15_0001, 0]), (2, Ok(0x8A15_0001)), "une seule fois de plus");
        assert_eq!((essai(&[0]), essai(&[0x8A15_002B]), essai(&[0x8A15_0014])), ((1, Ok(0)), (1, Ok(0x8A15_002B)), (1, Ok(0x8A15_0014))));
        assert_eq!(essai(&[]), (1, Err("muet".into())), "déjà attendu deux minutes");
    }
    /// La vraie recherche, telle quelle : elle lit seulement. `OPTI_ESSAI_DOSSIER` : l'application.
    #[test]
    #[ignore = "demande à winget"]
    fn en_vrai() {
        let d = Dossier(std::env::var_os("OPTI_ESSAI_DOSSIER").unwrap().into());
        let t = std::time::Instant::now();
        let v = chercher(&d);
        println!("{:.1} s : {:?}", t.elapsed().as_secs_f32(), v.as_ref().map(|v| (liste(&v["Liste"]).len(), v["Connues"].clone(), v["Index"].clone(), v["Refus"].clone())));
        let (t, refus) = (std::time::Instant::now(), v.as_ref().map(|v| mot(&v["Refus"])).unwrap_or_default());
        println!("ensuite {:.1} s : {:?}", t.elapsed().as_secs_f32(), directe(&[], &refus).map(|v| liste(&v["Liste"]).len()));
        assert!(v.is_ok());
    }
    #[test]
    fn fins() {
        crate::langue::forcer(None);
        assert_eq!(bilan("X", 0), "X : installation terminée.");
        assert!(bilan("X", 0x8A15_002Bu32 as i32).ends_with("rien de plus récent.") && bilan("X", 0x8007_2EE7u32 as i32).contains("connexion à Internet") && bilan("X", 1602).contains("n'est pas allée au bout"));
    }
}
