//! Ce que dit une notification de Windows : son XML, lu sans rien charger de plus.
//! La forme est celle que Microsoft décrit (« toast content schema ») ; ce que la barre ne sait pas montrer est ignoré.
use std::collections::HashMap;

/// Combien de temps elle reste, d'après son programme.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Genre {
    #[default]
    Simple,
    /// Vingt-cinq secondes.
    Longue,
    /// Rappel, réveil : jusqu'à ce que la personne la ferme.
    Rappel,
    /// Un appel : pareil, mais il ne sert plus à rien une fois passé.
    Appel,
}
/// Ce qu'un clic doit ouvrir.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Suite {
    /// Rendre ce texte au programme.
    Programme(String),
    /// Une adresse.
    Adresse(String),
    /// Au programme aussi, mais sans rien ouvrir.
    #[default]
    Rien,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Son {
    #[default]
    Ordinaire,
    /// Un son de Windows, par son nom : « Notification.IM ».
    De(String),
    Aucun,
}
/// Un bouton de la notification.
#[derive(Clone, Debug, PartialEq)]
pub struct Bouton {
    pub texte: String,
    /// Rien : il ferme seulement la carte.
    pub suite: Suite,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contenu {
    pub titre: String,
    pub lignes: Vec<String>,
    /// « Par Truc », « youtube.com » : en petit.
    pub source: String,
    pub logo: Option<String>,
    pub rond: bool,
    pub image: Option<String>,
    pub genre: Genre,
    pub suite: Suite,
    pub son: Son,
    /// Le son recommence jusqu'à la réponse : un appel, un réveil.
    pub boucle: bool,
    /// L'heure donnée par le programme, en secondes depuis 1970.
    pub quand: Option<i64>,
    /// Ceux qui n'attendent pas de réponse écrite ni de choix : la barre n'en a pas.
    pub boutons: Vec<Bouton>,
}

/// Une balise : ses valeurs, puis ce qu'il y a dedans.
#[derive(Debug, Default)]
struct Balise {
    nom: String,
    valeurs: HashMap<String, String>,
    enfants: Vec<Balise>,
    texte: String,
}
impl Balise {
    fn de(&self, nom: &str) -> Option<&str> {
        self.valeurs.get(nom).map(String::as_str)
    }
    fn est(&self, nom: &str, valeur: &str) -> bool {
        self.de(nom).is_some_and(|v| v.eq_ignore_ascii_case(valeur))
    }
    fn fils<'a>(&'a self, nom: &'a str) -> impl Iterator<Item = &'a Balise> {
        self.enfants.iter().filter(move |e| e.nom.eq_ignore_ascii_case(nom))
    }
    /// Toutes celles de ce nom, à toute profondeur, dans l'ordre.
    fn toutes<'a>(&'a self, nom: &str, v: &mut Vec<&'a Balise>) {
        for e in &self.enfants {
            if e.nom.eq_ignore_ascii_case(nom) {
                v.push(e);
            }
            e.toutes(nom, v);
        }
    }
}
/// Au-delà, ce n'est plus une notification (Windows s'arrête à 5 Ko).
const AU_PLUS: usize = 64 << 10;
const PROFOND: usize = 24;

