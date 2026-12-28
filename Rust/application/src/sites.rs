//! La recherche des mises à jour : chaque site est interrogé à part, tous en même temps. Lit seulement des pages : rien n'est téléchargé ni installé, et rien n'est envoyé, à part le modèle de la carte graphique à AMD et à NVIDIA.
//! Le résultat va dans `mises-a-jour.json`, au même format que la 1.11.3. Les erreurs s'y écrivent en français, et se traduisent en les relisant.
use crate::donnees::*;
use crate::langue::{t, tf};
use crate::maj::{self, muets, Carte, OPTI};
use crate::pc::{self, Rendu, Reponse};
use serde_json::{json, Map};

const AMD: &str = "https://www.amd.com/en/support/downloads/drivers.html";
const DEPOT: &str = "Monorxc/Opti-Monor";
const TEMPS: u32 = 20;

/// Une erreur de `pc::web`, déjà traduite : son texte français.
fn en_francais(e: String) -> String {
    const SOUCIS: [&str; 6] = ["le site est injoignable, vérifie ta connexion à Internet", "le site ne répond pas", "la connexion sécurisée a échoué, vérifie la date et l'heure du PC", "GitHub a reçu trop de demandes depuis ta connexion, réessaie dans une heure", "la connexion a été coupée", "Windows n'a pas répondu."];
    if !crate::langue::anglais() {
        return e;
    }
    let code = (300..600).find(|c| tf("le site a répondu par une erreur (%1)", &[c]) == e).map(|c| format!("le site a répondu par une erreur ({c})"));
    SOUCIS.iter().find(|s| t(s) == e).map(|s| s.to_string()).or(code).unwrap_or(e)
}
fn page(adresse: &str) -> Rendu<Reponse> {
    pc::web(adresse, "", TEMPS).map_err(en_francais)
}

/// Un numéro au début du texte, avec au moins un point : « 26.12.1 (WHQL) » → « 26.12.1 ».
fn numero(s: &str) -> Option<&str> {
    let mut fin = 0;
    for (i, m) in s.split('.').enumerate() {
        let n = m.bytes().take_while(|c| c.is_ascii_digit()).count();
        if n == 0 {
            break;
        }
        fin += n + usize::from(i > 0);
        if n < m.len() {
            break;
        }
    }
    s[..fin].contains('.').then_some(&s[..fin])
}
/// « .../releases/tag/v2.46.7 » → « 2.46.7 »
pub fn version_du_lien(adresse: &str) -> Option<String> {
    let v = adresse.rsplit_once("/releases/tag/")?.1;
    let v = v.strip_prefix('v').unwrap_or(v);
    (numero(v) == Some(v)).then(|| v.to_string())
}
/// La page « latest » d'un projet mène à sa dernière version. GitHub ne la compte pas dans sa limite de 60 demandes par heure.
fn version_github(depot: &str) -> Rendu<String> {
    let r = page(&format!("https://github.com/{depot}/releases/latest"))?;
    // Pendant un essai, le fichier contient l'adresse où la page mène.
    version_du_lien(if pc::a_blanc() { String::from_utf8_lossy(&r.octets) } else { r.adresse.as_str().into() }.trim()).ok_or("GitHub n'a pas donné de version".into())
}

