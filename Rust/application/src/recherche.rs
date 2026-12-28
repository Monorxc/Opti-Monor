//! Chercher un réglage dans tout Opti Monor. Même façon de noter que la 1.11.3 (`Recherche.ps1`), sur sa liste écrite, ses outils et les deux pages déjà refaites.
use crate::donnees::*;
use crate::etat::Page;
use crate::langue::{anglais, t, tf};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq)]
pub struct Entree {
    pub titre: String,
    pub detail: String,
    pub page: Page,
    pub lieu: String,
    simple: String,
    mots: String,
    tout: String,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trouves {
    pub phrase: String,
    pub liste: Vec<usize>,
}
pub const MAXIMUM: usize = 25;
const VIDES: &str = " a au aux avec ce ces c comment d dans de des du en est et j l la le les ma mes mettre mon n ne ou par pas plus pour qu que qui s sa ses son sur ta te tes ton un une ";
const VIDES_EN: &str = " an and at by do for from how i in is it my of on or set the this to with ";

/// « Écran » et « ecran » sont le même mot.
pub fn simple(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars().flat_map(char::to_lowercase) {
        let x = match c {
            'à'..='å' => "a",
            'ç' => "c",
            'è'..='ë' => "e",
            'ì'..='ï' => "i",
            'ñ' => "n",
            'ò'..='ö' => "o",
            'ù'..='ü' => "u",
            'ý' | 'ÿ' => "y",
            'œ' => "oe",
            'a'..='z' | '0'..='9' | '+' => {
                r.push(c);
                continue;
            }
            _ => {
                if !r.ends_with(' ') && !r.is_empty() {
                    r.push(' ');
                }
                continue;
            }
        };
        r.push_str(x);
    }
    r.trim_end().into()
}
/// « Wi-Fi » se trouve aussi en tapant « wifi ».
fn cherche(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let colle: String = c.iter().enumerate().filter(|(i, x)| !(matches!(x, '-' | '.' | '\'' | '\u{2019}') && *i > 0 && c[i - 1].is_alphanumeric() && c.get(i + 1).is_some_and(|y| y.is_alphanumeric()))).map(|x| x.1).collect();
    if colle == s { simple(s) } else { format!("{} {}", simple(s), simple(&colle)) }
}
pub fn mots_cherches(s: &str) -> Vec<String> {
    let s = simple(s);
    let mots: Vec<&str> = s.split(' ').filter(|m| !m.is_empty()).collect();
    let vide = |m: &str| VIDES.contains(&format!(" {m} ")) || (anglais() && VIDES_EN.contains(&format!(" {m} ")));
    let utiles: Vec<&str> = mots.iter().copied().filter(|m| !vide(m)).collect();
    // Le pluriel trouve aussi le singulier.
    (if utiles.is_empty() { mots } else { utiles }).into_iter().map(|m| if m.len() > 4 && m.ends_with(['s', 'x']) { &m[..m.len() - 1] } else { m }.to_string()).collect()
}
/// Une ligne d'une page garde sa place si tous les mots y sont.
pub fn garde(textes: &[&str], mots: &[String]) -> bool {
    let tout = textes.iter().map(|s| cherche(s)).collect::<Vec<_>>().join(" ");
    mots.iter().all(|m| tout.contains(m.as_str()))
}

fn entree(titre: &str, detail: &str, page: Page, groupe: &str, mots: &str) -> Entree {
    let lieu = if groupe.is_empty() || groupe == titre { page.nom() } else { format!("{} › {groupe}", page.nom()) };
    let s = cherche(titre);
    Entree { tout: format!("{s} {}", cherche(&format!("{detail} {lieu}"))), mots: cherche(mots), simple: s, titre: titre.into(), detail: detail.into(), page, lieu }
}
/// Les lignes de l'onglet Batteries, puis la liste écrite de la 1.11.3, puis ses outils.
pub fn index(d: &Dossier) -> Vec<Entree> {
    let r = lire_psd1(&d.catalogue("Recherche.psd1"));
    // Ces deux lignes n'existent qu'ici : leurs mots aussi, dans les deux langues.
    let mots = |titre: &str| match titre {
        "Place des logos" => "batterie gauche droite côté démarrer logo windows écran position icônes battery left right start screen icons".to_string(),
        "Déplacer les logos" => "batterie décaler curseur position barre écran icônes battery shift slider taskbar screen icons".to_string(),
        "Déconnecter une manette" => "manette ps5 ps4 dualsense edge xbox couper éteindre enlever débrancher bluetooth controller gamepad turn off unplug eject".to_string(),
        "Revient toute seule" => "manette bouton toucher rallumer reconnecter automatique controller button wake reconnect automatic".to_string(),
        _ => mot(&r["Mots"][titre]),
    };
    let logos = t("Logos dans la barre des tâches");
    let mut v: Vec<Entree> = crate::pages::batteries::LIGNES.iter().enumerate().filter(|(n, _)| !crate::pages::batteries::cachees(crate::batteries::par_ecran(d)).contains(n)).map(|(_, (titre, detail))| entree(&t(titre), &t(detail), Page::Batteries, &logos, &mots(titre))).collect();
    if crate::batteries::sait_couper(d) {
        use crate::pages::batteries::MANETTES;
        v.extend(MANETTES.iter().map(|(titre, detail)| entree(&t(titre), &t(detail), Page::Batteries, &t(MANETTES[0].0), &mots(titre))));
    }
    let mut vus: HashSet<String> = v.iter().map(|e| format!("{:?}{}", e.page, simple(&e.titre))).collect();
    for e in liste(&r["Entrees"]) {
        let Some(page) = Page::de(&mot(&e["Onglet"])) else { continue };
        let titre = mot(&e["Titre"]);
        if vus.insert(format!("{page:?}{}", simple(&t(&titre)))) {
            v.push(entree(&t(&titre), &t(&mot(&e["Detail"])), page, "", &format!("{} {}", mot(&e["Mots"]), mots(&titre))));
        }
    }
    for c in liste(&lire_psd1(&d.catalogue("Outils.psd1"))["Categories"]) {
        for o in liste(&c["Outils"]) {
            v.push(entree(&t(&mot(&o["Nom"])), &t(&mot(&o["Texte"])), Page::Outils, &t(&mot(&c["Nom"])), &mots(&mot(&o["Nom"]))));
        }
    }
    v
}

/// Ce que montrent les onglets en ce moment, quand la liste écrite ne le dit pas déjà.
pub fn completer(ecrite: &[Entree], e: &crate::etat::Etat, mots: &dyn Fn(&str) -> String) -> Vec<Entree> {
    let mut v = ecrite.to_vec();
    let mut vus: HashSet<String> = v.iter().map(|e| format!("{:?}{}", e.page, simple(&e.titre))).collect();
    for (page, o) in e.onglets.iter().filter_map(|(p, o)| Some((*p, o.as_ref()?))) {
        for p in o.index(e) {
            for l in p.blocs.iter().filter_map(|b| if let crate::onglets::Bloc::Lignes(l) = b { Some(l) } else { None }).flatten() {
                if !l.titre.is_empty() && vus.insert(format!("{page:?}{}", simple(&l.titre))) {
                    v.push(entree(&l.titre, &l.detail, page, &p.titre, &format!("{} {}", l.mots, mots(&l.titre))));
                }
            }
        }
    }
    v
}

fn note(e: &Entree, mots: &[String]) -> f32 {
    let mut n = 0.0;
    for m in mots {
        let milieu = format!(" {m}");
        n += if e.simple.starts_with(m.as_str()) {
            100.0
        } else if e.simple.contains(&milieu) {
            70.0
        } else if format!(" {}", e.mots).contains(&milieu) {
            45.0
        } else if e.simple.contains(m.as_str()) {
            35.0
        } else if e.tout.contains(m.as_str()) {
            15.0
        } else {
            return 0.0;
        };
    }
    n / mots.len() as f32 - e.simple.len() as f32 / 100.0 // à égalité, le titre le plus court d'abord
}
fn paires(m: &str) -> HashSet<&str> {
    (1..m.len()).filter_map(|i| m.get(i - 1..=i)).collect()
}
/// Le mot connu qui ressemble le plus à un mot mal tapé.
fn proche<'a>(m: &str, index: &'a [Entree]) -> Option<&'a str> {
    if m.len() < 4 {
        return None;
    }
    let p = paires(m);
    let mut mieux = (0.6, None);
    for c in index.iter().flat_map(|e| e.simple.split(' ').chain(e.mots.split(' '))).filter(|c| c.len() >= 4 && c.len().abs_diff(m.len()) <= 3) {
        let q = paires(c);
        let n = 2.0 * p.intersection(&q).count() as f32 / (p.len() + q.len()) as f32;
        if n > mieux.0 {
            mieux = (n, Some(c));
        }
    }
    mieux.1
}