fn en_clair(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut reste = t;
    while let Some(n) = reste.find('&') {
        s.push_str(&reste[..n]);
        reste = &reste[n..];
        let fin = reste.char_indices().take(12).find(|c| c.1 == ';').map(|c| c.0);
        let lu = fin.and_then(|f| match &reste[1..f] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            n => n.strip_prefix("#x").or(n.strip_prefix("#X")).map(|h| u32::from_str_radix(h, 16)).or_else(|| n.strip_prefix('#').map(str::parse)).and_then(|n| char::from_u32(n.ok()?)),
        });
        match (lu, fin) {
            (Some(c), Some(f)) => {
                s.push(c);
                reste = &reste[f + 1..];
            }
            _ => {
                s.push('&');
                reste = &reste[1..];
            }
        }
    }
    s + reste
}
fn valeurs(mut t: &str) -> HashMap<String, String> {
    let mut v = HashMap::new();
    while let Some(n) = t.find('=') {
        let nom = t[..n].trim().to_string();
        let suite = t[n + 1..].trim_start();
        let Some(g) = suite.chars().next().filter(|c| matches!(c, '"' | '\'')) else { break };
        let Some(fin) = suite[1..].find(g) else { break };
        v.insert(nom, en_clair(&suite[1..1 + fin]));
        t = &suite[fin + 2..];
    }
    v
}
/// La fin d'une balise : le premier « > » hors des guillemets.
fn fin_de_balise(t: &str) -> Option<usize> {
    let mut dans = None;
    t.char_indices().find_map(|(n, c)| match (dans, c) {
        (None, '>') => Some(n),
        (None, '"' | '\'') => {
            dans = Some(c);
            None
        }
        (Some(d), c) if d == c => {
            dans = None;
            None
        }
        _ => None,
    })
}
fn arbre(t: &str) -> Option<Balise> {
    if t.len() > AU_PLUS {
        return None;
    }
    let mut pile = vec![Balise::default()];
    let mut reste = t;
    while let Some(n) = reste.find('<') {
        let ici = pile.last_mut()?;
        ici.texte += &en_clair(&reste[..n]);
        reste = &reste[n..];
        if let Some(c) = reste.strip_prefix("<![CDATA[") {
            let fin = c.find("]]>")?;
            ici.texte += &c[..fin];
            reste = &c[fin + 3..];
        } else if reste.starts_with("<!--") {
            reste = &reste[reste.find("-->")? + 3..];
        } else if reste.starts_with("<?") || reste.starts_with("<!") {
            reste = &reste[reste.find('>')? + 1..];
        } else if reste.starts_with("</") {
            reste = &reste[reste.find('>')? + 1..];
            if pile.len() < 2 {
                return None;
            }
            let b = pile.pop()?;
            pile.last_mut()?.enfants.push(b);
        } else {
            let fin = fin_de_balise(reste)?;
            let dedans = &reste[1..fin];
            reste = &reste[fin + 1..];
            let (seule, dedans) = dedans.strip_suffix('/').map_or((false, dedans), |d| (true, d));
            let coupe = dedans.find(char::is_whitespace).unwrap_or(dedans.len());
            let b = Balise { nom: dedans[..coupe].to_string(), valeurs: valeurs(&dedans[coupe..]), ..Default::default() };
            if seule {
                pile.last_mut()?.enfants.push(b);
            } else if pile.len() < PROFOND {
                pile.push(b);
            } else {
                return None;
            }
        }
    }
    let racine = pile.pop().filter(|_| pile.is_empty())?;
    racine.enfants.into_iter().find(|b| b.nom.eq_ignore_ascii_case("toast"))
}

/// Une ligne propre : ni caractères de commande, ni de quoi écrire à l'envers ou déborder.
pub fn net(t: &str) -> String {
    let mut s = String::new();
    for m in t.split_whitespace() {
        let m: String = m.chars().filter(|c| !c.is_control() && !matches!(c, '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}' | '\u{200B}' | '\u{FEFF}')).collect();
        if !m.is_empty() {
            if !s.is_empty() {
                s.push(' ');
            }
            s += &m;
        }
        if s.len() > 1200 {
            break;
        }
    }
    s
}
/// Les textes qui changent sont donnés à part : « {progression} » attend sa valeur. Sans elle, rien à montrer.
fn rempli(t: String, valeurs: &[(String, String)]) -> String {
    match t.strip_prefix('{').and_then(|m| m.strip_suffix('}')) {
        Some(m) if m.chars().all(|c| c.is_alphanumeric() || c == '_') => valeurs.iter().find(|v| v.0 == m).map_or(String::new(), |v| net(&v.1)),
        _ => t,
    }
}

