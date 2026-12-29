//! Onglet Fichiers : ce qui remplit un disque, dossier par dossier, et la recherche d'un fichier par son nom. Rien n'est effacé d'ici : « Montrer » ouvre le dossier dans Windows. La lecture elle-même est dans `fichiers.rs`.
use super::*;
use crate::disque::Lecteur;
use crate::donnees::{effet, mot};
use crate::fichiers::chercher::{self, Genre as Sorte};
use crate::fichiers::{self, Arbre, Objet};
use crate::{archives, dates, pc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const TEXTES: &[(&str, &str)] = &[
    ("Fichiers", "Files"),
    ("Retrouve un fichier par son nom, ou regarde ce qui prend de la place sur tes disques. Rien n'est effacé d'ici : « Montrer » ouvre le dossier dans Windows, et c'est toi qui décides.", "Find a file by its name, or see what takes up space on your drives. Nothing is deleted from here: \"Show\" opens the folder in Windows, and you decide."),
    ("Chercher un fichier ou un dossier", "Search for a file or a folder"),
    ("%1 trouvés parmi %2 fichiers.", "%1 found among %2 files."),
    ("1 trouvé parmi %1 fichiers.", "1 found among %1 files."),
    ("Rien trouvé parmi %1 fichiers.", "Nothing found among %1 files."),
    ("Voici les %1 plus proches de ce que tu as écrit.", "Here are the %1 closest to what you typed."),
    ("Genre", "Type"),
    ("Dossiers", "Folders"),
    ("Images", "Pictures"),
    ("Vidéos", "Videos"),
    ("Tout", "Everything"),
    ("Documents", "Documents"),
    ("Programmes", "Programs"),
    ("Archives", "Archives"),
    ("Rechercher un fichier", "Search for a file"),
    ("Chercher « %1 » dans tes fichiers", "Search for \"%1\" in your files"),
    ("Sur tous tes disques, par son nom.", "On all your drives, by name."),
    ("Par son nom, sur tous tes disques. Les résultats arrivent pendant que tu écris.", "By name, on all your drives. Results appear while you type."),
    ("Tes disques", "Your drives"),
    ("%1 utilisés, %2 libres.", "%1 used, %2 free."),
    ("Regarder", "Look inside"),
    ("Regarder %1", "Look inside %1"),
    ("Lecture du disque %1 : %2 fichiers vus...", "Reading drive %1: %2 files seen..."),
    ("Windows le garde fermé.", "Windows keeps it closed."),
    ("Ce disque ne peut pas être lu.", "This drive cannot be read."),
    ("Remonter", "Go up"),
    ("Relire", "Read again"),
    ("%1, %2 fichiers.", "%1, %2 files."),
    ("%1, %2 fichiers. Lu à %3.", "%1, %2 files. Read at %3."),
    ("%1 fichiers", "%1 files"),
    ("1 fichier", "1 file"),
    ("Vide", "Empty"),
    ("Modifié le %1", "Modified on %1"),
    ("Montrer", "Show"),
    ("Montrer %1", "Show %1"),
    ("Le reste (%1)", "Everything else (%1)"),
    ("Tout ce qui est plus petit.", "Everything smaller."),
    ("Ce que Windows garde fermé", "What Windows keeps closed"),
    ("Les points de restauration et quelques dossiers protégés : Windows ne les laisse pas lire sans autorisation.", "Restore points and a few protected folders: Windows does not let them be read without permission."),
    ("Les plus gros fichiers ici", "The largest files here"),
    ("Ce dossier est vide.", "This folder is empty."),
    ("Windows lui-même. À ne pas vider à la main : l'onglet Nettoyage retire ce qui peut l'être.", "Windows itself. Do not empty it by hand: the Cleanup tab removes what can be removed."),
    ("Tes logiciels et tes jeux. Pour en retirer un, désinstalle-le : effacer son dossier laisserait des restes.", "Your programs and games. To remove one, uninstall it: deleting its folder would leave pieces behind."),
    ("Les dossiers de chaque compte : bureau, documents, téléchargements, et les réglages des logiciels.", "The folders of each account: desktop, documents, downloads, and program settings."),
    ("Les données que les logiciels partagent entre les comptes.", "The data that programs share between accounts."),
    ("La corbeille. Elle se vide dans l'onglet Nettoyage.", "The Recycle Bin. It can be emptied in the Cleanup tab."),
    ("La mémoire de secours de Windows. À laisser : Windows s'en sert quand la mémoire est pleine.", "The backup memory of Windows. Leave it: Windows uses it when memory is full."),
    ("La copie de la mémoire pour la veille prolongée et le démarrage rapide.", "The copy of memory used by hibernation and fast startup."),
    ("Les points de restauration et les copies de sauvegarde de Windows.", "The restore points and backup copies of Windows."),
    ("L'ancienne version de Windows. Elle se retire dans l'onglet Nettoyage.", "The previous version of Windows. It can be removed in the Cleanup tab."),
    ("Les pièces de Windows. À ne jamais vider à la main.", "The parts of Windows. Never empty it by hand."),
    ("Les réglages, les caches et les données de tes logiciels.", "The settings, caches and data of your programs."),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];
const ICI: Page = Page::Fichiers;
const CHAMP: &str = "fichier";
const LIGNES: usize = 40;
const TROUVES: usize = 60;
/// Après ce temps, une nouvelle recherche relit les disques : entre-temps, des fichiers sont arrivés et d'autres sont partis.
const VIEUX: i64 = 300;
/// Loin de l'onglet depuis ce nombre de secondes, la mémoire est rendue.
const OUBLI: u32 = 180;

/// Ce que montre la page, préparé d'avance.
struct Endroit {
    numero: u32,
    ici: Objet,
    dedans: Vec<Objet>,
    reste: (usize, u64),
    gros: Vec<Objet>,
}
impl Endroit {
    fn lire(a: &Arbre, numero: u32) -> Endroit {
        let (dedans, n, taille) = a.dedans(numero, LIGNES);
        Endroit { numero, ici: a.dossier(numero), dedans, reste: (n, taille), gros: a.plus_gros(numero, 20) }
    }
}
/// Ce que la recherche a donné.
struct Trouves {
    objets: Vec<Objet>,
    total: usize,
    /// Parmi combien de fichiers.
    parmi: u64,
}
#[derive(Default)]
pub struct Ici {
    disques: Vec<Lecteur>,
    /// Le disque en cours de lecture, et combien de fichiers sont vus.
    lecture: Option<(String, u64, Arc<AtomicBool>)>,
    /// Ceux qui attendent leur tour : un seul à la fois, chacun prend déjà tout ce que le PC peut donner.
    file: Vec<String>,
    /// Les disques déjà lus.
    arbres: Vec<Arc<Arbre>>,
    /// Le disque montré, dès qu'il est lu, et l'endroit où retourner.
    voulu: Option<(String, String)>,
    endroit: Option<Endroit>,
    sorte: Sorte,
    trouves: Option<Trouves>,
    /// Chaque recherche a son numéro : une ancienne qui finit après une nouvelle ne compte pas.
    numero: u32,
    rate: String,
    loin: u32,
    /// Oubliée pendant que la fenêtre était réduite : relue au retour, au même endroit.
    a_reprendre: bool,
    archives: archives::Ici,
}
/// Un nombre lisible : « 1 127 251 ».
fn nombre(n: u64) -> String {
    let s = n.to_string();
    let mut r = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            r.push(if crate::langue::anglais() { ',' } else { '\u{202f}' });
        }
        r.push(c);
    }
    r
}
/// Ce que c'est, pour les dossiers que tout le monde rencontre.
fn quoi(chemin: &str) -> &'static str {
    let c = chemin.to_lowercase();
    // « c:\windows » → « windows » : la lettre du disque ne compte pas.
    let bas = c.get(3..).unwrap_or_default();
    match bas {
        "windows" => "Windows lui-même. À ne pas vider à la main : l'onglet Nettoyage retire ce qui peut l'être.",
        "windows\\winsxs" | "windows\\system32" | "windows\\installer" => "Les pièces de Windows. À ne jamais vider à la main.",
        "windows.old" => "L'ancienne version de Windows. Elle se retire dans l'onglet Nettoyage.",
        "program files" | "program files (x86)" => "Tes logiciels et tes jeux. Pour en retirer un, désinstalle-le : effacer son dossier laisserait des restes.",
        "users" => "Les dossiers de chaque compte : bureau, documents, téléchargements, et les réglages des logiciels.",
        "programdata" => "Les données que les logiciels partagent entre les comptes.",
        "$recycle.bin" => "La corbeille. Elle se vide dans l'onglet Nettoyage.",
        "pagefile.sys" | "swapfile.sys" => "La mémoire de secours de Windows. À laisser : Windows s'en sert quand la mémoire est pleine.",
        "hiberfil.sys" => "La copie de la mémoire pour la veille prolongée et le démarrage rapide.",
        "system volume information" => "Les points de restauration et les copies de sauvegarde de Windows.",
        _ if bas.starts_with("users\\") && bas.matches('\\').count() == 2 && bas.ends_with("\\appdata") => "Les réglages, les caches et les données de tes logiciels.",
        _ => "",
    }
}
/// « Vidéo », « Image »... pour l'icône seulement.
fn signe(o: &Objet) -> char {
    if o.dossier.is_some() {
        return '\u{E8B7}';
    }
    match o.nom.rsplit('.').next().unwrap_or_default().to_lowercase().as_str() {
        "mp4" | "mkv" | "avi" | "mov" | "webm" | "wmv" | "m4v" | "ts" => '\u{E714}',
        "mp3" | "flac" | "wav" | "m4a" | "ogg" | "aac" => '\u{E8D6}',
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "heic" | "raw" | "dng" | "psd" => '\u{E91B}',
        "zip" | "rar" | "7z" | "iso" | "cab" | "gz" => '\u{F012}',
        "exe" | "msi" | "msix" => '\u{E756}',
        _ => '\u{E7C3}',
    }
}
fn montrer(o: &str, nom: &str) -> B {
    B::simple(t("Montrer"), Action::faire(ICI, "voir montrer", o)).nom(tf("Montrer %1", &[&nom]))
}
impl Ici {
    fn nom_disque(d: &Lecteur) -> String {
        let lettre = d.racine.trim_end_matches('\\');
        if d.windows { tf("%1 (Windows)", &[&lettre]) } else if d.nom.is_empty() { lettre.into() } else { format!("{lettre} {}", d.nom) }
    }
    /// Met ces disques dans la file, et commence si rien n'est en route.
    fn lire(&mut self, v: Vec<String>, c: &mut Ctx) {
        for r in v {
            if !self.file.contains(&r) && self.lecture.as_ref().is_none_or(|x| x.0 != r) {
                self.file.push(r);
            }
        }
        self.suivant(c);
    }
    fn suivant(&mut self, c: &mut Ctx) {
        if self.lecture.is_some() || self.file.is_empty() {
            return;
        }
        let racine = self.file.remove(0);
        let arret = Arc::new(AtomicBool::new(false));
        self.lecture = Some((racine.clone(), 0, arret.clone()));
        c.faire_suivi("lu", move |s| {
            let suivre = (s.clone(), racine.clone());
            fichiers::parcourir(&racine, &arret, &|n| suivre.0.dire((suivre.1.clone(), n))).map(Arc::new)
        });
    }
    /// Tout ce qui est en route s'arrête, et la mémoire est rendue.
    fn oublier(&mut self) {
        if let Some(x) = self.lecture.take() {
            x.2.store(true, Ordering::Relaxed);
        }
        *self = Ici { disques: std::mem::take(&mut self.disques), sorte: self.sorte, numero: self.numero + 1, ..Default::default() };
    }
    /// Pareil, en retenant où la personne en était.
    fn ranger(&mut self) {
        let ou = self.voulu.take().map(|(racine, chemin)| (racine, self.endroit.as_ref().map_or(chemin, |x| x.ici.chemin.clone())));
        self.oublier();
        (self.voulu, self.a_reprendre) = (ou, true);
    }
    fn arbre(&self) -> Option<&Arc<Arbre>> {
        let racine = &self.voulu.as_ref()?.0;
        self.arbres.iter().find(|a| a.racine == *racine)
    }
    /// Cherche dans ce qui est déjà lu, et lit le reste.
    fn chercher(&mut self, c: &mut Ctx) {
        let mots = chercher::mots(c.e.champ(CHAMP));
        self.numero += 1;
        if mots.is_empty() {
            self.trouves = None;
            return;
        }
        let maintenant = dates::ici();
        let a_lire: Vec<String> = self.disques.iter().map(|d| d.racine.clone()).filter(|r| self.arbres.iter().find(|a| a.racine == *r).is_none_or(|a| maintenant - a.date > VIEUX)).collect();
        self.lire(a_lire, c);
        let (n, sorte, arbres) = (self.numero, self.sorte, self.arbres.clone());
        c.faire("trouves", move || {
            let (mut v, mut total) = (vec![], 0);
            for a in &arbres {
                let (x, t) = a.chercher(&mots, sorte, TROUVES);
                v.extend(x);
                total += t;
            }
            v.sort_by_key(|x| (x.0, std::cmp::Reverse(x.1.date)));
            v.truncate(TROUVES);
            (n, Trouves { objets: v.into_iter().map(|x| x.1).collect(), total, parmi: arbres.iter().map(|a| a.compte().1 as u64).sum() })
        });
    }
    /// La liste qui vient de changer commence en haut de la page.
    fn en_haut(&self, c: &mut Ctx) {
        if let Some(x) = &self.endroit {
            c.amener(tf("Montrer %1", &[&x.ici.nom]));
        }
    }
    fn aller(&mut self, numero: u32, c: &mut Ctx) {
        if let Some(a) = self.arbre().cloned() {
            c.faire("endroit", move || Endroit::lire(&a, numero));
        }
    }
    fn dire_lecture(&self) -> Option<Bloc> {
        self.lecture.as_ref().map(|(racine, n, _)| Bloc::Texte(tf("Lecture du disque %1 : %2 fichiers vus...", &[&racine.trim_end_matches(['\\', ':']), &nombre(*n)]), Ton::Texte))
    }
    fn partie_trouves(&self) -> Partie {
        let mut blocs = vec![Bloc::Piste(t("Genre"), Sorte::TOUS.iter().enumerate().map(|(i, (s, nom))| Choix::nouveau(t(nom), *s == self.sorte, Action::faire(ICI, "voir genre", i))).collect())];
        blocs.extend(self.dire_lecture());
        if let Some(x) = &self.trouves {
            let (total, parmi) = (nombre(x.total as u64), nombre(x.parmi));
            let mut phrase = match x.total {
                // Pas encore lu : rien à dire, la lecture en cours est écrite au-dessus.
                0 if x.parmi == 0 => String::new(),
                0 => tf("Rien trouvé parmi %1 fichiers.", &[&parmi]),
                1 => tf("1 trouvé parmi %1 fichiers.", &[&parmi]),
                _ => tf("%1 trouvés parmi %2 fichiers.", &[&total, &parmi]),
            };
            if x.total > x.objets.len() {
                phrase += " ";
                phrase += &tf("Voici les %1 plus proches de ce que tu as écrit.", &[&x.objets.len()]);
            }
            if !phrase.is_empty() {
                blocs.push(Bloc::Texte(phrase, Ton::Discret));
            }
            let ligne = |o: &Objet| {
                let ou = o.chemin.strip_suffix(o.nom.as_str()).unwrap_or(&o.chemin).trim_end_matches('\\');
                let l = Ligne::nouvelle(o.nom.clone(), ou).signe(signe(o), if o.dossier.is_some() { Ton::Accent } else { Ton::Discret });
                let l = l.note(format!("{}, {}", pc::taille(o.taille.max(1024)), dates::format(o.date, &t("dd/MM/yyyy"))), Ton::Discret);
                l.bouton(B::simple(t("Ouvrir"), Action::faire(ICI, "voir ouvrir", o.chemin.as_str())).nom(tf("Ouvrir %1", &[&o.nom]))).bouton(montrer(&o.chemin, &o.nom))
            };
            blocs.push(Bloc::Lignes(x.objets.iter().map(ligne).collect()));
        }
        Partie::nouvelle("", blocs)
    }
    fn partie_disques(&self) -> Partie {
        let ligne = |d: &Lecteur| {
            let nom = Self::nom_disque(d);
            let pris = d.total.saturating_sub(d.libre);
            let part = pris as f32 / d.total.max(1) as f32;
            let l = Ligne::nouvelle(nom.clone(), tf("%1 utilisés, %2 libres.", &[&pc::taille(pris), &pc::taille(d.libre)])).signe('\u{EDA2}', Ton::Discret);
            let l = l.droite(Droite::Jauge(part, if part > 0.95 { Ton::Grave } else if part > 0.88 { Ton::Alerte } else { Ton::Accent }));
            l.bouton(B::simple(t("Regarder"), Action::faire(ICI, "voir disque", d.racine.as_str())).nom(tf("Regarder %1", &[&nom])))
        };
        Partie::lignes(t("Tes disques"), self.disques.iter().map(ligne).collect())
    }
    fn partie_endroit(&self, a: &Arbre, x: &Endroit) -> Vec<Partie> {
        let total = x.ici.taille.max(1);
        let ligne = |o: &Objet| {
            let detail = match o.dossier {
                _ if !quoi(&o.chemin).is_empty() => t(quoi(&o.chemin)),
                _ if o.ferme => t("Windows le garde fermé."),
                Some((_, 0)) => t("Vide"),
                Some((_, 1)) => t("1 fichier"),
                Some((_, n)) => tf("%1 fichiers", &[&nombre(n as u64)]),
                None => tf("Modifié le %1", &[&dates::format(o.date, &t("dd/MM/yyyy"))]),
            };
            let l = Ligne::nouvelle(o.nom.clone(), detail).signe(signe(o), if o.dossier.is_some() { Ton::Accent } else { Ton::Discret });
            let l = l.droite(Droite::Part(o.taille as f32 / total as f32, Ton::Accent, pc::taille(o.taille)));
            match o.dossier {
                Some((n, _)) => Ligne { action: Some(Action::faire(ICI, "voir aller", n)), ..l },
                None => Ligne { action: Some(Action::faire(ICI, "voir montrer", o.chemin.as_str())), ..l },
            }
        };
        let mut lignes: Vec<Ligne> = x.dedans.iter().map(ligne).collect();
        let etat = |l: Ligne, n: u64| l.droite(Droite::Part(n as f32 / total as f32, Ton::Discret, pc::taille(n)));
        if x.reste.0 > 0 {
            lignes.push(etat(Ligne::nouvelle(tf("Le reste (%1)", &[&nombre(x.reste.0 as u64)]), t("Tout ce qui est plus petit.")).signe('\u{E712}', Ton::Discret), x.reste.1));
        }
        // Tout en haut du disque : la différence avec ce que Windows dit utilisé.
        if let Some(d) = self.disques.iter().find(|d| x.numero == 0 && d.racine == a.racine) {
            let cache = d.total.saturating_sub(d.libre).saturating_sub(x.ici.taille);
            if a.fermes() > 0 && cache > 1 << 30 {
                lignes.push(etat(Ligne::nouvelle(t("Ce que Windows garde fermé"), t("Les points de restauration et quelques dossiers protégés : Windows ne les laisse pas lire sans autorisation.")).signe('\u{E72E}', Ton::Discret), cache));
            }
        }
        let n = nombre(x.ici.dossier.map_or(0, |d| d.1) as u64);
        let heure = dates::format(a.date, "HH:mm");
        let mut tete = vec![];
        if x.numero != 0 {
            tete.push(B::simple(t("Remonter"), Action::faire(ICI, "voir aller", a.parent(x.numero))).icone('\u{E74A}'));
        }
        tete.push(montrer(&x.ici.chemin, &x.ici.nom));
        tete.push(B::simple(t("Relire"), Action::faire(ICI, "voir relire", Value::Null)).icone('\u{E72C}').si(self.lecture.is_none()));
        let vide = lignes.is_empty();
        let mut v = vec![Partie::nouvelle(x.ici.chemin.clone(), if vide { vec![Bloc::Texte(t("Ce dossier est vide."), Ton::Discret)] } else { vec![Bloc::Lignes(lignes)] }).texte(tf("%1, %2 fichiers. Lu à %3.", &[&pc::taille(x.ici.taille), &n, &heure])).tete(tete)];
        if x.gros.len() > 1 {
            let gros = |o: &Objet| {
                let ou = o.chemin.strip_suffix(o.nom.as_str()).unwrap_or(&o.chemin).trim_end_matches('\\');
                Ligne::nouvelle(o.nom.clone(), ou).signe(signe(o), Ton::Discret).droite(Droite::Etat(pc::taille(o.taille), Ton::Texte)).bouton(montrer(&o.chemin, &o.nom))
            };
            v.push(Partie::lignes(t("Les plus gros fichiers ici"), x.gros.iter().map(gros).collect()));
        }
        v
    }
}
impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.loin = 0;
        self.archives.lire();
        c.faire("disques", fichiers::lecteurs);
        if std::mem::take(&mut self.a_reprendre) {
            if !c.e.champ(CHAMP).trim().is_empty() {
                self.chercher(c);
            }
            if let Some((racine, _)) = &self.voulu {
                self.lire(vec![racine.clone()], c);
            }
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("Retrouve un fichier par son nom, ou regarde ce qui prend de la place sur tes disques. Rien n'est effacé d'ici : « Montrer » ouvre le dossier dans Windows, et c'est toi qui décides.");
        let ecrit = !e.champ(CHAMP).trim().is_empty();
        let effacer = if ecrit { vec![B::simple(t("Effacer"), Action::faire(ICI, "voir effacer", Value::Null))] } else { vec![] };
        let mut parties = vec![Partie::nouvelle("", vec![Bloc::Champ(CHAMP, t("Chercher un fichier ou un dossier"), 460.0, effacer)])];
        if ecrit {
            parties.push(self.partie_trouves());
            return Contenu { intro, parties, ..Default::default() };
        }
        if !self.disques.is_empty() {
            parties.push(self.partie_disques());
        }
        if let Some(b) = self.dire_lecture() {
            parties.push(Partie::nouvelle("", vec![b]));
        }
        if let (Some(a), Some(x)) = (self.arbre(), &self.endroit) {
            parties.extend(self.partie_endroit(a, x));
        }
        parties.push(self.archives.partie());
        Contenu { intro, alerte: self.rate.clone(), parties, ..Default::default() }
    }
    /// Les noms des fichiers ne vont pas dans la recherche des réglages : seulement les disques et la recherche elle-même.
    fn index(&self, _: &Etat) -> Vec<Partie> {
        vec![Partie::lignes("", vec![Ligne::nouvelle(t("Rechercher un fichier"), t("Par son nom, sur tous tes disques. Les résultats arrivent pendant que tu écris.")).mots("everything recherche windows")]), self.archives.partie(), self.partie_disques()]
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        if self.archives.agir(quoi, v, c) {
            return;
        }
        match quoi {
            "tape" if v == CHAMP => self.chercher(c),
            "voir effacer" => {
                c.e.champs.remove(CHAMP);
                self.chercher(c);
            }
            // Depuis la recherche des réglages.
            "voir chercher" => {
                c.e.champs.insert(CHAMP, mot(v));
                c.aller(ICI);
                self.chercher(c);
            }
            "voir genre" => {
                self.sorte = v.as_u64().and_then(|n| Sorte::TOUS.get(n as usize)).map_or(Sorte::Tout, |x| x.0);
                self.chercher(c);
            }
            "voir disque" => {
                let racine = mot(v);
                (self.voulu, self.endroit) = (Some((racine.clone(), String::new())), None);
                // Déjà lu : tout de suite, en haut du disque.
                if self.arbre().is_some() { self.aller(0, c) } else { self.lire(vec![racine], c) }
            }
            "voir relire" => {
                if let (Some(a), Some(x)) = (self.arbre(), &self.endroit) {
                    self.voulu = Some((a.racine.clone(), x.ici.chemin.clone()));
                    self.lire(self.voulu.iter().map(|x| x.0.clone()).collect(), c);
                    c.faire("disques", fichiers::lecteurs);
                }
            }
            "voir aller" => self.aller(v.as_u64().unwrap_or(0) as u32, c),
            "voir montrer" => {
                let f = mot(v);
                c.faire("montre", move || montrer_dans_windows(&f));
            }
            "voir ouvrir" => {
                let f = mot(v);
                c.faire("montre", move || super::outils::ouvrir(&f));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "disques" => {
                let avant = self.disques.len();
                self.disques = prendre(r).unwrap_or_default();
                // Une recherche demandée avant de connaître les disques.
                if avant == 0 && !c.e.champ(CHAMP).trim().is_empty() {
                    self.chercher(c);
                }
            }
            "+lu" => {
                if let (Some(x), Some((racine, n))) = (self.lecture.as_mut(), prendre::<(String, u64)>(r)) {
                    if x.0 == racine {
                        x.1 = n;
                    }
                }
            }
            "lu" if r.is::<crate::app::Arret>() => {
                if self.lecture.take().is_some_and(|x| self.voulu.as_ref().is_some_and(|v| v.0 == x.0)) {
                    self.rate = t("Ce disque ne peut pas être lu.");
                }
                self.suivant(c);
            }
            "lu" => {
                // Interrompue : la page a été oubliée entre-temps.
                let Some(a) = prendre::<Option<Arc<Arbre>>>(r).flatten().filter(|a| self.lecture.as_ref().is_some_and(|x| x.0 == a.racine)) else { return };
                self.lecture = None;
                self.arbres.retain(|x| x.racine != a.racine);
                self.arbres.push(a.clone());
                if let Some((_, ou)) = self.voulu.clone().filter(|x| x.0 == a.racine) {
                    self.rate = if a.fermes() > 0 && a.compte().1 == 0 { t("Ce disque ne peut pas être lu.") } else { String::new() };
                    self.aller(a.trouver(&ou), c);
                }
                if !c.e.champ(CHAMP).trim().is_empty() {
                    self.chercher(c);
                }
                self.suivant(c);
            }
            "endroit" => {
                self.endroit = prendre(r).filter(|_| self.arbre().is_some());
                if c.e.champ(CHAMP).trim().is_empty() {
                    self.en_haut(c);
                }
            }
            "trouves" => {
                if let Some((_, x)) = prendre::<(u32, Trouves)>(r).filter(|x| x.0 == self.numero) {
                    self.trouves = Some(x);
                }
            }
            "montre" => {
                if let Some(Err(e)) = prendre::<Rendu<()>>(r) {
                    c.dire(e);
                }
            }
            x if x.trim_start_matches('+').starts_with("archive") => self.archives.recevoir(quoi, r, c),
            _ => {}
        }
    }
    fn vivant(&self) -> bool {
        !self.arbres.is_empty() || self.lecture.is_some()
    }
    /// La liste des disques pèse jusqu'à cent mégaoctets : elle ne reste pas quand personne ne la regarde.
    fn seconde(&mut self, c: &mut Ctx) {
        let ici = c.e.page == ICI;
        // Réduite pendant une lecture : la personne attend sans doute la fin, en faisant autre chose.
        let regardee = ici && (!super::reduite() || self.lecture.is_some());
        self.loin = if regardee { 0 } else { self.loin + 1 };
        if self.loin <= OUBLI {
            return;
        }
        if ici {
            return self.ranger();
        }
        c.e.champs.remove(CHAMP);
        self.oublier();
    }
}
/// Ouvre le dossier de ce fichier dans Windows, et le montre.
pub fn montrer_dans_windows(f: &str) -> Rendu<()> {
    use windows::core::HSTRING;
    use windows::Win32::UI::Shell::{ILCreateFromPathW, ILFree, SHOpenFolderAndSelectItems};
    effet(&format!("montrer {f}"), || unsafe {
        pc::com();
        let id = ILCreateFromPathW(&HSTRING::from(f));
        if id.is_null() {
            return Err(windows::core::Error::from_thread().message());
        }
        let r = SHOpenFolderAndSelectItems(id, None, 0);
        ILFree(Some(id));
        r.map_err(|e| e.message())
    })
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn dire() {
        crate::langue::forcer(None);
        assert_eq!([nombre(7), nombre(1234), nombre(1127251)], ["7", "1\u{202f}234", "1\u{202f}127\u{202f}251"]);
        assert!(quoi("C:\\Windows").starts_with("Windows lui-même") && quoi("D:\\pagefile.sys").contains("mémoire de secours") && quoi("C:\\Users\\X\\AppData").starts_with("Les réglages") && quoi("C:\\Jeux").is_empty());
        // Chaque explication a sa traduction.
        for c in ["C:\\Windows", "C:\\Windows\\WinSxS", "C:\\Windows.old", "C:\\Program Files", "C:\\Users", "C:\\ProgramData", "C:\\$Recycle.Bin", "C:\\pagefile.sys", "C:\\hiberfil.sys", "C:\\System Volume Information", "C:\\Users\\X\\AppData"] {
            assert!(TEXTES.iter().any(|x| x.0 == quoi(c)), "{c}");
        }
    }
    #[test]
    fn la_page() {
        crate::langue::forcer(None);
        let o = |nom: &str, taille, dossier| Objet { nom: nom.into(), chemin: format!("C:\\{nom}"), taille, date: 1_798_000_000, dossier, ferme: false };
        let x = Endroit { numero: 0, ici: o("", 100 << 30, Some((0, 1500))), dedans: vec![o("Jeux", 60 << 30, Some((1, 1200))), o("film.mkv", 30 << 30, None)], reste: (12, 10 << 30), gros: vec![o("film.mkv", 30 << 30, None), o("Jeux\\a.pak", 9 << 30, None)] };
        let ici = Ici { disques: vec![Lecteur { racine: "C:\\".into(), total: 200 << 30, libre: 60 << 30, windows: true, ..Default::default() }], ..Default::default() };
        let mut a = fichiers::parcourir(&std::env::temp_dir().join("opti-dossier-absent").to_string_lossy(), &AtomicBool::new(false), &|_| ()).unwrap();
        a.racine = "C:\\".into();
        let v = ici.partie_endroit(&a, &x);
        let texte = format!("{v:?}");
        assert!(["Jeux", "1\u{202f}200 fichiers", "Le reste (12)", "Ce que Windows garde fermé", "40,0 Go", "Les plus gros fichiers ici"].iter().all(|m| texte.contains(m) || texte.contains(&m.replace('\u{202f}', "\\u{202f}"))), "{texte}");
        assert!(!texte.contains("Remonter"), "déjà tout en haut");
    }
    #[test]
    fn les_trouves() {
        crate::langue::forcer(None);
        let o = |nom: &str, dossier| Objet { nom: nom.into(), chemin: format!("C:\\Films\\{nom}"), taille: 3 << 30, date: 1_798_000_000, dossier, ferme: false };
        let mut ici = Ici { lecture: Some(("D:\\".into(), 1234, Arc::default())), trouves: Some(Trouves { objets: vec![o("film.mkv", None), o("film", Some((4, 2)))], total: 90, parmi: 1500 }), ..Default::default() };
        let texte = format!("{:?}", ici.partie_trouves()).replace("\\u{202f}", " ");
        assert!(["90 trouvés parmi 1 500 fichiers. Voici les 2 plus proches de ce que tu as écrit.", "Lecture du disque D : 1 234 fichiers vus...", "Ouvrir film.mkv", "3,0 Go, ", "Vidéos"].iter().all(|m| texte.contains(m)), "{texte}");
        // Une lecture interrompue rend tout, mais garde le choix du genre et ne laisse pas passer une ancienne recherche.
        (ici.sorte, ici.numero) = (Sorte::Videos, 4);
        let arret = ici.lecture.as_ref().unwrap().2.clone();
        ici.oublier();
        assert!(arret.load(Ordering::Relaxed) && ici.trouves.is_none() && ici.lecture.is_none() && ici.sorte == Sorte::Videos && ici.numero == 5);
        // Fenêtre réduite : tout est rendu aussi, sauf l'endroit où la personne en était.
        let la = Objet { nom: "Films".into(), chemin: "C:\\Films".into(), ..o("", Some((4, 2))) };
        (ici.voulu, ici.endroit) = (Some(("C:\\".into(), String::new())), Some(Endroit { numero: 4, ici: la, dedans: vec![], reste: (0, 0), gros: vec![] }));
        ici.ranger();
        assert!(ici.endroit.is_none() && ici.arbres.is_empty() && ici.a_reprendre && ici.voulu == Some(("C:\\".into(), "C:\\Films".into())));
        // Rangée une deuxième fois sans être revenu : l'endroit ne se perd pas.
        ici.ranger();
        assert!(ici.a_reprendre && ici.voulu == Some(("C:\\".into(), "C:\\Films".into())));
    }
    #[test]
    fn lecture_arretee_brusquement() {
        crate::langue::forcer(None);
        let mut e = Etat::nouveau(None, std::env::temp_dir().join("opti-rien.json"));
        let m = crate::app::Messager::muet();
        let mut c = Ctx::nouveau(&mut e, ICI, &m);
        let mut ici = Ici { voulu: Some(("D:\\".into(), String::new())), lecture: Some(("D:\\".into(), 12, Arc::default())), ..Default::default() };
        ici.recevoir("lu", Box::new(crate::app::Arret), &mut c);
        assert!(ici.lecture.is_none() && ici.rate == "Ce disque ne peut pas être lu.", "le bouton « Relire » répond de nouveau");
    }
}