pub fn chercher(index: &[Entree], texte: &str) -> Trouves {
    let texte = texte.trim();
    if texte.is_empty() {
        return Trouves { phrase: t("Tape un mot : bluetooth, HDR, 4000 Hz, démarrage, Discord... « Aller » t'emmène au réglage."), liste: vec![] };
    }
    let lister = |mots: &[String]| {
        let mut v: Vec<(f32, usize)> = if mots.is_empty() { vec![] } else { index.iter().enumerate().map(|(i, e)| (note(e, mots), i)).filter(|x| x.0 > 0.0).collect() };
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.into_iter().map(|x| x.1).collect::<Vec<_>>()
    };
    let mots = mots_cherches(texte);
    let mut l = lister(&mots);
    let mut corrige = String::new();
    if l.is_empty() {
        let connu = |m: &String| index.iter().any(|e| e.tout.contains(m.as_str()) || e.mots.contains(m.as_str()));
        let p: Option<Vec<String>> = mots.iter().map(|m| if connu(m) { Some(m.clone()) } else { proche(m, index).map(String::from) }).collect();
        if let Some(p) = p {
            l = lister(&p);
            corrige = p.join(" ");
        }
    }
    let n = l.len();
    let phrase = if n == 0 {
        tf("Rien pour « %1 ». Essaie un mot plus court, ou un autre mot pour la même chose.", &[&texte])
    } else if !corrige.is_empty() {
        tf("Rien pour « %1 ». Voici les résultats pour « %2 ».", &[&texte, &corrige])
    } else if n > MAXIMUM {
        tf("%1 résultats pour « %2 ». Voici les %3 premiers : ajoute un mot pour préciser.", &[&n, &texte, &MAXIMUM])
    } else {
        tf("%1 résultat%2 pour « %3 ».", &[&n, &if n > 1 { "s" } else { "" }, &texte])
    };
    l.truncate(MAXIMUM);
    Trouves { phrase, liste: l }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn mots() {
        crate::langue::forcer(None);
        assert_eq!(simple("Éteindre l'écran, après"), "eteindre l ecran apres");
        assert_eq!(cherche("Wi-Fi"), "wi fi wifi");
        assert_eq!(mots_cherches("les logos de la barre"), ["logo", "barre"]);
        let i = [entree("Afficher les logos", "Un petit logo par appareil", Page::Batteries, "", "icônes batterie"), entree("HDR", "Écran par écran", Page::Ecrans, "", ""), entree("Bluetooth", "", Page::Reglages, "", "casque")];
        assert_eq!(chercher(&i, "logo").liste, [0]);
        assert_eq!(chercher(&i, "blutooth").liste, [2], "faute de frappe");
        assert_eq!(chercher(&i, "blutooth").phrase, "Rien pour « blutooth ». Voici les résultats pour « bluetooth ».");
        assert_eq!(chercher(&i, "zzz").liste.len(), 0);
        assert!(garde(&["Prévenir quand", "Une notification"], &mots_cherches("prevenir")));
    }
}