/// Une date « 2026-12-31T08:15:00Z », en secondes depuis 1970.
fn instant(t: &str) -> Option<i64> {
    let n = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse::<i64>().ok());
    let (a, m, j, h, mi, s) = (n(0, 4)?, n(5, 7)?, n(8, 10)?, n(11, 13)?, n(14, 16)?, n(17, 19).unwrap_or(0));
    if !(1..=12).contains(&m) || !(1..=31).contains(&j) || h > 23 || mi > 59 {
        return None;
    }
    // Jours depuis 1970, calendrier grégorien (algorithme de Howard Hinnant, domaine public).
    let (y, m2) = if m <= 2 { (a - 1, m + 9) } else { (a, m - 3) };
    let (ere, an) = (y.div_euclid(400), y.rem_euclid(400));
    let jours = ere * 146_097 + an * 365 + an / 4 - an / 100 + (153 * m2 + 2) / 5 + j - 1 - 719_468;
    let suite = &t[19.min(t.len())..];
    let decale = suite.find(['+', '-']).and_then(|p| {
        let z = &suite[p..];
        let (h, m) = (z.get(1..3)?.parse::<i64>().ok()?, z.get(z.len().saturating_sub(2)..)?.parse::<i64>().ok()?);
        Some((h * 60 + m) * if z.starts_with('-') { -60 } else { 60 })
    });
    Some(jours * 86_400 + h * 3600 + mi * 60 + s - decale.unwrap_or(0))
}

/// Windows n'en montre pas plus.
const BOUTONS: usize = 5;
fn bouton(b: &Balise) -> Option<Bouton> {
    let dit = b.de("arguments").unwrap_or_default().to_string();
    let texte = net(b.de("content").unwrap_or_default());
    let (texte, suite) = match b.de("activationType").map(str::to_lowercase).as_deref() {
        // « Plus tard » n'appartient qu'à Windows.
        Some("system") if dit.eq_ignore_ascii_case("dismiss") => (if texte.is_empty() { crate::langue::t("Fermer").to_string() } else { texte }, Suite::Rien),
        Some("system") => return None,
        Some("protocol") if adresse_sure(&dit) => (texte, Suite::Adresse(dit)),
        Some("protocol") => return None,
        _ => (texte, Suite::Programme(dit)),
    };
    (!texte.is_empty()).then_some(Bouton { texte, suite })
}

/// Ce qu'il y a à montrer. Rien si ce n'est pas une notification lisible.
pub fn lire(xml: &str, donnees: &[(String, String)]) -> Option<Contenu> {
    let t = arbre(xml.trim_start_matches('\u{feff}').trim_end_matches('\0'))?;
    let mut c = Contenu::default();
    let visuel = t.fils("visual").next()?;
    // Un programme peut décrire la même chose pour d'anciens Windows : la forme d'aujourd'hui d'abord.
    let modele = visuel.fils("binding").find(|b| b.est("template", "ToastGeneric")).or(visuel.fils("binding").next())?;
    let mut textes = vec![];
    modele.toutes("text", &mut textes);
    for x in textes {
        let mot = rempli(net(&x.texte), donnees);
        if mot.is_empty() {
            continue;
        }
        if x.est("placement", "attribution") {
            c.source = mot;
        } else if c.titre.is_empty() {
            c.titre = mot;
        } else {
            c.lignes.push(mot);
        }
    }
    let mut images = vec![];
    modele.toutes("image", &mut images);
    for i in images {
        let Some(ou) = i.de("src").filter(|s| !s.is_empty()) else { continue };
        if i.est("placement", "appLogoOverride") {
            c.logo = Some(ou.to_string());
            c.rond = i.est("hint-crop", "circle");
        } else if c.image.is_none() || i.est("placement", "hero") {
            c.image = Some(ou.to_string());
        }
    }
    let actions = t.fils("actions").next();
    let boutons = || actions.into_iter().flat_map(|a| a.fils("action")).filter(|b| !b.est("placement", "contextMenu"));
    let reponse = actions.is_some_and(|a| a.fils("input").next().is_some());
    let retient = reponse || boutons().next().is_some();
    if !reponse {
        c.boutons = boutons().filter_map(bouton).take(BOUTONS).collect();
    }
    c.genre = match t.de("scenario").map(str::to_lowercase).as_deref() {
        // Windows n'écoute « rappel » et « réveil » que si la notification a un bouton.
        Some("reminder" | "alarm") if retient => Genre::Rappel,
        Some("incomingcall") => Genre::Appel,
        _ if t.est("duration", "long") => Genre::Longue,
        _ => Genre::Simple,
    };
    let lance = t.de("launch").unwrap_or_default().to_string();
    c.suite = match t.de("activationType").map(str::to_lowercase).as_deref() {
        Some("protocol") => Suite::Adresse(lance),
        Some("background") => Suite::Rien,
        _ => Suite::Programme(lance),
    };
    if let Some(s) = t.fils("audio").next() {
        c.son = match s.de("src").and_then(|s| s.strip_prefix("ms-winsoundevent:")) {
            _ if s.est("silent", "true") => Son::Aucun,
            Some(n) => Son::De(n.to_string()),
            // Un son à lui, rangé dans son programme : celui de Windows à la place.
            None => Son::Ordinaire,
        };
    }
    c.boucle = matches!(c.genre, Genre::Rappel | Genre::Appel) && t.fils("audio").next().is_some_and(|s| s.est("loop", "true"));
    c.quand = t.de("displayTimestamp").and_then(instant);
    (!c.titre.is_empty() || !c.lignes.is_empty() || c.image.is_some()).then_some(c)
}

