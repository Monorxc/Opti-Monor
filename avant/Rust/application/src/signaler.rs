//! « Signaler un problème » : le message est préparé ici, montré en entier, puis copié ou enregistré dans un fichier. Rien ne part tout seul. Même contenu que Signaler.ps1, plus le diagnostic du PC (`diagnostic.rs`).
//! Le nom d'utilisateur, celui du PC, les dossiers personnels, les adresses et les numéros de série en sont retirés.
use crate::donnees::Dossier;
use crate::journal::{Filtre, Source};
use crate::langue::{t, tf, tp};
use crate::moteur::{Lu, Reglages};
use crate::{batteries, dates, pc, systeme};

pub const PAGE: &str = "https://github.com/Monorxc/Opti-Monor";
const PROGRAMMES: [&str; 9] = ["Opti Monor.exe", "OptiMonorRust.exe", "Batteries.exe", "TrayCompact.exe", "Carte.exe", "Energie.exe", "Fps.exe", "Lecture.exe", "Systeme.exe"];
const GARDEES: usize = 6;

// --------------------------------------------------- Rien de personnel ------

/// Ce que ce PC a de personnel, à retirer partout.
pub struct Qui {
    pub compte: String,
    pub machine: String,
    pub dossier: String,
    pub profil: String,
}
impl Qui {
    pub fn ici(d: &Dossier) -> Qui {
        let v = |n: &str| std::env::var(n).unwrap_or_default();
        Qui { compte: v("USERNAME"), machine: v("COMPUTERNAME"), dossier: d.0.display().to_string(), profil: v("USERPROFILE") }
    }
}
fn mot(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}
fn separe(c: char) -> bool {
    c == '\\' || c == '/'
}
/// Ce qui peut faire partie d'un nom de dossier.
fn nom(c: char) -> bool {
    !matches!(c, '\\' | '/' | '"' | '\'' | '<' | '>' | '|' | ':' | '*' | '?' | '\r' | '\n')
}
/// `texte` commence ici, sans regarder les majuscules : où il finit.
fn suit(c: &[char], i: usize, texte: &str) -> Option<usize> {
    let mut j = i;
    for x in texte.chars() {
        if !c.get(j)?.to_lowercase().eq(x.to_lowercase()) {
            return None;
        }
        j += 1;
    }
    Some(j)
}
/// La fin de la suite de caractères de ce genre.
fn tant_que(c: &[char], i: usize, f: impl Fn(char) -> bool) -> usize {
    i + c[i.min(c.len())..].iter().take_while(|x| f(**x)).count()
}
fn debut_de_mot(c: &[char], i: usize) -> bool {
    i == 0 || !mot(c[i - 1])
}
/// Remplace tout ce que `f` reconnaît. Elle rend la fin de ce qu'elle a reconnu, et ce qui prend sa place.
fn remplacer(s: String, f: impl Fn(&[char], usize) -> Option<(usize, String)>) -> String {
    let c: Vec<char> = s.chars().collect();
    let (mut r, mut i) = (String::with_capacity(s.len()), 0);
    while i < c.len() {
        match f(&c, i).filter(|x| x.0 > i) {
            Some((j, neuf)) => {
                r += &neuf;
                i = j;
            }
            None => {
                r.push(c[i]);
                i += 1;
            }
        }
    }
    r
}
/// `C:\Users\` quelqu'un, sauf ceux que tout le monde a.
fn dossier_de_quelquun(c: &[char], i: usize) -> Option<(usize, String)> {
    let barres = |i: usize| Some(tant_que(c, i, separe)).filter(|j| *j > i);
    if !c[i].is_ascii_alphabetic() || !debut_de_mot(c, i) || c.get(i + 1) != Some(&':') {
        return None;
    }
    let j = barres(suit(c, barres(i + 2)?, "Users")?)?;
    let commun = ["(nom)", "(name)"].iter().any(|x| suit(c, j, x).is_some()) || ["Public", "Default"].iter().any(|x| suit(c, j, x).is_some_and(|k| !c.get(k).is_some_and(|x| mot(*x))));
    let k = tant_que(c, j, nom);
    (!commun && k > j).then(|| (k, c[i..j].iter().collect::<String>() + &t("(nom)")))
}
fn adresse_mail(c: &[char], i: usize) -> Option<(usize, String)> {
    let domaine = |x: char| mot(x) || x == '-';
    let a = tant_que(c, i, |x| mot(x) || matches!(x, '.' | '+' | '-'));
    let mut j = (a > i && c.get(a) == Some(&'@')).then(|| tant_que(c, a + 1, domaine)).filter(|j| *j > a + 1)?;
    let premier = j;
    while c.get(j) == Some(&'.') && c.get(j + 1).is_some_and(|x| domaine(*x)) {
        j = tant_que(c, j + 1, domaine);
    }
    (j > premier).then(|| (j, t("(adresse e-mail)")))
}
fn compte_windows(c: &[char], i: usize) -> Option<(usize, String)> {
    let mut j = ["S-1-5-21", "S-1-12-1"].iter().find_map(|x| suit(c, i, x)).filter(|_| debut_de_mot(c, i))?;
    let premier = j;
    while c.get(j) == Some(&'-') && c.get(j + 1).is_some_and(|x| x.is_ascii_digit()) {
        j = tant_que(c, j + 1, |x| x.is_ascii_digit());
    }
    (j > premier).then(|| (j, t("(compte)")))
}
/// `0C:1A:2b:3C:4d:5E`
fn adresse_reseau(c: &[char], i: usize) -> Option<(usize, String)> {
    let v = c.get(i..i + 17)?;
    let bon = v.iter().enumerate().all(|(n, x)| if n % 3 == 2 { matches!(x, ':' | '-') } else { x.is_ascii_hexdigit() });
    (bon && debut_de_mot(c, i) && !c.get(i + 17).is_some_and(|x| mot(*x))).then(|| (i + 17, t("(adresse)")))
}
/// Le numéro de série d'un appareil suit son modèle : `USB\VID_046D&PID_C547\8&2F1A`.
fn numero_de_serie(c: &[char], i: usize) -> Option<(usize, String)> {
    let barre = |i: usize| c.get(i).is_some_and(|x| matches!(x, '\\' | '#')).then_some(i + 1);
    ["USBSTOR", "USB", "HID", "BTHENUM", "BTHLEDEVICE", "DISPLAY"].iter().find_map(|x| {
        let a = barre(suit(c, i, x)?)?;
        let b = tant_que(c, a, |x| !matches!(x, '\\' | '#' | '"' | '\'') && !x.is_whitespace());
        let d = barre(b).filter(|_| b > a)?;
        let e = tant_que(c, d, |x| !matches!(x, '"' | '\'' | '|') && !x.is_whitespace());
        (e > d).then(|| (e, c[i..d].iter().collect::<String>() + &t("(numéro)")))
    })
}
pub fn cacher(texte: &str, q: &Qui) -> String {
    let mut s = texte.to_string();
    for (quoi, neuf) in [(&q.dossier, "[Opti Monor]".to_string()), (&q.profil, format!("C:\\Users\\{}", t("(nom)")))] {
        if quoi.chars().count() > 3 {
            for x in [quoi.clone(), quoi.replace('\\', "/")] {
                s = remplacer(s, |c, i| Some((suit(c, i, &x)?, neuf.clone())));
            }
        }
    }
    s = remplacer(s, dossier_de_quelquun);
    s = remplacer(s, |c, i| {
        let j = suit(c, i, "OneDrive - ")?;
        let k = tant_que(c, j, nom);
        (k > j).then(|| (k, c[i..i + 8].iter().collect()))
    });
    s = remplacer(s, adresse_mail);
    s = remplacer(s, compte_windows);
    s = remplacer(s, adresse_reseau);
    s = remplacer(s, numero_de_serie);
    // Un nom en deux lettres (« PC ») est un mot de tous les jours : il ne se retire que dans les dossiers.
    for (quoi, neuf) in [(&q.compte, t("(nom)")), (&q.machine, "(PC)".into())] {
        if quoi.chars().count() > 2 {
            s = remplacer(s, |c, i| suit(c, i, quoi).filter(|j| debut_de_mot(c, i) && !c.get(*j).is_some_and(|x| mot(*x))).map(|j| (j, neuf.clone())));
        }
    }
    s
}

