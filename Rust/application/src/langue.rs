//! Les textes sont écrits en français dans le code, et traduits avec la même table que la 1.11.3 (`Application\Langues\en.tsv`).
use std::collections::HashMap;
use std::fmt::Display;
use std::path::Path;
use std::sync::RwLock;

#[derive(Default)]
struct Table {
    textes: HashMap<String, String>,
    /// Les textes qui changent selon leur place : place, puis français.
    places: HashMap<(String, String), String>,
}
static TABLE: RwLock<Option<Table>> = RwLock::new(None);

/// Les quelques textes que la 1.11.3 n'avait pas.
const NOUVEAUX: &[(&str, &str)] = &[
    ("Un petit logo par appareil dans la barre des tâches, avec son pourcentage. Ils restent même quand Opti Monor est fermé.", "A small icon per device in the taskbar, with its percentage. They stay even when Opti Monor is closed."),
    ("Place des logos", "Battery icon position"),
    ("Sur chaque écran : au début de la barre des tâches, à côté du logo Windows, ou à côté de l'horloge.", "On each screen: at the start of the taskbar, next to the Windows logo, or next to the clock."),
    ("Déplacer les logos", "Move the battery icons"),
    ("Un curseur par écran pour les écarter du bord, du logo Windows ou de l'horloge.", "One slider per screen to move them away from the edge, the Windows logo or the clock."),
    ("Début de la barre", "Start of the bar"),
    ("Logo Windows", "Windows logo"),
    ("Horloge", "Clock"),
    ("Place sur %1", "Position on %1"),
    ("Tout au début, dans la place vide.", "At the very start, in the empty space."),
    ("Juste à gauche du logo Windows. Ils le suivent quand il bouge, à chaque application ouverte ou fermée.", "Just left of the Windows logo. They follow it when it moves, each time an app opens or closes."),
    ("Ton logo Windows est au bord de l'écran : ils se mettent juste après ta dernière application, et la suivent.", "Your Windows logo is at the edge of the screen: they go right after your last app, and follow it."),
    ("Juste à gauche de l'horloge. Avec beaucoup de fenêtres ouvertes, ils cachent un bout du dernier bouton.", "Just left of the clock. With many windows open, they hide part of the last button."),
    ("Déplacer les logos sur %1", "Move the battery icons on %1"),
    ("Vers la droite, depuis le début de la barre. Ils s'arrêtent avant les boutons.", "To the right, from the start of the bar. They stop before the buttons."),
    ("Vers la gauche, depuis le logo Windows.", "To the left, from the Windows logo."),
    ("Vers la droite, depuis ta dernière application.", "To the right, from your last app."),
    ("Vers la gauche, depuis l'horloge. Ils s'arrêtent avant les boutons.", "To the left, from the clock. They stop before the buttons."),
    ("Sur %1 : logos au début de la barre des tâches.", "On %1: battery icons at the start of the taskbar."),
    ("Sur %1 : logos à côté du logo Windows. Ils le suivent quand il bouge.", "On %1: battery icons next to the Windows logo. They follow it when it moves."),
    ("Sur %1 : logos à côté de l'horloge.", "On %1: battery icons next to the clock."),
    ("La barre des tâches est cachée sur cet écran, ses logos aussi. Pour la remettre : onglet Barre des tâches.", "The taskbar is hidden on this screen, and so are its icons. To bring it back: Taskbar tab."),
    ("Ouvrir Barre des tâches", "Open Taskbar"),
    ("Barre des tâches affichée sur %1.", "Taskbar shown on %1."),
    ("Barre des tâches cachée sur %1. Les fenêtres agrandies prennent sa place.", "Taskbar hidden on %1. Maximized windows take its place."),
    ("La barre des tâches n'a pas pu être changée : %1", "The taskbar could not be changed: %1"),
    ("barre des tâches cachée", "hidden taskbar"),
    ("Sur %1 : logos déplacés de %2 pixels.", "On %1: battery icons moved by %2 pixels."),
    (" (ton PC utilise « %1 »)", " (your PC uses \"%1\")"),
    ("Verre", "Glass"),
    ("Teinté", "Tinted"),
    ("Clair ", "Clear "),
    ("Fond", "Background"),
    ("Aube", "Dawn"),
    ("Braise", "Ember"),
    ("Nuit", "Night"),
    ("Aurore", "Aurora"),
    ("Soie", "Silk"),
    ("Horizon", "Horizon"),
    ("Ambre", "Amber"),
    ("Or", "Gold"),
    ("Cramoisi", "Crimson"),
    ("Rubis", "Ruby"),
    ("Rose", "Rose"),
    ("Rêve", "Dream"),
    ("Sorbet", "Sorbet"),
    ("Élan", "Sweep"),
    ("Ultraviolet", "Ultraviolet"),
    ("Cosmos", "Cosmos"),
    ("Cobalt", "Cobalt"),
    ("Givre", "Frost"),
    ("Vague", "Wave"),
    ("Glacier", "Glacier"),
    ("Rivière", "River"),
    ("Éclipse", "Eclipse"),
    ("Néon", "Neon"),
    ("Lune", "Moon"),
    ("Satin", "Satin"),
    ("Ton fond d'écran", "Your wallpaper"),
    ("Apparence : thème, fond, verre", "Appearance: theme, background, glass"),
    ("Le verre fonce tout seul quand il le faut pour rester lisible.", "The glass darkens by itself when needed to stay readable."),
    ("La version 1.11.3 est ouverte. Ferme-la d'abord : sinon elle remettrait ses propres choix.", "Version 1.11.3 is open. Close it first: otherwise it would put its own choices back."),
    ("Je ne trouve pas le dossier d'Opti Monor à côté de cette version.", "I cannot find the Opti Monor folder next to this version."),
    ("Dossier introuvable", "Folder not found"),
    ("Extrais tout le ZIP, puis ouvre OptiMonorRust.exe dans le dossier extrait : il a besoin du dossier « Application » à côté de lui.", "Extract the whole ZIP, then open OptiMonorRust.exe in the extracted folder: it needs the \"Application\" folder next to it."),
    ("Comme avant, sauf peut-être ce qui n'est pas branché (%1). Si tu avais désactivé un appareil ici, rebranche-le et recommence avant d'effacer le dossier.", "Back to how it was, except maybe what is not plugged in (%1). If you had disabled a device here, plug it back in and start again before deleting the folder."),
    ("Ce choix n'a pas pu être gardé : %1", "This choice could not be saved: %1"),
    ("Impossible d'ouvrir %1 : %2", "Could not open %1: %2"),
    ("Ce profil n'existe plus.", "This profile no longer exists."),
    ("Windows n'a pas répondu.", "Windows did not answer."),
    ("%1 dans « %2 »", "%1 in \"%2\""),
    ("Rust %1", "Rust %1"),
    ("Gardé", "Kept"),
    ("Rien n'est encore fait.", "Nothing is done yet."),
    ("Profil « %1 » : tout est déjà en place.", "Profile \"%1\": everything is already in place."),
    ("Il s'appliquera quand tu passeras en mode %1. Rien par rapport à maintenant.", "It will be applied when you switch to %1 mode. Nothing changes compared to now."),
    ("Valeur d'alimentation inconnue.", "Unknown power value."),
    ("%1 est fermé, mais tout n'a pas pu être remis comme avant.", "%1 is closed, but not everything could be put back as before."),
    ("%1/%2 à %3", "%2-%1 at %3"),
    ("Vérifié le %1", "Checked on %1"),
    ("Ouvre Opti Monor par un double-clic normal, pas en tant qu'administrateur. Rien n'a été changé.", "Open Opti Monor with a normal double-click, not as administrator. Nothing was changed."),
    ("l'état d'origine n'a pas pu être noté : %1", "the original state could not be saved: %1"),
    ("%1 et %2", "%1 and %2"),
    ("Le Mode Jeu ne s'est pas activé.", "Gaming mode was not turned on."),
    ("Enregistré dans « %1 ».", "Saved in \"%1\"."),
    ("Enregistré dans « %1 » : s'appliquera en passant en mode %2.", "Saved in \"%1\": it will be applied when switching to %2 mode."),
    ("Pour le mode %1.", "For %1 mode."),
    ("Profil « %1 » ajouté et choisi : clique sur « Appliquer maintenant » pour l'utiliser.", "Profile \"%1\" added and chosen: click \"Apply now\" to use it."),
    ("Profil « %1 » ajouté et choisi : il s'appliquera en passant en mode %2.", "Profile \"%1\" added and chosen: it will be applied when switching to %2 mode."),
    ("%1 (choisi)", "%1 (chosen)"),
    ("Programmes (*.exe)", "Programs (*.exe)"),
    ("Ce que le profil retient, avant et après.", "What the profile remembers, before and after."),
    ("Continuer", "Continue"),
    ("la restauration de Windows", "Windows System Restore"),
];