/// Une adresse que Windows saurait ouvrir depuis une notification. Jamais un fichier ni un programme.
pub fn adresse_sure(a: &str) -> bool {
    let Some((sorte, reste)) = a.split_once(':') else { return false };
    let bonne = sorte.len() > 1 && sorte.starts_with(|c: char| c.is_ascii_alphabetic()) && sorte.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'));
    bonne && !reste.is_empty() && !["file", "shell", "javascript", "vbscript", "data", "ms-msdt", "search-ms", "search"].iter().any(|x| sorte.eq_ignore_ascii_case(x)) && !a.chars().any(char::is_control)
}

/// Le fichier d'une image de notification, sur ce PC seulement : rien n'est cherché sur Internet ni sur un autre PC.
pub fn fichier_ici(src: &str) -> Option<std::path::PathBuf> {
    let chemin = match src.get(..8).filter(|d| d.eq_ignore_ascii_case("file:///")) {
        Some(_) => {
            let mut o = vec![];
            let b = src[8..].as_bytes();
            let mut i = 0;
            while i < b.len() {
                let code = (b[i] == b'%').then(|| src[8..].get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
                o.push(code.unwrap_or(b[i]));
                i += if code.is_some() { 3 } else { 1 };
            }
            String::from_utf8(o).ok()?.replace('/', "\\")
        }
        None => src.to_string(),
    };
    let c = chemin.as_bytes();
    (c.len() > 3 && c[0].is_ascii_alphabetic() && c[1] == b':' && c[2] == b'\\').then(|| chemin.into())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn boutons_lus() {
        crate::langue::choisir(Some("fr"), None);
        let x = |a: &str| lire(&format!("<toast scenario=\"reminder\"><visual><binding><text>T</text></binding></visual><actions>{a}</actions></toast>"), &[]).unwrap();
        let c = x(r#"<action content="Oui" arguments="r=1&amp;b" activationType="background"/><action content="Voir" arguments="https://a.b/" activationType="protocol"/><action content="Non" arguments="file:///c:/x.exe" activationType="protocol"/><action content="" arguments="dismiss" activationType="system"/><action content="Plus tard" arguments="snooze" activationType="system"/><action content="Menu" arguments="m" placement="contextMenu"/>"#);
        let b = |t: &str, suite| Bouton { texte: t.into(), suite };
        assert_eq!(c.boutons, [b("Oui", Suite::Programme("r=1&b".into())), b("Voir", Suite::Adresse("https://a.b/".into())), b("Fermer", Suite::Rien)]);
        assert_eq!(c.genre, Genre::Rappel);
        let c = x(r#"<input id="t" type="text"/><action content="Envoyer" arguments="r"/>"#);
        assert_eq!((c.boutons.len(), c.genre), (0, Genre::Rappel), "une réponse écrite : pas de bouton, mais elle attend quand même");
    }
    #[test]
    fn notification_ordinaire() {
        let c = lire(r#"<?xml version="1.0"?><toast launch="a=1&amp;b=&quot;2&quot;" duration="long"><visual><binding template="ToastGeneric"><text>L&#233;a &lt;3</text><text>Tu   viens
            ce soir ?</text><text placement="attribution">par Discord</text><image placement="appLogoOverride" hint-crop="circle" src="C:\t\a.png"/><image src='https://x/y.png'/></binding></visual><audio src="ms-winsoundevent:Notification.IM"/></toast>"#, &[]).unwrap();
        assert_eq!((c.titre.as_str(), c.lignes.clone(), c.source.as_str()), ("Léa <3", vec!["Tu viens ce soir ?".to_string()], "par Discord"));
        assert_eq!((c.logo.as_deref(), c.rond, c.image.as_deref()), (Some("C:\\t\\a.png"), true, Some("https://x/y.png")));
        assert_eq!((c.genre, c.suite, c.son, c.boutons.len()), (Genre::Longue, Suite::Programme("a=1&b=\"2\"".into()), Son::De("Notification.IM".into()), 0));
    }
    #[test]
    fn appel_rappel_adresse_et_silence() {
        let f = |r: &str, a: &str| lire(&format!("<toast {r}><visual><binding template='ToastText02'><text id='1'>T</text></binding></visual>{a}</toast>"), &[]).unwrap();
        assert_eq!(f("scenario='incomingCall'", "").genre, Genre::Appel);
        assert_eq!(f("scenario='reminder'", "").genre, Genre::Simple, "sans bouton, Windows n'en fait pas un rappel");
        assert_eq!(f("scenario='reminder'", "<actions><action content='Ok' arguments='x'/></actions>").genre, Genre::Rappel);
        assert_eq!(f("activationType='protocol' launch='https://a.fr'", "").suite, Suite::Adresse("https://a.fr".into()));
        assert_eq!(f("activationType='background' launch='x'", "").suite, Suite::Rien);
        assert_eq!(f("", "<audio silent='true'/>").son, Son::Aucun);
    }
    #[test]
    fn choses_tordues() {
        for x in ["", "<toast>", "<toast/>", "<a><b></a></b>", "<toast><visual><binding template='ToastGeneric'></binding></visual></toast>", "</toast>", "<toast a='", "<![CDATA[", &"<a>".repeat(500)] {
            assert_eq!(lire(x, &[]), None, "{x}");
        }
        let c = lire("<toast><visual><binding template='ToastGeneric'><text>a > b & c</text><text>{valeur}</text><group><subgroup><text><![CDATA[<gras>]]></text></subgroup></group></binding></visual></toast>", &[("autre".into(), "x".into())]).unwrap();
        assert_eq!((c.titre.as_str(), c.lignes.as_slice()), ("a > b & c", &["<gras>".to_string()][..]));
        let c = lire("<toast><visual><binding template='ToastGeneric'><text>{titre}</text></binding></visual></toast>", &[("titre".into(), "Envoi".into())]).unwrap();
        assert_eq!(c.titre, "Envoi");
        assert_eq!(net("a\u{202E}b\u{7}\n c"), "ab c");
    }
    #[test]
    fn heures() {
        assert_eq!(instant("1970-01-02T00:00:10Z"), Some(86_410));
        assert_eq!(instant("2026-12-31T08:15:00+01:00"), Some(1_798_701_300));
        assert_eq!(instant("2026-12-31T07:15:00.000Z"), Some(1_798_701_300));
        assert_eq!((instant("hier"), instant("2026-13-31T08:15:00Z")), (None, None));
    }
    #[test]
    fn adresses() {
        for a in ["https://a.fr", "ms-settings:notifications", "steam://run/1", "discord:-/x"] {
            assert!(adresse_sure(a), "{a}");
        }
        for a in ["C:\\Windows\\notepad.exe", "file:///C:/x.exe", "\\\\serveur\\x", "calc.exe", "shell:startup", "https:", "a\nb:c", ""] {
            assert!(!adresse_sure(a), "{a}");
        }
    }
    #[test]
    fn images_de_ce_pc_seulement() {
        assert_eq!(fichier_ici("file:///C:/Mes%20images/%C3%A9.png").unwrap(), std::path::PathBuf::from("C:\\Mes images\\é.png"));
        assert_eq!(fichier_ici("C:\\a.png").unwrap(), std::path::PathBuf::from("C:\\a.png"));
        for x in ["https://a.fr/b.png", "\\\\serveur\\b.png", "file://serveur/b.png", "ms-appx:///b.png", ""] {
            assert_eq!(fichier_ici(x), None, "{x}");
        }
    }
}