/// Les versions en Rust ont leurs étiquettes à elles. Ce sont des aperçus : GitHub ne les donne jamais comme « la dernière version » du projet.
const ETIQUETTE: &str = "rust-v";
fn le_plus_grand<T>(v: impl Iterator<Item = T>, numero: impl Fn(&T) -> String) -> Option<T> {
    v.filter_map(|x| maj::version(&numero(&x)).map(|n| (n, x))).max_by_key(|x| x.0).map(|x| x.1)
}
/// Parmi les versions publiées, la dernière en Rust.
fn derniere_rust(publiees: &Value) -> Option<Value> {
    let debut = format!("https://github.com/{DEPOT}/releases/download/");
    let archive = |n: &str| n.to_lowercase().strip_prefix("opti-monor-rust-").and_then(|n| n.strip_suffix(".zip")).is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit() || c == b'.'));
    let version = |r: &&Value| mot(&r["tag_name"]).strip_prefix(ETIQUETTE).map(str::to_string).unwrap_or_default();
    let r = le_plus_grand(liste(publiees).into_iter().filter(|r| !vrai(&r["draft"])), version)?;
    let f = liste(&r["assets"]).into_iter().find(|a| archive(&mot(&a["name"])) && mot(&a["browser_download_url"]).starts_with(&debut)).cloned().unwrap_or_default();
    Some(json!({ "Version": version(&r), "Page": mot(&r["html_url"]), "Fichier": mot(&f["browser_download_url"]), "Empreinte": mot(&f["digest"]).trim_start_matches("sha256:"), "Notes": mot(&r["body"]) }))
}
/// Le fil des nouvelles du projet, que GitHub ne compte pas dans sa limite de 60 demandes par heure.
fn version_du_fil(texte: &str) -> Option<String> {
    le_plus_grand(texte.split(&format!("/releases/tag/{ETIQUETTE}")).skip(1).filter_map(numero), |n| n.to_string()).map(str::to_string)
}
/// Empreinte : calculée par GitHub sur le fichier publié. Opti Monor s'en sert pour vérifier qu'il a reçu exactement le même.
pub fn opti_monor() -> Rendu<Value> {
    let lu = page(&format!("https://api.github.com/repos/{DEPOT}/releases?per_page=40")).and_then(|r| serde_json::from_str::<Value>(&r.texte()).ok().filter(Value::is_array).ok_or("la réponse du site est illisible".into()));
    match lu {
        Ok(r) => derniere_rust(&r).ok_or("GitHub n'a pas donné de version".into()),
        Err(panne) => {
            // Au moins le numéro et la page. Sans l'empreinte, l'application ne s'installe pas toute seule : elle propose le site.
            let v = page(&format!("https://github.com/{DEPOT}/releases.atom")).ok().and_then(|r| version_du_fil(&r.texte())).ok_or(panne)?;
            Ok(json!({ "Version": v, "Page": format!("https://github.com/{DEPOT}/releases/tag/{ETIQUETTE}{v}"), "Fichier": "", "Empreinte": "", "Notes": "" }))
        }
    }
}

fn lire_revo(html: &str) -> Option<String> {
    let mut texte = String::new();
    for m in html.split('<') {
        texte.push_str(m.split_once('>').map_or(m, |x| x.1));
        texte.push(' ');
    }
    let texte = texte.split_whitespace().collect::<Vec<_>>().join(" ");
    texte.split("Revo Uninstaller Freeware Version ").skip(1).find_map(numero).map(str::to_string)
}
fn revo() -> Rendu<Value> {
    let v = lire_revo(&page("https://www.revouninstaller.com/version-history/")?.texte()).ok_or("le site de Revo n'a pas donné de version")?;
    Ok(json!({ "Version": v, "Page": crate::revo::PAGE }))
}

/// Une page par carte ; le pilote est le même pour toutes les RX 5000 et plus, d'où la page de secours. Aucune : la carte a un pilote à part.
fn pages_amd(c: &Carte) -> Vec<String> {
    let nom = c.nom.to_lowercase();
    // Une RX 580 ou une puce Vega : les comparer aux autres proposerait une mise à jour qui n'existe pas.
    if c.vega {
        return vec![];
    }
    let rx = nom.find("rx").map(|i| nom[i + 2..].trim_start()).filter(|s| s.len() >= 4 && s.as_bytes()[..4].iter().all(u8::is_ascii_digit));
    let mut v = vec![];
    if let Some(m) = rx {
        let modele = format!("{} {}", &m[..4], &m[4..]).split_whitespace().collect::<Vec<_>>().join("-");
        v.push(format!("{AMD}/graphics/radeon-rx/radeon-rx-{}000-series/amd-radeon-rx-{modele}.html", &m[..1]));
    }
    // « Radeon 780M » : la puce d'un processeur récent.
    let puce = nom.split("radeon ").skip(1).any(|s| s.len() >= 4 && s.as_bytes()[..3].iter().all(u8::is_ascii_digit) && s.as_bytes()[3] == b'm');
    if rx.is_some() || nom.contains("radeon(tm) graphics") || puce {
        v.push(format!("{AMD}/graphics/radeon-rx/radeon-rx-7000-series/amd-radeon-rx-7900-xtx.html"));
    }
    v
}
/// Le numéro conseillé, sinon le premier.
fn lire_amd(html: &str) -> Option<String> {
    let v: Vec<(&str, &str)> = html
        .split("Adrenalin")
        .skip(1)
        .filter(|s| s.starts_with(char::is_whitespace))
        .filter_map(|s| {
            let n = numero(s.trim_start())?;
            // Deux ou trois nombres.
            let n = n.match_indices('.').nth(2).map_or(n, |(i, _)| &n[..i]);
            Some((n, s.trim_start()[n.len()..].split('<').next().unwrap_or("")))
        })
        .collect();
    let conseille = |suite: &str| suite.find("Recommended").is_some_and(|i| suite[..i].chars().count() <= 20);
    v.iter().find(|x| conseille(x.1)).or(v.first()).map(|x| x.0.to_string())
}
fn amd(c: &Carte) -> Rendu<Value> {
    let pages = pages_amd(c);
    if pages.is_empty() {
        return Ok(json!({ "Version": "", "Page": "https://www.amd.com/fr/support/download/drivers.html" }));
    }
    // Aucune page n'a pu être lue : le dire, plutôt que d'accuser la carte.
    let mut panne = String::new();
    for p in pages {
        match page(&p) {
            Err(e) => panne = e,
            Ok(r) => {
                panne.clear();
                if let Some(v) = lire_amd(&r.texte()) {
                    return Ok(json!({ "Version": v, "Page": p }));
                }
            }
        }
    }
    Err(if panne.is_empty() { "le site d'AMD n'a pas donné de version pour cette carte".into() } else { panne })
}