pub fn charger(dossier: &Path) {
    let voulue = std::fs::read_to_string(dossier.join("Application\\Donnees\\langue.txt")).unwrap_or_default().trim().trim_start_matches('\u{feff}').to_lowercase();
    let code = if voulue == "fr" || voulue == "en" { voulue } else { windows() };
    let table = (code != "fr").then(|| std::fs::read_to_string(crate::donnees::Dossier(dossier.into()).catalogue(&format!("Langues\\{code}.tsv"))).ok()).flatten().map(|t| lire_table(&t));
    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = table;
}
/// L'installateur, avant qu'un dossier existe : la table vient du paquet.
pub fn charger_sans_dossier(table: &str) {
    *TABLE.write().unwrap_or_else(|e| e.into_inner()) = (windows() != "fr").then(|| lire_table(table));
}
fn windows() -> String {
    let l = unsafe { windows::Win32::Globalization::GetUserDefaultUILanguage() };
    if l & 0x3ff == 0x0c { "fr" } else { "en" }.into()
}
fn lire_table(t: &str) -> Table {
    let mut r = Table::default();
    for l in t.trim_start_matches('\u{feff}').lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c.len() < 2 || c[0].is_empty() || c[1].is_empty() {
            continue;
        }
        let (fr, autre) = (c[0].replace('⏎', "\n"), c[1].replace('⏎', "\n"));
        match c.get(2).map(|p| p.trim()).filter(|p| !p.is_empty()) {
            None => {
                r.textes.insert(fr, autre);
            }
            Some(places) => places.split(',').for_each(|p| {
                r.places.insert((p.trim().into(), fr.clone()), autre.clone());
            }),
        }
    }
    for (fr, en) in NOUVEAUX.iter().chain(crate::manettes::TEXTES).chain(crate::sans_ghub::TEXTES).chain(crate::sans_recherche::TEXTES).chain(crate::chercheur::TEXTES).chain(crate::chercheur::index::TEXTES).chain(crate::disque::TEXTES).chain(crate::diagnostic::TEXTES).chain(crate::visual::TEXTES).chain(crate::archives::TEXTES).chain(crate::fichiers::TEXTES).chain(crate::compagnons::TEXTES).chain(crate::poser::TEXTES).chain(crate::ouverture::TEXTES).chain(crate::connues::TEXTES).chain(crate::eteints::TEXTES).chain(crate::onglets::TEXTES.iter().copied().flatten()) {
        r.textes.insert(fr.to_string(), en.to_string());
    }
    r
}