// ------------------------------------------------------ Ce qui est arrivé ------

#[derive(Clone, Debug, PartialEq)]
struct Erreur {
    date: i64,
    texte: String,
    fois: u32,
}
/// « 24/12/2026 13:57:05 », seule sur sa ligne.
fn date_ecrite(l: &str) -> Option<i64> {
    let o = l.as_bytes();
    let bon = o.len() == 19 && l.is_ascii() && o.iter().zip(b"00/00/0000 00:00:00").all(|(a, b)| if *b == b'0' { a.is_ascii_digit() } else { a == b });
    bon.then(|| dates::lire(&format!("{}-{}-{}T{}", &l[6..10], &l[3..5], &l[..2], &l[11..]))).flatten()
}
/// Celles de `erreurs.txt` (la 1.11.3), et celles du journal de cette version-ci : une heure universelle, puis le texte.
fn blocs(texte: &str) -> Vec<(i64, Vec<&str>)> {
    let mut v: Vec<(i64, Vec<&str>)> = vec![];
    for l in texte.trim_start_matches('\u{feff}').lines() {
        let nombre = l.split_once(' ').filter(|x| x.0.len() == 10).and_then(|x| Some((x.0.parse::<u64>().ok()?, x.1)));
        if let Some(d) = date_ecrite(l.trim_end()) {
            v.push((d, vec![]));
        } else if let Some((s, reste)) = nombre {
            v.push((dates::de_fichier(std::time::UNIX_EPOCH + std::time::Duration::from_secs(s)), vec![reste]));
        } else if let Some(b) = v.last_mut().filter(|_| !l.trim().is_empty()) {
            b.1.push(l);
        }
    }
    v
}
/// De la plus récente à la plus ancienne. Une erreur qui se répète n'est écrite qu'une fois.
fn erreurs(textes: &[String]) -> Vec<Erreur> {
    let mut v: Vec<(i64, Vec<&str>)> = textes.iter().flat_map(|x| blocs(x)).collect();
    v.reverse();
    v.sort_by_key(|b| std::cmp::Reverse(b.0));
    let mut vues: Vec<Erreur> = vec![];
    for (date, l) in v {
        let texte = l.join("\n");
        if let Some(x) = vues.iter_mut().find(|x| x.texte == texte) {
            x.fois += 1;
        } else if !texte.is_empty() && vues.len() < GARDEES {
            vues.push(Erreur { date, texte, fois: 1 });
        }
    }
    vues
}
fn a_nous(nom: &str) -> bool {
    PROGRAMMES.iter().any(|p| p.eq_ignore_ascii_case(nom.trim()))
}
/// Ce que Windows a noté depuis deux semaines : un de nos programmes arrêté net ou figé, ou l'explorateur (la barre des tâches).
fn plantages(j: &dyn Source) -> Vec<(i64, String)> {
    let mut v: Vec<_> = ["Application Error", "Application Hang", ".NET Runtime"].into_iter().flat_map(|source| j.lire(&Filtre { journaux: &["Application"], source, jours: 14, ..Default::default() }, 300).unwrap_or_default()).collect();
    v.sort_by_key(|m| std::cmp::Reverse(m.date));
    v.into_iter().take(300).filter_map(|m| {
        let x = |n: usize| m.valeur(n).to_string();
        let texte = if m.source == ".NET Runtime" {
            let tout = m.valeurs.first()?;
            tout.lines().next().and_then(|l| l.split_once(':')).filter(|l| a_nous(l.1))?;
            tout.lines().filter(|l| !l.trim().is_empty()).take(9).collect::<Vec<_>>().join("\n")
        } else if !a_nous(&x(0)) && !x(0).eq_ignore_ascii_case("explorer.exe") {
            return None;
        } else if m.source == "Application Hang" {
            tf("%1 %2 ne répondait plus", &[&x(0), &x(1)])
        } else {
            tf("%1 %2 s'est arrêté : %3 %4, code %5", &[&x(0), &x(1), &x(3), &x(4), &x(6)])
        };
        Some((m.date, texte))
    }).take(GARDEES).collect()
}