/// Dans la liste de NVIDIA : la famille et le numéro de cette carte. Elle ne connaît pas « GTX 1060 6GB », seulement « GTX 1060 ».
fn produit_nvidia(liste: &str, carte: &str) -> Option<(String, String)> {
    let sans = |s: &str| s.trim().strip_prefix("NVIDIA ").unwrap_or(s.trim()).trim().to_string();
    let entre = |s: &str, a: &str, b: &str| s.split_once(a).and_then(|x| x.1.split_once(b)).map(|x| x.0.replace("&amp;", "&")).unwrap_or_default();
    let nom = sans(carte);
    let mots: Vec<&str> = nom.split(' ').collect();
    let taille = |m: &str| m.to_uppercase().strip_suffix("GB").is_some_and(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit()));
    let court: Vec<&str> = mots.iter().enumerate().filter(|(i, m)| !taille(m) && !(m.eq_ignore_ascii_case("GB") && *i > 0 && mots[i - 1].parse::<u32>().is_ok()) && !(mots.get(i + 1).is_some_and(|x| x.eq_ignore_ascii_case("GB")) && m.parse::<u32>().is_ok())).map(|x| *x.1).collect();
    let court = court.join(" ").replace(" with Max-Q Design", "");
    let v: Vec<&str> = liste.split("<LookupValue").filter(|s| s.starts_with(char::is_whitespace) || s.starts_with('>')).collect();
    [nom, court].iter().find_map(|n| {
        let s = v.iter().rev().find(|s| sans(&entre(s, "<Name>", "</Name>")).eq_ignore_ascii_case(n))?;
        Some((entre(s, "ParentID=\"", "\""), entre(s, "<Value>", "</Value>")))
    })
}
fn nvidia(c: &Carte) -> Rendu<Value> {
    const PAGE: &str = "https://www.nvidia.com/fr-fr/drivers/";
    let liste = page("https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3")?.texte();
    // Carte absente de sa liste.
    let Some((famille, produit)) = produit_nvidia(&liste, &c.nom) else { return Ok(json!({ "Version": "", "Page": PAGE })) };
    let build: u32 = pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "CurrentBuild").parse().unwrap_or(0);
    let adresse = format!("https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psid={famille}&pfid={produit}&osID={}&languageCode=1036&isWHQL=1&dch=1&sort1=0&numberOfResults=1", if build >= 22000 { 135 } else { 57 });
    let r: Value = serde_json::from_str(&page(&adresse)?.texte()).unwrap_or_default();
    let info = &r["IDS"][0]["downloadInfo"];
    let (version, lien) = (mot(&info["Version"]), mot(&info["DetailsURL"]));
    if version.is_empty() {
        return Err("NVIDIA n'a pas donné de version pour cette carte".into());
    }
    Ok(json!({ "Version": version, "Page": if lien.is_empty() { PAGE.into() } else { adresse_claire(&lien) } }))
}
/// « https%3A%2F%2F... » → « https://... »
fn adresse_claire(s: &str) -> String {
    let (mut o, b, mut i) = (vec![], s.as_bytes(), 0);
    while i < b.len() {
        match s.get(i + 1..i + 3).and_then(|x| u8::from_str_radix(x, 16).ok()).filter(|_| b[i] == b'%') {
            Some(c) => {
                o.push(c);
                i += 3;
            }
            None => {
                o.push(b[i]);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&o).into()
}

fn spicetify() -> Rendu<Value> {
    Ok(json!({ "Version": version_github("spicetify/cli")?, "Marketplace": version_github("spicetify/marketplace")? }))
}

/// La dernière mise à jour que Windows a installée. Windows ne la dit qu'à travers un vieil objet, à interroger par le nom de ses propriétés.
fn windows() -> Rendu<Value> {
    use windows::core::*;
    use windows::Win32::Foundation::SYSTEMTIME;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::*;
    pc::com();
    unsafe fn propriete(o: &IDispatch, nom: PCWSTR) -> Result<VARIANT> {
        let (mut id, mut v) = (0, VARIANT::default());
        unsafe {
            o.GetIDsOfNames(&GUID::zeroed(), &nom, 1, 0, &mut id)?;
            o.Invoke(id, &GUID::zeroed(), 0, DISPATCH_PROPERTYGET, &DISPPARAMS::default(), Some(&mut v), None, None)?;
        }
        Ok(v)
    }
    let f = || -> Result<Option<String>> {
        unsafe {
            let o: IDispatch = CoCreateInstance(&CLSIDFromProgID(w!("Microsoft.Update.AutoUpdate"))?, None, CLSCTX_ALL)?;
            let r = propriete(&o, w!("Results"))?;
            let r = if r.vt() == VT_DISPATCH { (*r.Anonymous.Anonymous.Anonymous.pdispVal).clone() } else { None };
            let v = propriete(&r.ok_or_else(Error::empty)?, w!("LastInstallationSuccessDate"))?;
            let mut s = SYSTEMTIME::default();
            // Jamais encore : Windows ne donne pas de date.
            if v.vt() != VT_DATE || VariantTimeToSystemTime(v.Anonymous.Anonymous.Anonymous.date, &mut s) == 0 {
                return Ok(None);
            }
            Ok(Some(format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond)))
        }
    };
    f().map(|d| json!({ "Installee": d })).map_err(|e| e.message())
}

/// Une source, par le nom qu'elle a dans le fichier.
type Source = (&'static str, Box<dyn Fn() -> Rendu<Value> + Send + Sync>);
fn sources(d: &Dossier, carte: &Carte) -> Vec<Source> {
    let (d, c) = (d.clone(), carte.clone());
    let mut v: Vec<Source> = vec![(OPTI, Box::new(opti_monor)), ("Revo", Box::new(revo)), ("Windows", Box::new(windows)), ("Winget", Box::new(move || crate::winget::chercher(&d)))];
    if crate::spotify::utilise() {
        v.push(("Spicetify", Box::new(spicetify)));
    }
    match carte.marque {
        "AMD" => v.push(("Pilote", Box::new(move || amd(&c)))),
        "NVIDIA" => v.push(("Pilote", Box::new(move || nvidia(&c)))),
        _ => {}
    }
    v
}
/// Cherche partout, ou une seule source, et l'écrit.
pub fn chercher(d: &Dossier, seulement: &str) -> Rendu<()> {
    let carte = crate::maj::carte().unwrap_or(Carte { marque: "Autre", ..Default::default() });
    let mut trouve = Map::new();
    if seulement.is_empty() {
        trouve.insert("Date".into(), json!(date_ici()));
    }
    if pc::a_blanc() {
        // Le temps de voir une recherche en cours.
        std::thread::sleep(std::time::Duration::from_millis(900));
    }
    let sources: Vec<Source> = sources(d, &carte).into_iter().filter(|s| seulement.is_empty() || s.0 == seulement).collect();
    std::thread::scope(|s| {
        let v: Vec<_> = sources.iter().map(|(nom, f)| (*nom, s.spawn(f))).collect();
        for (nom, f) in v {
            let r = f.join().unwrap_or_else(|_| Err("la connexion a été coupée".into()));
            trouve.insert(nom.into(), r.unwrap_or_else(|e| json!({ "Erreur": en_francais(e).trim_end_matches('.') })));
        }
    });
    // La version trouvée pour une carte ne vaut rien pour la suivante.
    if let Some(p) = trouve.get_mut("Pilote") {
        p["Carte"] = json!(carte.nom);
    }
    // Aucun site n'a répondu : le PC n'est sans doute pas connecté. Sans date, la recherche sera refaite.
    if muets(&Value::Object(trouve.clone())) {
        trouve.remove("Date");
    }
    d.ecrire("mises-a-jour.json", &Value::Object(joindre(d.lire("mises-a-jour.json"), trouve, seulement.is_empty()))).map_err(|e| e.to_string())
}
/// Les autres sources, et la date de la dernière recherche complète, restent. Une source qui n'a pas répondu garde ce qu'on savait d'elle, avec son erreur : une coupure d'Internet ne fait pas oublier les mises à jour déjà trouvées.
fn joindre(avant: Value, trouve: Map<String, Value>, tout: bool) -> Map<String, Value> {
    let mut r = avant.as_object().cloned().unwrap_or_default();
    // Une carte AMD ou NVIDIA remplacée par une autre.
    if tout && !trouve.contains_key("Pilote") {
        r.remove("Pilote");
    }
    for (nom, mut x) in trouve {
        let su = r.get(&nom).cloned().unwrap_or_default();
        if vrai(&x["Erreur"]) && su.is_object() && mot(&su["Carte"]) == mot(&x["Carte"]) {
            let erreur = x["Erreur"].take();
            x = su.clone();
            x["Erreur"] = erreur;
        }
        // La même version, dont on savait déjà tout.
        if nom == OPTI && !vrai(&x["Empreinte"]) && vrai(&su["Empreinte"]) && su["Version"] == x["Version"] {
            x = su;
        }
        r.insert(nom, x);
    }
    r
}

#[cfg(test)]
mod essais {
    use super::*;
    fn carte(marque: &'static str, nom: &str) -> Carte {
        Carte { marque, nom: nom.into(), ..Default::default() }
    }
    #[test]
    fn numeros() {
        assert_eq!((numero("26.12.1 (WHQL)"), numero("26"), numero("2.7.5</b>"), numero("v1.2"), numero("1.2.")), (Some("26.12.1"), None, Some("2.7.5"), None, Some("1.2")));
        assert_eq!(version_du_lien("https://github.com/spicetify/cli/releases/tag/v2.46.7"), Some("2.46.7".into()));
        assert_eq!((version_du_lien("https://github.com/spicetify/cli/releases"), version_du_lien("https://github.com/a/b/releases/tag/v1.0-beta")), (None, None));
        assert_eq!(lire_revo("<h3>Revo Uninstaller Pro Version 5.4</h3> <h3>Revo   Uninstaller <b>Freeware</b> Version 2.7.5</h3>"), Some("2.7.5".into()));
        assert_eq!(adresse_claire("https%3A%2F%2Fwww.nvidia.com%2Fa%20b%"), "https://www.nvidia.com/a b%");
    }
    #[test]
    #[ignore = "demande à GitHub"]
    fn en_ligne() {
        let mut v = opti_monor().unwrap();
        println!("{} notes, fil : {:?}", mot(&v["Notes"].take()).len(), version_du_fil(&page(&format!("https://github.com/{DEPOT}/releases.atom")).unwrap().texte()));
        println!("{v:#}");
    }
    #[test]
    fn versions_en_rust() {
        let zip = |v: &str| json!([{ "name": "autre.txt" }, { "name": format!("Opti-Monor-Rust-{v}.zip"), "browser_download_url": format!("https://github.com/{DEPOT}/releases/download/rust-v{v}/Opti-Monor-Rust-{v}.zip"), "digest": "sha256:abc" }]);
        let r = |tag: &str, v: &str| json!({ "tag_name": tag, "html_url": format!("page {tag}"), "body": "notes", "prerelease": true, "assets": zip(v) });
        let mut v = json!([r("v1.11.4", "1.11.4"), r("rust-v0.8.3", "0.8.3"), r("rust-v0.8.10", "0.8.10"), r("rust-v0.8.2", "0.8.2"), { "tag_name": "rust-v0.9.0", "draft": true }]);
        assert_eq!(derniere_rust(&v).unwrap(), json!({ "Version": "0.8.10", "Page": "page rust-v0.8.10", "Fichier": format!("https://github.com/{DEPOT}/releases/download/rust-v0.8.10/Opti-Monor-Rust-0.8.10.zip"), "Empreinte": "abc", "Notes": "notes" }), "ni la version normale, ni un brouillon");
        v[2]["assets"][1]["browser_download_url"] = json!("https://exemple.fr/x.zip");
        assert_eq!(derniere_rust(&v).unwrap()["Fichier"], "", "un fichier d'ailleurs n'est pas pris");
        assert!(derniere_rust(&json!([r("v1.11.4", "1.11.4")])).is_none());
        let fil = "<link href=\"https://github.com/a/b/releases/tag/v1.11.4\"/> x /releases/tag/rust-v0.8.2\"/> /releases/tag/rust-v0.8.12&quot; /releases/tag/rust-v0.8.3";
        assert_eq!((version_du_fil(fil).as_deref(), version_du_fil("/releases/tag/v1.2.3")), (Some("0.8.12"), None));
    }
    #[test]
    fn page_amd() {
        let p = |nom: &str| pages_amd(&carte("AMD", nom));
        assert_eq!(p("AMD Radeon RX 9070 XT")[0], format!("{AMD}/graphics/radeon-rx/radeon-rx-9000-series/amd-radeon-rx-9070-xt.html"));
        assert_eq!((p("AMD Radeon RX 9070 XT").len(), p("AMD Radeon(TM) Graphics").len(), p("AMD Radeon 780M Graphics").len(), p("Radeon RX 580 Series").len()), (2, 1, 1, 0));
        assert!(pages_amd(&Carte { vega: true, ..carte("AMD", "AMD Radeon(TM) Graphics") }).is_empty());
        assert_eq!(lire_amd("<p>Adrenalin 26.11.2 (Optional)</p><p>Adrenalin 26.12.1 (WHQL Recommended)</p>"), Some("26.12.1".into()));
        assert_eq!((lire_amd("Adrenalin  26.11 x<b>Recommended"), lire_amd("Adrenalin Edition")), (Some("26.11".into()), None));
    }
    #[test]
    fn liste_nvidia() {
        let l = "<LookupValueSearch><LookupValues><LookupValue ParentID=\"101\"><Name>GeForce GTX 1060</Name><Value>817</Value></LookupValue><LookupValue ParentID=\"127\"><Name>NVIDIA GeForce RTX 5070 Ti</Name><Value>1041</Value></LookupValue></LookupValues></LookupValueSearch>";
        let p = |n: &str| produit_nvidia(l, n).map(|x| format!("{}/{}", x.0, x.1)).unwrap_or_default();
        assert_eq!((p("NVIDIA GeForce GTX 1060 6GB").as_str(), p("NVIDIA GeForce GTX 1060 with Max-Q Design").as_str(), p("NVIDIA GeForce RTX 5070 Ti").as_str(), p("NVIDIA Truc").as_str()), ("101/817", "101/817", "127/1041", ""));
        assert_eq!(p("NVIDIA GeForce GTX 1060 6 GB"), "101/817");
    }
    #[test]
    fn rien_n_est_oublie() {
        let avant = json!({ "Date": "hier", "OptiMonorRust": { "Version": "1.12", "Empreinte": "abc" }, "Revo": { "Version": "2.7.5" }, "Pilote": { "Version": "26.12.1", "Carte": "RX" }, "Windows": null });
        let m = |v: Value| v.as_object().unwrap().clone();
        let r = joindre(avant.clone(), m(json!({ "Revo": { "Erreur": "p" } })), false);
        assert_eq!((&r["Revo"], &r["Date"]), (&json!({ "Version": "2.7.5", "Erreur": "p" }), &json!("hier")));
        let r = joindre(avant.clone(), m(json!({ "Date": "x", "Pilote": { "Erreur": "p", "Carte": "Autre" }, "OptiMonorRust": { "Version": "1.12", "Empreinte": "" } })), true);
        assert_eq!((&r["Pilote"], &r[OPTI]["Empreinte"], &r["Date"]), (&json!({ "Erreur": "p", "Carte": "Autre" }), &json!("abc"), &json!("x")), "une autre carte : ce qu'on savait de l'ancienne ne vaut plus rien");
        assert!(!joindre(avant, m(json!({ "Date": "x" })), true).contains_key("Pilote"));
        assert_eq!(joindre(Value::Null, m(json!({ "Revo": { "Erreur": "p" } })), true).len(), 1);
    }
    /// Une vraie recherche, avec les mêmes demandes que la 1.11.3 : à lancer à la main, pour voir si les sites se lisent encore.
    #[test]
    #[ignore]
    fn vraie_recherche() {
        let d = Dossier(concat!(env!("CARGO_MANIFEST_DIR"), "/../donnees/fr").into());
        let c = crate::maj::carte().unwrap();
        for (nom, f) in sources(&d, &c) {
            let t0 = std::time::Instant::now();
            let r = f();
            println!("{nom} ({:?}) : {}", t0.elapsed(), format!("{r:?}").chars().take(1500).collect::<String>());
        }
        println!("nvidia : {:?}", nvidia(&carte("NVIDIA", "NVIDIA GeForce RTX 4070")));
    }
}