pub fn anglais() -> bool {
    TABLE.read().is_ok_and(|t| t.is_some())
}

impl Table {
    fn trouver(&self, place: &str, fr: &str) -> Option<&String> {
        let en = |p: &str| self.places.get(&(p.to_string(), fr.to_string()));
        en(place).or_else(|| self.textes.get(fr)).or_else(|| en("xaml")).or_else(|| self.places.iter().find(|(k, _)| k.1 == fr).map(|x| x.1))
    }
}
/// Un texte entier.
pub fn t(fr: &str) -> String {
    tp("xaml", fr)
}
/// Un texte entier qui dépend de sa place.
pub fn tp(place: &str, fr: &str) -> String {
    match &*TABLE.read().unwrap_or_else(|e| e.into_inner()) {
        None => fr.into(),
        Some(table) => table.trouver(place, fr).cloned().unwrap_or_else(|| {
            #[cfg(any(test, feature = "scenario"))]
            MANQUANTS.lock().unwrap().insert(fr.to_string());
            fr.into()
        }),
    }
}
/// Un texte à trous : %1, %2...
pub fn tf(fr: &str, trous: &[&dyn Display]) -> String {
    remplir(&t(fr), &trous.iter().map(|x| x.to_string()).collect::<Vec<_>>())
}
/// Un texte avec une date : « Dernier point : le {0:dd/MM/yyyy à HH:mm}. », à l'heure d'ici. `quand` : en secondes depuis 1970.
pub fn td(fr: &str, quand: i64) -> String {
    dater(&t(fr), &crate::donnees::heure_ici(quand))
}
/// `d` : an, mois, jour, heure, minute, seconde.
fn dater(modele: &str, d: &[u16; 6]) -> String {
    let mut r = String::new();
    let mut reste = modele;
    while let Some((avant, x)) = reste.split_once("{0:") {
        let (forme, apres) = x.split_once('}').unwrap_or((x, ""));
        let forme = forme.replace("yyyy", &format!("{:04}", d[0])).replace("MM", &format!("{:02}", d[1])).replace("dd", &format!("{:02}", d[2]));
        r += avant;
        r += &forme.replace("HH", &format!("{:02}", d[3])).replace("mm", &format!("{:02}", d[4])).replace("ss", &format!("{:02}", d[5]));
        reste = apres;
    }
    r + reste
}
fn remplir(modele: &str, trous: &[String]) -> String {
    let mut r = String::with_capacity(modele.len() + 16);
    let mut c = modele.chars().peekable();
    while let Some(x) = c.next() {
        match c.peek().and_then(|n| n.to_digit(10)).filter(|_| x == '%') {
            Some(n) if n >= 1 && (n as usize) <= trous.len() => {
                c.next();
                r.push_str(&trous[n as usize - 1]);
            }
            _ => r.push(x),
        }
    }
    r
}