// ------------------------------------------------------------- Le PC ------

fn version_windows() -> String {
    const V: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion";
    let build = pc::lire_texte(V, "CurrentBuild");
    format!("Windows {} {} ({build}.{})", if build.parse::<u32>().unwrap_or(0) >= 22000 { 11 } else { 10 }, pc::lire_texte(V, "DisplayVersion"), pc::lire_nombre(V, "UBR").unwrap_or(0))
}

// ------------------------------------------------------------- Le message ------

/// Ce que la fenêtre sait déjà, donné au travail à part.
pub struct Contexte {
    pub mode: String,
    pub version: String,
    pub fenetre: (i32, i32, u32),
    pub reglages: Option<Reglages>,
    /// La fiche du PC. Vide : il n'est pas encore lu.
    pub pc: Vec<String>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Rapport {
    pub titre: String,
    /// Le titre d'une partie, et ce qu'elle dit. Une partie vide n'y est pas.
    pub parties: Vec<(String, String)>,
}
pub fn dire_oui(oui: bool) -> String {
    tp("fn Format-OuiNon", if oui { "oui" } else { "non" })
}
fn lignes_etat(d: &Dossier, c: &Contexte) -> Vec<String> {
    let l = batteries::Logos::lire(d);
    let marche = |n: &str| !systeme::processus(&[n]).is_empty();
    let barre = t(if marche("TrayCompact") { "en marche" } else if crate::onglets::barre::en_place() { "arrêté" } else { "pas installé" });
    let mut v = vec![
        tf("Version en Rust %1", &[&env!("CARGO_PKG_VERSION")]),
        tf("Mode %1, lancé en administrateur : %2", &[&c.mode, &dire_oui(pc::administrateur())]),
        tf("Fenêtre de %1 × %2, affichage Windows à %3 %", &[&c.fenetre.0, &c.fenetre.1, &c.fenetre.2]),
        tf("Logos des batteries : %1, profil tout seul : %2, icônes toujours visibles : %3, icône d'Opti Monor : %4, programme en marche : %5", &[&dire_oui(l.oui("Actif")), &dire_oui(l.oui("Jeux")), &dire_oui(l.oui("Icones")), &dire_oui(l.raccourcis()), &dire_oui(marche("Batteries"))]),
        tf("Taille de la barre des tâches (TrayCompact) : %1", &[&barre]),
    ];
    if let Some(r) = c.reglages.as_ref().filter(|r| !r.origine.is_empty()) {
        let changes: Vec<String> = r.catalogue.tous().filter(|x| r.origine.contains(&x.id)).map(|x| format!("{} ({})", x.nom_affiche(), if r.lu(&x.id) == Lu::Inconnu { t("inconnu") } else { r.lu(&x.id).dire() })).collect();
        v.push(tf("Réglages de Windows déjà changés ici : %1", &[&changes.join(", ")]));
    }
    v
}
fn composer(titre: String, parties: Vec<(&str, Vec<String>)>, q: &Qui) -> Rapport {
    let parties = parties.into_iter().filter(|p| p.1.iter().any(|l| !l.trim().is_empty())).map(|(t_, l)| (t(t_), cacher(&l.join("\n"), q))).collect();
    Rapport { titre, parties }
}
/// À lancer à part.
pub fn preparer(d: &Dossier, c: Contexte) -> Rapport {
    let diagnostic = {
        let d = d.clone();
        std::thread::spawn(move || crate::diagnostic::parties(&d))
    };
    let notes = plantages(&crate::journal::Windows);
    let lire = |f: std::path::PathBuf| std::fs::read(f).map(|o| pc::decoder(&o)).unwrap_or_default();
    let journal = std::env::current_exe().unwrap_or_default().with_file_name("opti-monor-rust.log");
    let rig: String = lire(d.donnee("essai-rig.txt")).trim_start_matches('\u{feff}').trim().chars().take(6000).collect();
    let date = |s: i64| dates::format(s, "dd/MM/yyyy HH:mm:ss");
    let lignes = if c.pc.is_empty() { vec![version_windows()] } else { c.pc.clone() };
    let erreurs = erreurs(&[lire(d.donnee("erreurs.txt")), lire(journal)]).into_iter().map(|e| format!("{}{}\n{}", date(e.date), if e.fois > 1 { tf(" (%1 fois)", &[&e.fois]) } else { String::new() }, e.texte)).collect();
    let mut vu = diagnostic.join().unwrap_or_default();
    let mut parties = vec![("PC", lignes), ("Opti Monor", lignes_etat(d, &c))];
    parties.append(&mut vu);
    parties.extend([
        ("Erreurs de l'application", erreurs),
        ("Notés par Windows", notes.into_iter().map(|(s, x)| format!("{} - {x}", date(s))).collect()),
        ("Essai du casque RIG", vec![rig]),
    ]);
    composer(
        tf("Opti Monor %1, le %2", &[&c.version, &dates::format(dates::ici(), &t("dd/MM/yyyy à HH:mm"))]),
        parties,
        &Qui::ici(d),
    )
}
/// Ce qui est copié : l'histoire, puis les parties gardées. `None` : la personne n'en veut aucune.
pub fn message(histoire: &str, r: &Rapport, garde: impl Fn(usize) -> bool) -> String {
    let histoire = Some(histoire.trim()).filter(|h| !h.is_empty()).map_or_else(|| t("(ce que je faisais, et ce qui ne va pas)"), String::from);
    let parties: Vec<String> = r.parties.iter().enumerate().filter(|x| garde(x.0)).map(|(_, (titre, texte))| format!("\n[{titre}]\n{texte}")).collect();
    if parties.is_empty() {
        return histoire;
    }
    // Les trois accents graves : GitHub et Discord montrent alors le rapport tel quel. Une suite de trois dans le rapport le couperait.
    let mut texte = format!("{}\n{}", r.titre, parties.join("\n"));
    while texte.contains("```") {
        texte = remplacer(texte, |c, i| Some((tant_que(c, i, |x| x == '`'), "'''".into())).filter(|x| x.0 >= i + 3));
    }
    format!("{histoire}\n\n```text\n{}\n```", texte.trim()).replace('\r', "").replace('\n', "\r\n")
}

/// Le même message dans un fichier, pour l'envoyer à quelqu'un : les accents graves n'y servent à rien.
pub fn fichier(message: &str) -> String {
    let texte: Vec<&str> = message.lines().filter(|l| !l.starts_with("```")).collect();
    format!("\u{feff}{}\r\n", texte.join("\r\n"))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::journal::Message;
    use crate::pc::Rendu;
    fn qui(compte: &str, machine: &str, dossier: &str, profil: &str) -> Qui {
        Qui { compte: compte.into(), machine: machine.into(), dossier: dossier.into(), profil: profil.into() }
    }
    #[test]
    fn rien_de_personnel() {
        crate::langue::forcer(None);
        let q = qui("Marie", "DESKTOP-4KQ2", "D:\\Jeux de Marie\\MODE JEU", "C:\\Users\\Marie");
        for (avant, apres) in [
            ("à <ScriptBlock>, D:\\Jeux de Marie\\MODE JEU\\Application\\Vue.ps1 : ligne 12", "à <ScriptBlock>, [Opti Monor]\\Application\\Vue.ps1 : ligne 12"),
            ("c:\\users\\marie\\AppData\\x.txt et C:/Users/Marie/x", "C:\\Users\\(nom)\\AppData\\x.txt et C:\\Users\\(nom)/x"),
            ("Accès refusé : \"C:\\Users\\Jean Paul\\Desktop\\a.txt\", C:\\\\Users\\\\LEA~1\\\\b", "Accès refusé : \"C:\\Users\\(nom)\\Desktop\\a.txt\", C:\\\\Users\\\\(nom)\\\\b"),
            ("C:\\Users\\Public\\Desktop\\Jeu.lnk C:\\Windows\\System32", "C:\\Users\\Public\\Desktop\\Jeu.lnk C:\\Windows\\System32"),
            ("C:\\Users\\Publicité\\x", "C:\\Users\\(nom)\\x"),
            ("C:\\Users\\Marie\\OneDrive - Banque Machin\\x", "C:\\Users\\(nom)\\OneDrive\\x"),
            ("DESKTOP-4KQ2\\marie : Mariette, MARIE.", "(PC)\\(nom) : Mariette, (nom)."),
            ("a.b+c@mail.example.fr S-1-5-21-1-2-3-1001 0C:1A:2b:3C:4d:5E USB\\VID_046D&PID_C547\\8&2F1A HID#VID_3285&PID_0A75#9&3b&0", "(adresse e-mail) (compte) (adresse) USB\\VID_046D&PID_C547\\(numéro) HID#VID_3285&PID_0A75#(numéro)"),
            ("32.0.21030.2001, 24/12/2026 13:57:05, 2560 × 1440, S-1-5-18", "32.0.21030.2001, 24/12/2026 13:57:05, 2560 × 1440, S-1-5-18"),
            ("", ""),
        ] {
            assert_eq!(cacher(avant, &q), apres);
        }
        assert_eq!(cacher("La TV est lente, C:\\Users\\TV\\x", &qui("TV", "TV", "D:\\Outils", "C:\\Users\\TV")), "La TV est lente, C:\\Users\\(nom)\\x");
    }
    #[test]
    fn erreurs_notees() {
        assert!(erreurs(&[String::new()]).is_empty());
        let x = "\u{feff}22/12/2026 10:00:00\r\nVieille\r\nà A, C:\\Users\\Marie\\a.ps1 : ligne 1\r\nà B\r\n\r\n23/12/2026 11:00:00\r\nSouvent\r\nà C\r\n\r\n24/12/2026 12:00:00\r\nSouvent\r\nà C\r\n\r\n24/12/2026 12:30:00\r\nSans trace\r\n\r\n\r\n";
        let dire = |v: Vec<Erreur>| v.into_iter().map(|e| format!("{} x{} {}", dates::format(e.date, "dd/MM/yyyy HH:mm:ss"), e.fois, e.texte.replace('\n', " | "))).collect::<Vec<_>>().join(" // ");
        assert_eq!(dire(erreurs(&[x.into()])), "24/12/2026 12:30:00 x1 Sans trace // 24/12/2026 12:00:00 x2 Souvent | à C // 22/12/2026 10:00:00 x1 Vieille | à A, C:\\Users\\Marie\\a.ps1 : ligne 1 | à B");
        // Le journal de cette version-ci : une heure universelle devant chaque ligne.
        let v = erreurs(&[x.into(), "1798372800 arrêt imprévu : panne\n  la suite\n1798372801 autre\n".into()]);
        assert_eq!((v[0].texte.as_str(), v[1].texte.as_str(), v.len()), ("autre", "arrêt imprévu : panne\n  la suite", 5));
    }
    struct Faux(Vec<Message>);
    impl Source for Faux {
        fn parcourir(&self, f: &Filtre, _: usize, _: bool, vu: &mut dyn FnMut(Message, &dyn Fn() -> String)) -> Rendu<()> {
            if self.0.is_empty() {
                return Err("aucun événement".into());
            }
            self.0.iter().filter(|m| m.source == f.source).for_each(|m| vu(m.clone(), &String::new));
            Ok(())
        }
    }
    #[test]
    fn notes_par_windows() {
        crate::langue::forcer(None);
        let mut date = 100;
        let mut m = |source: &str, v: &[&str]| {
            date -= 1;
            Message { source: source.into(), date, valeurs: v.iter().map(|s| s.to_string()).collect(), ..Default::default() }
        };
        let v = vec![
            m("Application Error", &["Jeu.exe", "1.0", "x", "jeu.dll", "1.0", "x", "c0000005"]),
            m("Application Error", &["Batteries.exe", "1.10.0.0", "x", "KERNELBASE.dll", "10.0", "x", "e0434352"]),
            m("Application Error", &["explorer.exe", "10.0.1", "x", "TrayCompact.dll", "1.7", "x", "c0000005"]),
            m("Application Hang", &["Opti Monor.exe", "1.10.0.0"]),
            m(".NET Runtime", &["Application : Opti Monor.exe\nFramework Version : v4.0.30319\nException Info: System.IO.IOException\n   at A.B()"]),
            m(".NET Runtime", &["Application : Autre.exe\nException Info: System.Exception"]),
            m(".NET Runtime", &["Anwendung: Batteries.exe\r\nFrameworkversion: v4.0.30319"]),
        ];
        let lus: Vec<String> = plantages(&Faux(v)).into_iter().map(|x| x.1.replace('\n', " | ")).collect();
        assert_eq!(lus, [
            "Batteries.exe 1.10.0.0 s'est arrêté : KERNELBASE.dll 10.0, code e0434352", "explorer.exe 10.0.1 s'est arrêté : TrayCompact.dll 1.7, code c0000005", "Opti Monor.exe 1.10.0.0 ne répondait plus",
            "Application : Opti Monor.exe | Framework Version : v4.0.30319 | Exception Info: System.IO.IOException |    at A.B()", "Anwendung: Batteries.exe | Frameworkversion: v4.0.30319",
        ]);
        assert!(plantages(&Faux(vec![])).is_empty());
        plantages(&crate::journal::Windows); // le vrai journal se lit
    }
    #[test]
    fn le_message() {
        crate::langue::forcer(None);
        let r = composer("Opti Monor 1.0, le 27/12/2026 à 14:00".into(), vec![("PC", vec!["Ryzen - à Marie".into()]), ("Opti Monor", vec![]), ("Essai du casque RIG", vec!["ligne``````piège".into()])], &qui("Marie", "x", "x", "x"));
        assert_eq!(r.parties.len(), 2);
        assert_eq!(message(" Je clique sur Souris. ", &r, |n| n == 1).replace("\r\n", " | "), "Je clique sur Souris. |  | ```text | Opti Monor 1.0, le 27/12/2026 à 14:00 |  | [Essai du casque RIG] | ligne'''piège | ```");
        assert!(message("", &r, |_| true).contains("Ryzen - à (nom)") && !message("", &r, |_| true).contains("Marie"));
        assert_eq!(message(" ", &r, |_| false), "(ce que je faisais, et ce qui ne va pas)");
        let f = fichier(&message("Ici", &r, |n| n == 1));
        assert_eq!(f, "\u{feff}Ici\r\n\r\nOpti Monor 1.0, le 27/12/2026 à 14:00\r\n\r\n[Essai du casque RIG]\r\nligne'''piège\r\n");
    }
}