/// Un texte écrit en français par un autre programme d'Opti Monor (« Manette DualSense Edge ») : entier, sinon par son modèle à trous.
pub fn lire(texte: &str) -> String {
    let garde = TABLE.read().unwrap_or_else(|e| e.into_inner());
    let Some(table) = &*garde else { return texte.into() };
    if let Some(x) = table.trouver("lu", texte) {
        return x.clone();
    }
    let mieux = table.textes.iter().filter(|(fr, _)| fr.contains('%') && fr.len() < texte.len() + 8).filter_map(|(fr, en)| {
        let lettres = fr.chars().filter(|c| c.is_alphabetic()).count();
        if lettres < 6 {
            return None;
        }
        accorder(fr, texte).map(|v| (lettres, en, v))
    });
    match mieux.max_by_key(|m| m.0) {
        Some((_, en, v)) => remplir(en, &v),
        None => texte.into(),
    }
}
/// Les morceaux du texte qui tombent dans les trous du modèle.
fn accorder(modele: &str, texte: &str) -> Option<Vec<String>> {
    let mut morceaux = vec![];
    let mut reste = modele;
    let mut numeros = vec![];
    while let Some(i) = reste.find('%') {
        let n = reste[i + 1..].chars().next()?.to_digit(10)? as usize;
        morceaux.push(&reste[..i]);
        numeros.push(n);
        reste = &reste[i + 2..];
    }
    morceaux.push(reste);
    let mut v = vec![String::new(); *numeros.iter().max()?];
    let mut ici = texte.strip_prefix(morceaux[0])?;
    for (i, n) in numeros.iter().enumerate() {
        let suite = morceaux[i + 1];
        let fin = if i + 1 == numeros.len() { ici.ends_with(suite).then(|| ici.len() - suite.len())? } else { ici.find(suite)? };
        *v.get_mut(n.checked_sub(1)?)? = ici[..fin].to_string();
        ici = &ici[fin + suite.len()..];
    }
    Some(v)
}

#[cfg(any(test, feature = "scenario"))]
pub static MANQUANTS: std::sync::Mutex<std::collections::BTreeSet<String>> = std::sync::Mutex::new(std::collections::BTreeSet::new());

/// Pour les tests : la vraie table, ou rien pour le français.
#[cfg(test)]
pub fn forcer(tsv: Option<&str>) {
    *TABLE.write().unwrap() = tsv.map(lire_table);
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn trous_et_modeles() {
        assert_eq!(remplir("%2 et %1, 5 %", &["a".into(), "b".into()]), "b et a, 5 %");
        assert_eq!(accorder("Manette %1", "Manette DualSense Edge"), Some(vec!["DualSense Edge".into()]));
        assert_eq!(accorder("Encore %1 h environ.", "Encore 12 h environ."), Some(vec!["12".into()]));
        assert_eq!(accorder("Encore %1 h environ.", "Encore 12 min."), None);
        let t = lire_table("\u{feff}Jeu\tGaming\txaml,lu\nOui⏎non\tYes⏎no\nvide\t\n");
        assert_eq!(t.trouver("ailleurs", "Jeu").unwrap(), "Gaming");
        assert_eq!(t.trouver("", "Oui\nnon").unwrap(), "Yes\nno");
        assert!(t.trouver("", "vide").is_none());
        assert_eq!(dater("Vu le {0:dd/MM/yyyy à HH:mm}, {0:yyyy}.", &[2026, 12, 7, 9, 5, 0]), "Vu le 07/12/2026 à 09:05, 2026.");
    }
}
