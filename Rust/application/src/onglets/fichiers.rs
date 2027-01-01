//! Onglet Fichiers : la carte de ce qui remplit un disque, et la recherche d'un fichier par son nom. Rien ne part ailleurs que dans la Corbeille, et seulement après une question. La lecture elle-même est dans la bibliothèque `espace`.
mod carte;

use super::*;
use crate::disque::Lecteur;
use crate::donnees::{effet, mot};
use crate::fichiers::chercher::{self, Genre as Sorte};
use crate::fichiers::{self, Arbre, Contenu as Pese, Lecture, Objet};
use crate::{archives, dates, pc};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const TEXTES: &[(&str, &str)] = &[
    ("Fichiers", "Files"),
    ("Retrouve un fichier par son nom, ou regarde ce qui remplit tes disques : plus un rectangle est grand, plus il prend de place.", "Find a file by its name, or see what fills up your drives: the larger a rectangle, the more space it takes."),
    ("%1, %2 libres", "%1, %2 free"),
    ("Lecture du disque %1...", "Reading drive %1..."),
    ("%1 du disque, %2 fichiers. Lu à %3.", "%1 of the drive, %2 files. Read at %3."),
    ("Clique sur un dossier pour y entrer, et avec le bouton droit pour le reste.", "Click a folder to go in, and right-click for more."),
    ("Liste", "List"),
    ("Montrer la liste", "Show the list"),
    ("Carte", "Map"),
    ("Montrer la carte", "Show the map"),
    ("Aller à %1", "Go to %1"),
    ("Entrer dans ce dossier", "Go into this folder"),
    ("Ouvrir dans l'Explorateur", "Open in File Explorer"),
    ("Copier le chemin", "Copy the path"),
    ("Chemin copié.", "Path copied."),
    ("Mettre à la Corbeille", "Move to the Recycle Bin"),
    ("Mettre « %1 » à la Corbeille ?", "Move \"%1\" to the Recycle Bin?"),
    ("%1, 1 fichier.", "%1, 1 file."),
    ("Tu pourras le reprendre dans la Corbeille. La place ne se libère que lorsque la Corbeille est vidée.", "You can take it back from the Recycle Bin. The space is only freed when the Recycle Bin is emptied."),
    ("« %1 » ne se jette pas d'ici. %2", "\"%1\" cannot be thrown away from here. %2"),
    ("« %1 » est dans la Corbeille.", "\"%1\" is in the Recycle Bin."),
    ("Je regarde ce qu'il contient...", "Checking what it contains..."),
    ("Mise à la Corbeille...", "Moving to the Recycle Bin..."),
    ("Attends la fin de la lecture du disque.", "Wait until the drive has been read."),
    ("Tout voir", "See everything"),
    ("Lit aussi ce que Windows garde fermé. Windows te demandera l'autorisation. Le disque est seulement lu : la liste passe directement à Opti Monor, sans être écrite dans un fichier.", "Also reads what Windows keeps closed. Windows will ask for your permission. The drive is only read: the list goes straight to Opti Monor, without being written to a file."),
    ("Lecture de tout le disque : %1 %...", "Reading the whole drive: %1%..."),
    ("Arrêter", "Stop"),
    ("Arrêter la lecture de tout le disque", "Stop reading the whole drive"),
    ("Arrêter avant la Corbeille", "Stop before the Recycle Bin"),
    ("Question laissée de côté : %1", "Question set aside: %1"),
    ("Il est dans un dossier partagé avec Internet, comme OneDrive : il partira aussi de ton compte et de tes autres appareils.", "It is in a folder shared with the Internet, like OneDrive: it will also leave your account and your other devices."),
    ("La lecture de tout le disque est arrêtée.", "Reading the whole drive was stopped."),
    ("Tout le disque %1 est lu.", "Drive %1 has been read in full."),
    ("%1 plus petits", "%1 smaller ones"),
    ("Libre", "Free"),
    ("La place libre", "Free space"),
    ("Gardé fermé", "Kept closed"),
    ("Hors des fichiers", "Not files"),
    ("Windows compte cette place, mais aucun fichier ne la prend : c'est ce qui sert à ranger le disque lui-même.", "Windows counts this space, but no file takes it: it is what keeps the drive itself organized."),
    ("Pas encore lu", "Not read yet"),
    ("Pas trouvé", "Not found"),
    ("Une partie de la table de ce disque ne se lit pas : ce qu'elle décrit manque à la carte.", "Part of this drive's table cannot be read: what it describes is missing from the map."),
    ("Windows compte cette place, mais rien de ce qui a été lu ne la prend.", "Windows counts this space, but nothing that was read takes it."),
    ("La carte se remplit pendant la lecture.", "The map fills in while the drive is being read."),
    ("Lecture en cours...", "Reading..."),
    ("%1, %2 du disque", "%1, %2 of the drive"),
    ("Windows compte cette place, mais ne laisse pas voir ce qui la prend : points de restauration, dossiers protégés, et la table du disque elle-même.", "Windows counts this space, but does not show what takes it: restore points, protected folders, and the table of the drive itself."),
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
    ici: Objet,
    dedans: Vec<Objet>,
    reste: (usize, u64),
    gros: Vec<Objet>,
}
impl Endroit {
    fn lire(a: &Arbre, numero: u32) -> Endroit {
        let (dedans, n, taille) = a.dedans(numero, LIGNES);
        Endroit { ici: a.dossier(numero), dedans, reste: (n, taille), gros: a.plus_gros(numero, 20) }
    }
}
/// Ce que la recherche a donné.
struct Trouves {
    objets: Vec<Objet>,
    total: usize,
    /// Parmi combien de fichiers.
    parmi: u64,
}
/// Un travail à part. Son numéro reconnaît sa réponse : une autre, plus ancienne, ne compte pas. Oublié, il s'arrête.
struct Attente {
    numero: u64,
    arret: Arc<AtomicBool>,
    /// Le disque lu, ou ce qui est regardé.
    quoi: String,
    /// La part déjà lue ; rien : Windows attend encore l'autorisation.
    part: Option<f32>,
}
impl Drop for Attente {
    fn drop(&mut self) {
        self.arret.store(true, Ordering::Relaxed);
    }
}
#[derive(Default)]
pub struct Ici {
    disques: Vec<Lecteur>,
    /// Ceux qui ont une table : « Tout voir » leur est proposé.
    tables: Vec<String>,
    /// Le disque en cours de lecture. La carte le montre pendant qu'il se remplit.
    lecture: Option<Arc<Lecture>>,
    /// Ceux qui attendent leur tour : un seul à la fois, chacun prend déjà tout ce que le PC peut donner.
    file: Vec<String>,
    /// Les disques déjà lus.
    arbres: Vec<Arc<Arbre>>,
    /// Le disque montré, et l'endroit où retourner dès qu'il est lu. Vide : on y est déjà.
    voulu: Option<(String, String)>,
    /// Le dossier regardé, dans l'arbre de ce disque. Son numéro reste le même du début à la fin d'une lecture.
    la: u32,
    /// Les dossiers d'avant, pour « Retour ».
    passes: Vec<String>,
    endroit: Option<Endroit>,
    /// Une liste à la place de la carte.
    en_liste: bool,
    sorte: Sorte,
    trouves: Option<Trouves>,
    /// Chaque recherche a son numéro : une ancienne qui finit après une nouvelle ne compte pas.
    numero: u32,
    rate: String,
    loin: u32,
    /// Oubliée pendant que la fenêtre était réduite : relue au retour, au même endroit.
    a_reprendre: bool,
    /// Le dernier numéro donné à une `Attente`.
    attentes: u64,
    /// Ce que la personne veut jeter, regardé avant de lui poser la question.
    demande: Option<Attente>,
    /// Ce que la personne a dit de jeter : arrêtable tant que Windows n'a pas commencé.
    jet: Option<Attente>,
    /// « Tout voir », en cours.
    tout: Option<Attente>,
    /// Les dossiers d'où quelque chose vient de partir. Leur disque est relu un par un : deux relectures en même temps partiraient du même arbre, et la dernière effacerait l'autre.
    a_relire: Vec<String>,
    relecture: Option<Attente>,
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
            if !self.file.contains(&r) && self.lecture.as_ref().is_none_or(|x| x.racine != r) {
                self.file.push(r);
            }
        }
        self.suivant(c);
    }
    fn suivant(&mut self, c: &mut Ctx) {
        // Pendant « Tout voir », le disque est déjà lu d'un bout à l'autre.
        if self.lecture.is_some() || self.tout.is_some() || self.file.is_empty() {
            return;
        }
        let racine = self.file.remove(0);
        let l = Arc::new(Lecture::new(&racine));
        self.lecture = Some(l.clone());
        c.faire_suivi("lu", move |s| {
            let fini = std::sync::Mutex::new(false);
            let reveil = std::sync::Condvar::new();
            std::thread::scope(|t| {
                // Quatre fois par seconde, la page montre où elle en est : plus souvent, les rectangles danseraient.
                t.spawn(|| {
                    let mut g = fini.lock().unwrap_or_else(|e| e.into_inner());
                    while !*g {
                        s.dire(());
                        g = reveil.wait_timeout(g, Duration::from_millis(250)).unwrap_or_else(|e| e.into_inner()).0;
                    }
                });
                // Même si la lecture s'arrête brusquement, l'autre fil doit finir.
                let a = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| fichiers::lire(&l)));
                *fini.lock().unwrap_or_else(|e| e.into_inner()) = true;
                reveil.notify_all();
                a.unwrap_or_else(|e| std::panic::resume_unwind(e)).map(Arc::new)
            })
        });
    }
    /// Tout ce qui est en route s'arrête, et la mémoire est rendue.
    fn oublier(&mut self) {
        if let Some(x) = self.lecture.take() {
            x.arreter();
        }
        *self = Ici { disques: std::mem::take(&mut self.disques), tables: std::mem::take(&mut self.tables), sorte: self.sorte, en_liste: self.en_liste, numero: self.numero + 1, attentes: self.attentes, jet: self.jet.take(), ..Default::default() };
    }
    /// Pareil, en retenant où la personne en était.
    fn ranger(&mut self) {
        let la = match (self.arbre(), self.en_direct()) {
            // Pas encore revenue où elle en était : c'est toujours là qu'il faut aller.
            _ if self.voulu.as_ref().is_some_and(|v| !v.1.is_empty()) => None,
            (Some(a), _) => Some(a.chemin(self.la)),
            (None, Some(l)) => Some(l.voir(|a| a.chemin(self.la))),
            _ => None,
        };
        let ou = self.voulu.take().map(|(racine, chemin)| (racine, la.unwrap_or(chemin)));
        let passes = std::mem::take(&mut self.passes);
        self.oublier();
        (self.voulu, self.passes, self.a_reprendre) = (ou, passes, true);
    }
    /// Prépare un travail à part : son numéro, et de quoi l'arrêter.
    fn attendre(&mut self, quoi: &str) -> Attente {
        self.attentes += 1;
        Attente { numero: self.attentes, arret: Arc::default(), quoi: quoi.into(), part: None }
    }
    /// L'onglet n'est plus regardé : ce qui n'a de sens que sous les yeux de la personne s'arrête tout de suite.
    fn arreter(&mut self, c: &mut Ctx) {
        self.demande = None;
        if self.tout.take().is_some() {
            c.dire(t("La lecture de tout le disque est arrêtée."));
        }
        // Un arbre dont un dossier n'a pas pu être relu n'est plus juste : il sera lu de nouveau au retour.
        let en_cours = self.relecture.take().map(|x| x.quoi.clone());
        let v: Vec<String> = en_cours.into_iter().chain(std::mem::take(&mut self.a_relire)).filter_map(|x| x.get(..3).map(str::to_uppercase)).collect();
        for x in v {
            self.perdre(&x);
        }
        // Une première lecture continue un moment ; une relecture n'apprend rien d'indispensable.
        self.file.retain(|r| !self.arbres.iter().any(|a| a.racine == *r));
        if let Some(l) = self.lecture.take_if(|l| self.arbres.iter().any(|a| a.racine == l.racine)) {
            l.arreter();
            self.suivant(c);
        }
    }
    /// Oublie l'arbre de ce disque. Si c'est celui qui est regardé, retient l'endroit.
    fn perdre(&mut self, racine: &str) {
        let Some(i) = self.arbres.iter().position(|a| a.racine == racine) else { return };
        let a = self.arbres.remove(i);
        if let Some(v) = self.voulu.as_mut().filter(|v| v.0 == racine) {
            if v.1.is_empty() {
                v.1 = a.chemin(self.la);
            }
            (self.la, self.a_reprendre) = (0, true);
        }
    }
    /// Relit les dossiers d'où quelque chose est parti, un disque à la fois, toujours à partir de l'arbre du moment.
    fn relire_dossiers(&mut self, c: &mut Ctx) {
        while self.relecture.is_none() && !self.a_relire.is_empty() {
            let racine = self.a_relire[0].get(..3).unwrap_or_default().to_uppercase();
            let (ceux, reste): (Vec<String>, _) = std::mem::take(&mut self.a_relire).into_iter().partition(|x| x.get(..3).is_some_and(|r| r.eq_ignore_ascii_case(&racine)));
            self.a_relire = reste;
            // Pas lu, ou plus gardé : rien à corriger, la prochaine lecture verra tout.
            let Some(a) = self.arbres.iter().find(|a| a.racine == racine).cloned() else { continue };
            let x = self.attendre(&racine);
            let (n, arret) = (x.numero, x.arret.clone());
            self.relecture = Some(x);
            c.faire("relu", move || {
                let b = fichiers::relire(&a, &ceux, &arret).map(Arc::new);
                (n, a, ceux, b)
            });
        }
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
        // Une lecture ordinaire en sait moins que « Tout voir » : elle ne le remplace que si la personne le demande.
        let a_lire: Vec<String> = self.disques.iter().map(|d| d.racine.clone()).filter(|r| self.arbres.iter().find(|a| a.racine == *r).is_none_or(|a| !a.table && maintenant - a.date > VIEUX)).collect();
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
    /// Montre ce disque. Déjà lu : tout de suite.
    fn regarder(&mut self, racine: String, c: &mut Ctx) {
        (self.voulu, self.endroit, self.la) = (Some((racine.clone(), String::new())), None, 0);
        (self.passes.clear(), self.rate.clear());
        if self.arbre().is_some() {
            return self.aller(0, c);
        }
        // Demandé maintenant : il passe devant ceux qui attendent.
        self.file.retain(|r| *r != racine);
        if self.lecture.as_ref().is_none_or(|l| l.racine != racine) {
            self.file.insert(0, racine);
        }
        self.suivant(c);
    }
    /// Le disque regardé est en train d'être lu, et rien d'autre de lui n'est encore connu.
    fn en_direct(&self) -> Option<&Arc<Lecture>> {
        let racine = &self.voulu.as_ref()?.0;
        self.lecture.as_ref().filter(|l| l.racine == *racine && self.arbre().is_none())
    }
    /// Montre ce dossier. La carte est là tout de suite ; les plus gros fichiers arrivent juste après.
    fn aller(&mut self, numero: u32, c: &mut Ctx) {
        self.la = numero;
        // C'est ici, maintenant : l'endroit d'avant ne la rappelle plus.
        if let Some(v) = &mut self.voulu {
            v.1.clear();
        }
        if let Some(a) = self.arbre().cloned() {
            c.faire("endroit", move || Endroit::lire(&a, numero));
        }
    }
    /// Pareil, quand la personne le demande : « Retour » y reviendra. Un chemin, jamais un numéro : entre le dessin et le clic, l'arbre a pu être relu.
    fn entrer(&mut self, chemin: &str, c: &mut Ctx) {
        let avant = self.la;
        let deux = |a: &Arbre| (a.trouver(chemin), a.chemin(avant));
        let Some((numero, x)) = self.arbre().map(|a| deux(a)).or_else(|| self.en_direct().map(|l| l.voir(deux))) else { return };
        if numero != avant {
            self.passes.push(x);
            self.aller(numero, c);
        }
    }
    /// Un nouvel arbre pour ce disque, montré ou non : on reste où on était.
    fn remplacer(&mut self, a: Arc<Arbre>, c: &mut Ctx) {
        let vieux = self.arbres.iter().position(|x| x.racine == a.racine).map(|i| self.arbres.remove(i));
        self.arbres.push(a.clone());
        if let Some((_, ou)) = self.voulu.clone().filter(|x| x.0 == a.racine) {
            let la = match vieux {
                _ if !ou.is_empty() => a.trouver(&ou),
                // Lu en direct : les numéros n'ont pas changé. Sinon, seul le chemin est sûr.
                Some(v) => a.trouver(&v.chemin(self.la)),
                None => self.la,
            };
            self.aller(la, c);
        }
    }
    fn dire_lecture(&self) -> Option<Bloc> {
        self.lecture.as_ref().map(|l| Bloc::Texte(tf("Lecture du disque %1 : %2 fichiers vus...", &[&l.racine.trim_end_matches(['\\', ':']), &nombre(l.vus())]), Ton::Texte))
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
    /// Le bouton qui passe de la carte à la liste.
    fn bascule(&self) -> B {
        let (texte, nom, icone) = if self.en_liste { ("Carte", "Montrer la carte", '\u{F0E2}') } else { ("Liste", "Montrer la liste", '\u{E8FD}') };
        B::simple(t(texte), Action::faire(ICI, "voir liste", !self.en_liste)).nom(t(nom)).icone(icone)
    }
    /// Le disque regardé, et les autres à côté.
    fn piste_disques(&self) -> Bloc {
        let choix = |d: &Lecteur| Choix::nouveau(tf("%1, %2 libres", &[&Self::nom_disque(d), &pc::taille(d.libre)]), self.voulu.as_ref().is_some_and(|v| v.0 == d.racine), Action::faire(ICI, "voir disque", d.racine.as_str()));
        Bloc::Piste(t("Tes disques"), self.disques.iter().map(choix).collect())
    }
    /// Du disque au dossier regardé : chaque nom ramène à lui.
    fn fil(v: Vec<(u32, String)>) -> Option<Bloc> {
        if v.len() < 2 {
            return None;
        }
        // Un chemin très long garde le disque et les quatre derniers.
        let n = v.len();
        let mut chemin = String::new();
        let bouton = |(i, (_, nom)): (usize, (u32, String))| {
            chemin += &format!("{nom}\\");
            let b = B::simple(if i > 0 && i + 4 < n { "...".into() } else { nom.clone() }, Action::faire(ICI, "voir aller", chemin.as_str())).nom(tf("Aller à %1", &[&nom])).si(i + 1 < n);
            (i == 0 || i + 5 >= n).then_some(b)
        };
        Some(Bloc::Boutons(v.into_iter().enumerate().filter_map(bouton).collect()))
    }
    /// La carte de ce qui est déjà lu, même en partie.
    fn partie_carte(&self, e: &Etat) -> Option<Partie> {
        let d = self.disques.iter().find(|d| self.voulu.as_ref().is_some_and(|v| v.0 == d.racine))?;
        let (la, direct) = (self.la, self.en_direct().cloned());
        let arbre = self.arbre().cloned();
        let lire = |f: &dyn Fn(&Arbre) -> (Vec<(u32, String)>, Objet, usize, bool)| match (&arbre, &direct) {
            (Some(a), _) => Some(f(a)),
            (None, Some(l)) => Some(l.voir(f)),
            _ => None,
        };
        let (fil, ici, fermes, complet) = lire(&|a| (a.fil(la), a.dossier(la), a.fermes(), a.complet))?;
        let en_cours = direct.is_some();
        let utilise = d.total.saturating_sub(d.libre);
        let vue = carte::Vue { dossier: la, hauteur: (e.haut - if la == 0 { 306.0 } else { 356.0 }).clamp(320.0, 1400.0), autour: (la == 0).then_some(fichiers::carte::Autour { utilise, libre: d.libre, en_cours }), total: d.total };
        let tout = self.tout.as_ref().filter(|x| x.quoi == d.racine);
        let phrase = match &arbre {
            // Sur la ligne qui est toujours là : la carte ne bouge pas sous la souris.
            Some(_) if self.demande.is_some() => t("Je regarde ce qu'il contient..."),
            Some(_) if tout.is_some() => tout.and_then(|x| x.part).map_or_else(|| t("Windows te demande l'autorisation..."), |p| tf("Lecture de tout le disque : %1 %...", &[&(p * 100.0).floor()])),
            None => direct.iter().map(|l| tf("Lecture du disque %1 : %2 fichiers vus...", &[&l.racine.trim_end_matches(['\\', ':']), &nombre(l.vus())])).collect(),
            Some(a) => tf("%1, %2 fichiers. Lu à %3.", &[&pc::taille(ici.taille), &nombre(ici.dossier.map_or(0, |d| d.1) as u64), &dates::format(a.date, "HH:mm")]) + " " + &t("Clique sur un dossier pour y entrer, et avec le bouton droit pour le reste."),
        };
        let mut tete = vec![self.bascule(), montrer(&ici.chemin, &ici.nom)];
        if let Some(b) = self.bouton_arreter(&d.racine) {
            tete.push(b);
        } else if arbre.is_some() && la == 0 && !complet && fermes > 0 && self.tables.contains(&d.racine) {
            tete.push(B::simple(t("Tout voir"), Action::faire(ICI, "tout voir", d.racine.as_str())).icone('\u{E7EF}').aide(t("Lit aussi ce que Windows garde fermé. Windows te demandera l'autorisation. Le disque est seulement lu : la liste passe directement à Opti Monor, sans être écrite dans un fichier.")).si(self.tranquille()));
        }
        tete.push(self.bouton_relire());
        let mut blocs: Vec<Bloc> = Self::fil(fil).into_iter().collect();
        blocs.push(Bloc::dessin(move |p, x, y, l| match (&arbre, &direct) {
            (Some(a), _) => carte::dessiner(p, a, &vue, x, y, l),
            (None, Some(d)) => d.voir(|a| carte::dessiner(p, a, &vue, x, y, l)),
            _ => y,
        }));
        let titre = if la == 0 { Self::nom_disque(d) } else { ici.nom };
        Some(Partie::nouvelle(titre, blocs).texte(phrase).tete(tete))
    }
    /// Aucun disque n'est en train d'être lu ni relu.
    fn tranquille(&self) -> bool {
        self.lecture.is_none() && self.tout.is_none() && self.relecture.is_none() && self.a_relire.is_empty()
    }
    /// Ce qui est en route et peut s'arrêter.
    fn bouton_arreter(&self, racine: &str) -> Option<B> {
        let nom = if self.jet.is_some() { t("Arrêter avant la Corbeille") } else { self.tout.as_ref().filter(|x| x.quoi == racine).map(|_| t("Arrêter la lecture de tout le disque"))? };
        Some(B::simple(t("Arrêter"), Action::faire(ICI, "voir arreter", Value::Null)).nom(nom).icone('\u{E71A}'))
    }
    fn bouton_relire(&self) -> B {
        B::simple(t("Relire"), Action::faire(ICI, "voir relire", Value::Null)).icone('\u{E72C}').si(self.tranquille())
    }
    fn partie_gros(x: &Endroit) -> Option<Partie> {
        let gros = |o: &Objet| {
            let ou = o.chemin.strip_suffix(o.nom.as_str()).unwrap_or(&o.chemin).trim_end_matches('\\');
            Ligne::nouvelle(o.nom.clone(), ou).signe(signe(o), Ton::Discret).droite(Droite::Etat(pc::taille(o.taille), Ton::Texte)).bouton(montrer(&o.chemin, &o.nom))
        };
        (x.gros.len() > 1).then(|| Partie::lignes(t("Les plus gros fichiers ici"), x.gros.iter().map(gros).collect()))
    }
    fn partie_liste(&self, a: &Arbre, x: &Endroit) -> Partie {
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
                Some(_) => Ligne { action: Some(Action::faire(ICI, "voir aller", o.chemin.as_str())), ..l },
                None => Ligne { action: Some(Action::faire(ICI, "voir montrer", o.chemin.as_str())), ..l },
            }
        };
        let mut lignes: Vec<Ligne> = x.dedans.iter().map(ligne).collect();
        let etat = |l: Ligne, n: u64| l.droite(Droite::Part(n as f32 / total as f32, Ton::Discret, pc::taille(n)));
        if x.reste.0 > 0 {
            lignes.push(etat(Ligne::nouvelle(tf("Le reste (%1)", &[&nombre(x.reste.0 as u64)]), t("Tout ce qui est plus petit.")).signe('\u{E712}', Ton::Discret), x.reste.1));
        }
        // Tout en haut du disque : la différence avec ce que Windows dit utilisé.
        let en_haut = x.ici.chemin == a.racine;
        if let Some(d) = self.disques.iter().find(|d| en_haut && d.racine == a.racine) {
            let cache = d.total.saturating_sub(d.libre).saturating_sub(x.ici.taille);
            if a.fermes() > 0 && cache > 1 << 30 {
                lignes.push(etat(Ligne::nouvelle(t("Ce que Windows garde fermé"), t("Les points de restauration et quelques dossiers protégés : Windows ne les laisse pas lire sans autorisation.")).signe('\u{E72E}', Ton::Discret), cache));
            }
        }
        let n = nombre(x.ici.dossier.map_or(0, |d| d.1) as u64);
        let heure = dates::format(a.date, "HH:mm");
        let mut tete = vec![self.bascule()];
        if !en_haut {
            tete.push(B::simple(t("Remonter"), Action::faire(ICI, "voir aller", x.ici.chemin.rsplit_once('\\').map_or("", |x| x.0))).icone('\u{E74A}'));
        }
        tete.push(montrer(&x.ici.chemin, &x.ici.nom));
        tete.extend(self.bouton_arreter(&a.racine));
        tete.push(self.bouton_relire());
        let vide = lignes.is_empty();
        Partie::nouvelle(x.ici.chemin.clone(), if vide { vec![Bloc::Texte(t("Ce dossier est vide."), Ton::Discret)] } else { vec![Bloc::Lignes(lignes)] }).texte(tf("%1, %2 fichiers. Lu à %3.", &[&pc::taille(x.ici.taille), &n, &heure])).tete(tete)
    }
    /// Ce que propose un rectangle.
    fn menu(&self, v: &Value) -> Vec<Choix> {
        let choix = |s: &str, quoi: &str, v: Value| Choix::nouveau(t(s), false, Action::faire(ICI, quoi, v));
        let mut m = vec![];
        if v["dossier"] == json!(true) {
            m.push(choix("Entrer dans ce dossier", "voir aller", v["chemin"].clone()));
        }
        m.push(choix("Ouvrir dans l'Explorateur", "voir montrer", v["chemin"].clone()));
        m.push(choix("Copier le chemin", "voir copier", v["chemin"].clone()));
        m.push(choix("Mettre à la Corbeille", "voir jeter", v.clone()));
        m
    }
    /// La question, avant la Corbeille : quoi, où, et combien.
    fn question(v: &Value) -> Fiche {
        let (chemin, nom, taille) = (mot(&v["chemin"]), mot(&v["nom"]), v["taille"].as_u64().unwrap_or(0));
        let combien = match v["fichiers"].as_u64().unwrap_or(1) {
            1 => tf("%1, 1 fichier.", &[&pc::taille(taille)]),
            n => tf("%1, %2 fichiers.", &[&pc::taille(taille), &nombre(n)]),
        };
        let mut blocs = vec![Bloc::Lignes(vec![Ligne::nouvelle(chemin, combien).signe(if v["dossier"] == json!(true) { '\u{E8B7}' } else { '\u{E7C3}' }, Ton::Accent)])];
        if v["partage"] == json!(true) {
            blocs.push(Bloc::Texte(t("Il est dans un dossier partagé avec Internet, comme OneDrive : il partira aussi de ton compte et de tes autres appareils."), Ton::Alerte));
        }
        Fiche {
            titre: tf("Mettre « %1 » à la Corbeille ?", &[&nom]),
            texte: t("Tu pourras le reprendre dans la Corbeille. La place ne se libère que lorsque la Corbeille est vidée."),
            blocs,
            boutons: vec![(t("Mettre à la Corbeille"), false, Action::faire(ICI, "jeter", v.clone())), (t("Annuler"), true, Action::FermerVolet)],
            ..Default::default()
        }
    }
}
impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.loin = 0;
        self.archives.lire();
        c.faire("disques", fichiers::disques);
        if std::mem::take(&mut self.a_reprendre) {
            if !c.e.champ(CHAMP).trim().is_empty() {
                self.chercher(c);
            }
            if let Some((racine, _)) = &self.voulu {
                let racine = racine.clone();
                self.la = 0;
                self.lire(vec![racine], c);
            }
        }
    }
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("Retrouve un fichier par son nom, ou regarde ce qui remplit tes disques : plus un rectangle est grand, plus il prend de place.");
        let ecrit = !e.champ(CHAMP).trim().is_empty();
        let effacer = if ecrit { vec![B::simple(t("Effacer"), Action::faire(ICI, "voir effacer", Value::Null))] } else { vec![] };
        let mut parties = vec![Partie::nouvelle("", vec![Bloc::Champ(CHAMP, t("Chercher un fichier ou un dossier"), 460.0, effacer)])];
        if ecrit {
            parties.push(self.partie_trouves());
            return Contenu { intro, parties, ..Default::default() };
        }
        if self.voulu.is_some() && self.disques.len() > 1 {
            parties.push(Partie::nouvelle("", vec![self.piste_disques()]));
        } else if self.voulu.is_none() && !self.disques.is_empty() {
            parties.push(self.partie_disques());
        }
        // Une lecture que la carte ne montre pas : un autre disque, ou le même relu.
        if let Some(b) = self.dire_lecture().filter(|_| self.en_direct().is_none()) {
            parties.push(Partie::nouvelle("", vec![b]));
        }
        // Par son chemin : après une relecture, le même numéro peut être un autre dossier.
        let endroit = self.endroit.as_ref().filter(|x| self.arbre().is_some_and(|a| a.chemin(self.la) == x.ici.chemin));
        match (self.arbre(), endroit) {
            (Some(a), Some(x)) if self.en_liste => parties.push(self.partie_liste(a, x)),
            _ => parties.extend(self.partie_carte(e)),
        }
        parties.extend(endroit.filter(|_| self.arbre().is_some()).and_then(Self::partie_gros));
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
            // La page ne bouge pas : la carte change sous les yeux de la personne, là où elle regarde.
            "voir disque" => self.regarder(mot(v), c),
            "voir relire" => {
                if let Some((racine, _)) = self.voulu.clone().filter(|_| self.tranquille()) {
                    self.lire(vec![racine], c);
                    c.faire("disques", fichiers::disques);
                }
            }
            "voir aller" => self.entrer(&mot(v), c),
            "voir liste" => self.en_liste = v.as_bool().unwrap_or(false),
            "voir menu" => c.agir(Action::Menu(self.menu(v))),
            "voir copier" => {
                c.copier(&mot(v));
                c.dire(t("Chemin copié."));
            }
            "voir jeter" => {
                if self.lecture.is_some() || self.tout.is_some() {
                    return c.dire(t("Attends la fin de la lecture du disque."));
                }
                // Une nouvelle demande arrête la précédente : sa réponse n'arrivera plus.
                let x = self.attendre(&mot(&v["chemin"]));
                let (n, arret) = (x.numero, x.arret.clone());
                self.demande = Some(x);
                c.dire(t("Je regarde ce qu'il contient..."));
                let (d, mut v) = (c.dossier(), v.clone());
                c.faire("refus", move || {
                    let vu = Pese { taille: v["taille"].as_u64().unwrap_or(0), fichiers: v["fichiers"].as_u64().unwrap_or(1) as u32, ..Default::default() };
                    // La question dit ce qui partira vraiment, pas ce que la carte a vu tout à l'heure.
                    let r = fichiers::examiner(d.as_ref(), &mot(&v["chemin"]), &arret, vu);
                    if let Ok(x) = &r {
                        (v["taille"], v["fichiers"], v["partage"]) = (json!(x.taille), json!(x.fichiers), json!(x.partage));
                    }
                    (n, r.map(|_| ()), v)
                });
            }
            "jeter" => {
                c.fermer_fiche();
                // Une recherche a pu lancer une lecture pendant que la question était posée.
                if self.lecture.is_some() || self.tout.is_some() {
                    return c.dire(t("Attends la fin de la lecture du disque."));
                }
                c.occuper(&t("Mise à la Corbeille..."));
                let (d, v) = (c.dossier(), v.clone());
                let x = self.attendre(&mot(&v["chemin"]));
                let arret = x.arret.clone();
                self.jet = Some(x);
                c.faire("jete", move || {
                    let (chemin, nom) = (mot(&v["chemin"]), mot(&v["nom"]));
                    let r = fichiers::jeter(d.as_ref(), &chemin, &arret);
                    (r.map(|_| nom), format!("{}\\", chemin.rsplit_once('\\').map_or(chemin.as_str(), |x| x.0)))
                });
            }
            "tout voir" => {
                let (Some(d), true) = (c.dossier(), self.tranquille()) else { return };
                let x = self.attendre(&mot(v));
                let (n, racine, arret) = (x.numero, x.quoi.clone(), x.arret.clone());
                self.tout = Some(x);
                c.faire_suivi("complet", move |s| (n, fichiers::tout_lire(&d, &racine, &arret, &|p| s.dire((n, p.unwrap_or(0.0)))).map(|a| a.map(Arc::new))));
            }
            // La réponse dira si c'était à temps.
            "voir arreter" if self.jet.is_some() => {
                if let Some(x) = &self.jet {
                    x.arret.store(true, Ordering::Relaxed);
                }
            }
            "voir arreter" => {
                if self.tout.take().is_some() {
                    c.dire(t("La lecture de tout le disque est arrêtée."));
                    self.suivant(c);
                }
            }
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
                (self.disques, self.tables) = prendre(r).unwrap_or_default();
                // Une recherche demandée avant de connaître les disques.
                if avant == 0 && !c.e.champ(CHAMP).trim().is_empty() {
                    self.chercher(c);
                }
                // La carte est ce que l'onglet montre d'abord : celle du disque de Windows, sans rien demander.
                let windows = self.disques.iter().find(|d| d.windows).map(|d| d.racine.clone());
                if let Some(r) = windows.filter(|_| self.voulu.is_none() && c.e.page == ICI && c.e.champ(CHAMP).trim().is_empty()) {
                    self.regarder(r, c);
                }
            }
            // La page se redessine à chaque nouvelle : la carte et le nombre de fichiers se lisent dans la lecture elle-même.
            "+lu" => {
                // Le dossier où elle en était vient d'être lu : on y retourne sans attendre la fin.
                let ou = self.voulu.as_ref().map(|v| v.1.clone()).filter(|x| !x.is_empty());
                if let Some(d) = ou.and_then(|x| self.en_direct()?.voir(|a| a.exact(&x))) {
                    self.aller(d, c);
                }
            }
            "lu" if r.is::<crate::app::Arret>() => {
                if self.lecture.take().is_some_and(|x| self.voulu.as_ref().is_some_and(|v| v.0 == x.racine)) {
                    self.rate = t("Ce disque ne peut pas être lu.");
                }
                self.suivant(c);
            }
            "lu" => {
                // Interrompue : la page a été oubliée entre-temps.
                let Some(a) = prendre::<Option<Arc<Arbre>>>(r).flatten().filter(|a| self.lecture.as_ref().is_some_and(|x| x.racine == a.racine)) else { return };
                self.lecture = None;
                if self.voulu.as_ref().is_some_and(|x| x.0 == a.racine) {
                    self.rate = if a.fermes() > 0 && a.compte().1 == 0 { t("Ce disque ne peut pas être lu.") } else { String::new() };
                }
                self.remplacer(a, c);
                if !c.e.champ(CHAMP).trim().is_empty() {
                    self.chercher(c);
                }
                self.suivant(c);
                self.relire_dossiers(c);
            }
            "endroit" => {
                self.endroit = prendre(r).filter(|_| self.arbre().is_some());
            }
            "refus" => {
                let Some((n, r, v)) = prendre::<(u64, Result<(), Option<String>>, Value)>(r) else { return self.demande = None };
                // Une autre question a été posée depuis, ou plus aucune.
                if self.demande.take_if(|x| x.numero == n).is_none() || c.e.page != ICI {
                    return;
                }
                match r {
                    Ok(()) => c.question(Self::question(&v)),
                    Err(Some(raison)) => c.dire(tf("« %1 » ne se jette pas d'ici. %2", &[&mot(&v["nom"]), &raison])),
                    Err(None) => {}
                }
            }
            "jete" => {
                c.liberer();
                self.jet = None;
                let Some((fait, dossier)) = prendre::<(Rendu<String>, String)>(r) else { return };
                // Même refusé : ce qui est montré est ce que dit le disque. Celui du fichier, pas celui qui est regardé.
                self.a_relire.push(dossier);
                self.relire_dossiers(c);
                c.dire(match fait {
                    Ok(nom) => tf("« %1 » est dans la Corbeille.", &[&nom]),
                    Err(e) => e,
                });
            }
            "relu" => {
                let racine = self.relecture.as_ref().map(|x| x.quoi.clone()).unwrap_or_default();
                match prendre::<(u64, Arc<Arbre>, Vec<String>, Option<Arc<Arbre>>)>(r) {
                    None => {
                        self.relecture = None;
                        self.perdre(&racine);
                        self.lire(vec![racine], c);
                    }
                    Some((n, base, ceux, neuf)) => {
                        if self.relecture.take_if(|x| x.numero == n).is_none() {
                            return;
                        }
                        match (neuf, self.arbres.iter().find(|a| a.racine == base.racine)) {
                            (Some(b), Some(a)) if Arc::ptr_eq(a, &base) => self.remplacer(b, c),
                            // Le disque a été relu en entier pendant ce temps, peut-être avant ce changement : à refaire sur le nouveau.
                            (_, Some(_)) => self.a_relire.extend(ceux),
                            _ => {}
                        }
                    }
                }
                self.relire_dossiers(c);
            }
            "+complet" => {
                if let Some((n, p)) = prendre::<(u64, f32)>(r) {
                    if let Some(x) = self.tout.as_mut().filter(|x| x.numero == n) {
                        x.part = Some(p);
                    }
                }
            }
            "complet" => {
                let fait = prendre::<(u64, Rendu<Option<Arc<Arbre>>>)>(r);
                if fait.as_ref().is_some_and(|x| self.tout.as_ref().is_none_or(|y| y.numero != x.0)) {
                    return;
                }
                self.tout = None;
                match fait.map(|x| x.1) {
                    Some(Ok(Some(a))) => {
                        // Gardé pour son disque, même si un autre est regardé maintenant.
                        // Une recherche a pu demander une lecture ordinaire en attendant : elle remplacerait celle-ci par moins bien.
                        self.file.retain(|r| *r != a.racine);
                        c.dire(tf("Tout le disque %1 est lu.", &[&a.racine.trim_end_matches(['\\', ':'])]));
                        self.remplacer(a, c);
                    }
                    Some(Err(e)) => c.dire(e),
                    Some(Ok(None)) => {}
                    None => c.dire(t("Ce travail s'est arrêté avant la fin.")),
                }
                self.suivant(c);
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
    fn reculer(&mut self, c: &mut Ctx) -> bool {
        if !c.e.champ(CHAMP).trim().is_empty() {
            return false;
        }
        let Some(ou) = self.passes.pop() else { return false };
        let la = match (self.arbre(), self.en_direct()) {
            (Some(a), _) => a.trouver(&ou),
            (None, Some(l)) => l.voir(|a| a.trouver(&ou)),
            _ => return false,
        };
        self.aller(la, c);
        true
    }
    fn vivant(&self) -> bool {
        !self.arbres.is_empty() || self.lecture.is_some() || self.demande.is_some() || self.tout.is_some()
    }
    /// La liste des disques pèse jusqu'à cent mégaoctets : elle ne reste pas quand personne ne la regarde.
    fn seconde(&mut self, c: &mut Ctx) {
        let ici = c.e.page == ICI;
        if !ici {
            self.arreter(c);
        }
        // Réduite pendant une lecture : la personne attend sans doute la fin, en faisant autre chose.
        let regardee = ici && (!super::reduite() || self.lecture.is_some() || self.tout.is_some());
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
    fn essai(v: &[(&str, u64)]) -> Ici {
        let a = Arbre::inventer("C:\\", v);
        Ici { disques: vec![Lecteur { racine: "C:\\".into(), total: 200 << 30, libre: 60 << 30, windows: true, ..Default::default() }], voulu: Some(("C:\\".into(), String::new())), arbres: vec![Arc::new(a)], ..Default::default() }
    }
    const G: u64 = 1 << 30;
    fn contexte(e: &mut Etat, f: impl FnOnce(&mut Ctx)) {
        let m = crate::app::Messager::muet();
        f(&mut Ctx::nouveau(e, ICI, &m));
    }
    fn etat() -> Etat {
        Etat::nouveau(None, std::env::temp_dir().join("opti-rien.json"))
    }
    fn contient(texte: &str, v: &[&str]) {
        let texte = texte.replace("\\u{202f}", " ").replace('\u{202f}', " ");
        v.iter().for_each(|m| assert!(texte.contains(m), "{m} : {texte}"));
    }
    #[test]
    fn la_liste() {
        crate::langue::forcer(None);
        let ici = Ici { en_liste: true, ..essai(&[("Jeux\\a.pak", 60 * G), ("Jeux\\b.pak", 9 * G), ("film.mkv", 30 * G)]) };
        let a = ici.arbre().unwrap();
        let x = Endroit::lire(a, 0);
        let v = ici.partie_liste(a, &x);
        contient(&format!("{v:?}"), &["Jeux", "2 fichiers", "69,0 Go", "Montrer la carte"]);
        contient(&format!("{:?}", Ici::partie_gros(&x)), &["Les plus gros fichiers ici", "a.pak", "60,0 Go"]);
        assert!(!format!("{v:?}").contains("Remonter"), "déjà tout en haut");
    }
    #[test]
    fn la_carte() {
        crate::langue::forcer(None);
        let mut ici = essai(&[("Jeux\\Un\\a.pak", 60 * G), ("film.mkv", 30 * G)]);
        let mut e = etat();
        contient(&format!("{:?}", ici.partie_carte(&e)), &["90,0 Go, 2 fichiers", "Montrer la liste", "Relire"]);
        // Entrer, entrer encore, puis revenir deux fois : exactement le chemin inverse.
        contexte(&mut e, |c| {
            let numero = |i: &Ici, n: &str| i.arbre().unwrap().exact(n).unwrap();
            let (jeux, un) = (numero(&ici, "C:\\Jeux"), numero(&ici, "C:\\Jeux\\Un"));
            ici.entrer("C:\\Jeux", c);
            ici.entrer("C:\\Jeux\\Un\\", c);
            ici.entrer("C:\\Jeux\\Un", c);
            ici.entrer("C:\\Jeux\\Un\\Parti", c);
            assert_eq!((ici.la, ici.passes.len()), (un, 2), "le même dossier, ou un qui n'existe pas, ne compte pas");
            contient(&format!("{:?}", ici.partie_carte(c.e)), &["Aller à Jeux", "String(\"C:\\\\\")", "String(\"C:\\\\Jeux\\\\\")"]);
            assert!(ici.reculer(c) && ici.la == jeux && ici.reculer(c) && ici.la == 0 && !ici.reculer(c));
            // Le même disque relu, avec d'autres numéros : on reste dans le même dossier.
            ici.entrer("C:\\Jeux", c);
            ici.remplacer(Arc::new(Arbre::inventer("C:\\", &[("Avant\\x", 1), ("Encore\\y", 2), ("Jeux\\Un\\a.pak", 60 * G)])), c);
            assert_eq!(ici.arbre().unwrap().chemin(ici.la), "C:\\Jeux");
            // Le dossier a disparu : celui qui le contenait.
            ici.remplacer(Arc::new(Arbre::inventer("C:\\", &[("film.mkv", 1)])), c);
            assert_eq!((ici.la, ici.arbres.len()), (0, 1));
        });
    }
    #[test]
    fn la_corbeille() {
        crate::langue::forcer(None);
        let ici = Ici::default();
        let v = json!({ "chemin": "C:\\Jeux", "nom": "Jeux", "taille": 60 * G, "dossier": true, "fichiers": 1234 });
        let m = ici.menu(&v);
        assert_eq!(m.len(), 4);
        contient(&format!("{m:?}"), &["Entrer dans ce dossier", "Ouvrir dans l'Explorateur", "Copier le chemin", "Mettre à la Corbeille"]);
        // Le menu n'efface rien : il demande d'abord.
        assert!(!format!("{m:?}").contains("\"jeter\""));
        assert_eq!(ici.menu(&json!({ "chemin": "C:\\a", "nom": "a", "taille": 1, "dossier": false, "fichiers": 1 })).len(), 3);
        let f = Ici::question(&v);
        contient(&format!("{:?} {:?} {:?}", f.titre, f.texte, f.blocs), &["Mettre « Jeux » à la Corbeille ?", "60,0 Go, 1 234 fichiers.", "C:\\\\Jeux", "La place ne se libère que"]);
        // Entrée appuie sur le dernier bouton : c'est « Annuler ».
        assert!(matches!(f.boutons.last(), Some((_, true, Action::FermerVolet))) && f.boutons.len() == 2);
    }
    fn fiches(c: &Ctx) -> usize {
        c.suites.iter().filter(|s| matches!(s, Suite::Question(_) | Suite::Fiche(_))).count()
    }
    fn dits(c: &Ctx) -> String {
        c.suites.iter().filter_map(|s| if let Suite::Dire(s) = s { Some(s.as_str()) } else { None }).collect::<Vec<_>>().join(" / ")
    }
    /// Deux demandes l'une après l'autre : la réponse de la première, en retard, ne remplace jamais la question de la seconde.
    #[test]
    fn une_reponse_en_retard() {
        crate::langue::forcer(None);
        let mut e = etat();
        e.page = ICI;
        let mut ici = essai(&[("a.bin", 9), ("b.bin", 9)]);
        let v = |n: &str| json!({ "chemin": format!("Q:\\rien\\{n}"), "nom": n, "taille": 9, "dossier": false, "fichiers": 1 });
        let ok = |n: u64, nom: &str| -> Resultat { Box::new((n, Ok::<(), Option<String>>(()), v(nom))) };
        contexte(&mut e, |c| {
            ici.agir("voir jeter", &v("a"), c);
            let (un, arret) = ici.demande.as_ref().map(|x| (x.numero, x.arret.clone())).unwrap();
            contient(&dits(c), &["Je regarde ce qu'il contient..."]);
            contient(&format!("{:?}", ici.partie_carte(c.e)), &["Je regarde ce qu'il contient..."]);
            ici.agir("voir jeter", &v("b"), c);
            let deux = ici.demande.as_ref().unwrap().numero;
            assert!(arret.load(Ordering::Relaxed) && un != deux, "la première est arrêtée");
            ici.recevoir("refus", ok(un, "a"), c);
            assert_eq!((fiches(c), ici.demande.is_some()), (0, true));
            ici.recevoir("refus", ok(deux, "b"), c);
            assert_eq!((fiches(c), ici.demande.is_some()), (1, false));
            // La même, deux fois : une seule question.
            ici.recevoir("refus", ok(deux, "b"), c);
            assert_eq!(fiches(c), 1);
        });
        // Partie sur un autre onglet : rien ne s'ouvre, et ce qui était en route s'arrête.
        contexte(&mut e, |c| {
            ici.agir("voir jeter", &v("a"), c);
            let (n, arret) = ici.demande.as_ref().map(|x| (x.numero, x.arret.clone())).unwrap();
            c.e.page = Page::Accueil;
            ici.seconde(c);
            assert!(arret.load(Ordering::Relaxed));
            ici.recevoir("refus", ok(n, "a"), c);
            assert_eq!(fiches(c), 0);
        });
    }
    /// Deux suppressions rapprochées, sur deux disques : chacune corrige le sien, l'une après l'autre, sans défaire la précédente.
    #[test]
    fn relectures_a_la_suite() {
        crate::langue::forcer(None);
        let mut e = etat();
        e.page = ICI;
        // Des disques qui n'existent pas : la vraie relecture, lancée à part, n'y trouve rien.
        let mut ici = Ici { voulu: Some(("Q:\\".into(), String::new())), arbres: vec![Arc::new(Arbre::inventer("Q:\\", &[("a\\1", 5), ("b\\2", 6)]))], ..Default::default() };
        ici.arbres.push(Arc::new(Arbre::inventer("R:\\", &[("x", 1)])));
        let fait = |d: &str| -> Resultat { Box::new((Ok::<String, String>("x".into()), d.to_string())) };
        let relu = |n: u64, base: &Arc<Arbre>, ceux: &[&str], b: Option<Arbre>| -> Resultat { Box::new((n, base.clone(), ceux.iter().map(|x| x.to_string()).collect::<Vec<_>>(), b.map(Arc::new))) };
        contexte(&mut e, |c| {
            ici.recevoir("jete", fait("Q:\\a\\"), c);
            ici.recevoir("jete", fait("r:\\"), c);
            ici.recevoir("jete", fait("Q:\\b\\"), c);
            // Une seule relecture à la fois ; les autres attendent, et « Relire » aussi.
            let un = ici.relecture.as_ref().map(|x| (x.numero, x.quoi.clone())).unwrap();
            assert_eq!((un.1.as_str(), ici.a_relire.len(), ici.tranquille()), ("Q:\\", 2, false));
            let base = ici.arbres.iter().find(|a| a.racine == "Q:\\").unwrap().clone();
            ici.recevoir("relu", relu(un.0, &base, &["Q:\\a\\"], Some(Arbre::inventer("Q:\\", &[("b\\2", 6)]))), c);
            assert_eq!(ici.arbre().unwrap().compte(), (6, 1));
            let deux = ici.relecture.as_ref().map(|x| (x.numero, x.quoi.clone())).unwrap();
            assert_eq!((deux.1.as_str(), ici.a_relire.len()), ("R:\\", 1), "le disque du fichier, pas celui qui est regardé");
            // Une réponse d'avant ne compte pas ; et si le disque a été relu en entier entre-temps, c'est à refaire.
            ici.recevoir("relu", relu(un.0, &base, &[], None), c);
            assert_eq!(ici.arbres.len(), 2);
            let vieux = Arc::new(Arbre::inventer("R:\\", &[]));
            ici.recevoir("relu", relu(deux.0, &vieux, &["R:\\"], Some(Arbre::inventer("R:\\", &[]))), c);
            assert!(ici.relecture.as_ref().unwrap().quoi == "Q:\\" && ici.a_relire == ["R:\\"]);
            // La personne s'en va : l'arbre à moitié corrigé est oublié, pas gardé faux.
            c.e.page = Page::Accueil;
            ici.seconde(c);
            assert!(ici.arbres.is_empty() && ici.relecture.is_none() && ici.a_relire.is_empty() && ici.a_reprendre);
        });
    }
    /// Oublier un disque ne déplace pas celui qui est regardé.
    #[test]
    fn perdre_un_autre_disque() {
        let mut ici = essai(&[("a\\1", 5)]);
        ici.arbres.push(Arc::new(Arbre::inventer("D:\\", &[("x", 1)])));
        ici.la = 1;
        ici.perdre("D:\\");
        assert_eq!((ici.arbres.len(), ici.la, ici.a_reprendre), (1, 1, false));
        ici.perdre("C:\\");
        assert_eq!((ici.arbres.len(), ici.la, ici.a_reprendre, ici.voulu.unwrap().1.as_str()), (0, 0, true, "C:\\a"));
    }
    /// « Tout voir » : son résultat va à son disque même si un autre est regardé, et rien ne se relit pendant.
    #[test]
    fn tout_voir() {
        crate::langue::forcer(None);
        let mut e = etat();
        e.page = ICI;
        let mut ici = essai(&[("a\\1", 5)]);
        let relire = |i: &Ici, e: &Etat| format!("{:?}", i.partie_carte(e)).contains("Arrêter la lecture de tout le disque");
        type Fini = (u64, Rendu<Option<Arc<Arbre>>>);
        contexte(&mut e, |c| {
            let x = ici.attendre("C:\\");
            let (n, arret) = (x.numero, x.arret.clone());
            ici.tout = Some(x);
            assert!(relire(&ici, c.e) && !ici.bouton_relire().actif);
            contient(&format!("{:?}", ici.partie_carte(c.e)), &["Windows te demande l'autorisation..."]);
            ici.recevoir("+complet", Box::new((n, 0.456f32)), c);
            contient(&format!("{:?}", ici.partie_carte(c.e)), &["Lecture de tout le disque : 45 %..."]);
            ici.agir("voir relire", &Value::Null, c);
            ici.agir("voir jeter", &json!({ "chemin": "C:\\a" }), c);
            assert!(ici.lecture.is_none() && ici.file.is_empty() && ici.demande.is_none());
            // Un autre disque est regardé quand la réponse arrive.
            ici.voulu = Some(("D:\\".into(), String::new()));
            let lu: Fini = (n, Ok(Some(Arc::new(Arbre::inventer("C:\\", &[("a\\1", 5), ("cache", 50)])))));
            ici.recevoir("complet", Box::new(lu), c);
            assert_eq!((ici.arbres[0].compte(), ici.tout.is_none()), ((55, 2), true));
            contient(&dits(c), &["Tout le disque C est lu."]);
            assert!(arret.load(Ordering::Relaxed), "oublié, il s'arrête");
        });
        // Quitter l'onglet l'arrête, et le dit ; sa réponse ne compte plus.
        contexte(&mut e, |c| {
            let x = ici.attendre("C:\\");
            let (n, arret) = (x.numero, x.arret.clone());
            ici.tout = Some(x);
            c.e.page = Page::Accueil;
            ici.seconde(c);
            assert!(arret.load(Ordering::Relaxed) && ici.tout.is_none());
            contient(&dits(c), &["La lecture de tout le disque est arrêtée."]);
            let tard: Fini = (n, Ok(Some(Arc::new(Arbre::inventer("C:\\", &[])))));
            ici.recevoir("complet", Box::new(tard), c);
            assert_eq!(ici.arbres[0].compte(), (55, 2));
        });
    }
    /// Une recherche ne remplace pas « Tout voir » par une lecture ordinaire, ni pendant, ni longtemps après.
    #[test]
    fn tout_voir_n_est_pas_ecrase() {
        crate::langue::forcer(None);
        let mut e = etat();
        e.page = ICI;
        e.champs.insert(CHAMP, "film".into());
        // Un disque qui n'existe pas : la vraie lecture n'y trouverait rien.
        let disque = Lecteur { racine: "Q:\\".into(), total: 100 * G, ..Default::default() };
        let vieux = |table: bool| {
            let mut a = Arbre::inventer("Q:\\", &[("film.mkv", 9)]);
            (a.date, a.table) = (dates::ici() - VIEUX - 60, table);
            Arc::new(a)
        };
        let mut ici = Ici { disques: vec![disque], arbres: vec![vieux(false)], voulu: Some(("Q:\\".into(), String::new())), ..Default::default() };
        contexte(&mut e, |c| {
            let x = ici.attendre("Q:\\");
            let n = x.numero;
            ici.tout = Some(x);
            ici.chercher(c);
            assert_eq!((ici.file.len(), ici.lecture.is_none()), (1, true), "elle attend");
            let lu: (u64, Rendu<Option<Arc<Arbre>>>) = (n, Ok(Some(vieux(true))));
            ici.recevoir("complet", Box::new(lu), c);
            assert!(ici.file.is_empty() && ici.lecture.is_none() && ici.arbre().unwrap().table);
            // Plus de cinq minutes après.
            ici.chercher(c);
            assert!(ici.file.is_empty() && ici.lecture.is_none());
            // Une lecture ordinaire aussi vieille, elle, est refaite.
            ici.arbres = vec![vieux(false)];
            ici.chercher(c);
            assert!(ici.lecture.is_some());
            ici.oublier();
        });
    }
    /// Dire oui, puis « Arrêter » : la demande est arrêtée, et la réponse dit ce qui s'est passé.
    #[test]
    fn arreter_avant_la_corbeille() {
        crate::langue::forcer(None);
        let mut e = etat();
        e.page = ICI;
        let mut ici = essai(&[("a.bin", 9)]);
        contexte(&mut e, |c| {
            let x = ici.attendre("C:\\a.bin");
            let arret = x.arret.clone();
            ici.jet = Some(x);
            contient(&format!("{:?}", ici.partie_carte(c.e)), &["Arrêter avant la Corbeille"]);
            // Quitter l'onglet n'annule pas ce qui a été confirmé.
            ici.oublier();
            assert!(!arret.load(Ordering::Relaxed) && ici.jet.is_some());
            ici.agir("voir arreter", &Value::Null, c);
            assert!(arret.load(Ordering::Relaxed) && ici.jet.is_some());
            let r: (Rendu<String>, String) = (Err("Arrêté avant la fin : rien n'a été touché.".into()), "Q:\\".into());
            ici.recevoir("jete", Box::new(r), c);
            assert!(ici.jet.is_none());
            contient(&dits(c), &["Arrêté avant la fin"]);
        });
    }
    /// Un fichier de OneDrive : la question le dit. Un autre : elle n'en parle pas.
    #[test]
    fn partage_avec_internet() {
        crate::langue::forcer(None);
        let f = |partage: bool| format!("{:?}", Ici::question(&json!({ "chemin": "C:\\x", "nom": "x", "taille": 9, "partage": partage })));
        contient(&f(true), &["tes autres appareils"]);
        assert!(!f(false).contains("Internet"));
    }
    /// Fenêtre réduite pendant qu'un disque se relit : l'endroit et le chemin du retour restent.
    #[test]
    fn reduite_en_route() {
        let mut e = etat();
        e.page = ICI;
        let mut ici = Ici { voulu: Some(("C:\\".into(), "C:\\Films".into())), passes: vec!["C:\\".into()], lecture: Some(Arc::new(Lecture::new("C:\\"))), ..Default::default() };
        ici.ranger();
        assert_eq!((ici.voulu.clone(), ici.passes.len()), (Some(("C:\\".into(), "C:\\Films".into())), 1), "la lecture n'en était qu'au début du disque");
        // Lu : on y retourne.
        contexte(&mut e, |c| ici.remplacer(Arc::new(Arbre::inventer("C:\\", &[("Avant\\x", 1), ("Films\\a", 2)])), c));
        assert_eq!(ici.arbre().unwrap().chemin(ici.la), "C:\\Films");
        // Partie ailleurs pendant la lecture : c'est là qu'elle reste.
        let mut ici = Ici { voulu: Some(("C:\\".into(), "C:\\Films".into())), arbres: vec![Arc::new(Arbre::inventer("C:\\", &[("Avant\\x", 1), ("Films\\a", 2)]))], ..Default::default() };
        contexte(&mut e, |c| ici.entrer("C:\\Avant", c));
        ici.ranger();
        assert_eq!(ici.voulu, Some(("C:\\".into(), "C:\\Avant".into())));
    }
    #[test]
    fn les_trouves() {
        crate::langue::forcer(None);
        let o = |nom: &str, dossier| Objet { nom: nom.into(), chemin: format!("C:\\Films\\{nom}"), taille: 3 << 30, date: 1_798_000_000, dossier, ..Default::default() };
        let mut ici = Ici { lecture: Some(Arc::new(Lecture::new("D:\\"))), trouves: Some(Trouves { objets: vec![o("film.mkv", None), o("film", Some((4, 2)))], total: 90, parmi: 1500 }), ..Default::default() };
        let texte = format!("{:?}", ici.partie_trouves()).replace("\\u{202f}", " ");
        assert!(["90 trouvés parmi 1 500 fichiers. Voici les 2 plus proches de ce que tu as écrit.", "Lecture du disque D : 0 fichiers vus...", "Ouvrir film.mkv", "3,0 Go, ", "Vidéos"].iter().all(|m| texte.contains(m)), "{texte}");
        // Une lecture interrompue rend tout, mais garde le choix du genre et ne laisse pas passer une ancienne recherche.
        (ici.sorte, ici.numero) = (Sorte::Videos, 4);
        let lecture = ici.lecture.clone().unwrap();
        ici.oublier();
        assert!(fichiers::lire(&lecture).is_none() && ici.trouves.is_none() && ici.lecture.is_none() && ici.sorte == Sorte::Videos && ici.numero == 5);
        // Fenêtre réduite : tout est rendu aussi, sauf l'endroit où la personne en était.
        ici.voulu = Some(("C:\\".into(), String::new()));
        ici.arbres = vec![Arc::new(Arbre::inventer("C:\\", &[("Films\\film.mkv", 5)]))];
        ici.la = ici.arbre().unwrap().exact("C:\\Films").unwrap();
        ici.ranger();
        assert!(ici.endroit.is_none() && ici.arbres.is_empty() && ici.a_reprendre && ici.voulu == Some(("C:\\".into(), "C:\\Films".into())));
        // Rangée une deuxième fois sans être revenu : l'endroit ne se perd pas.
        ici.ranger();
        assert!(ici.a_reprendre && ici.voulu == Some(("C:\\".into(), "C:\\Films".into())));
    }
    #[test]
    fn lecture_arretee_brusquement() {
        crate::langue::forcer(None);
        let mut e = etat();
        let m = crate::app::Messager::muet();
        let mut c = Ctx::nouveau(&mut e, ICI, &m);
        let mut ici = Ici { voulu: Some(("D:\\".into(), String::new())), lecture: Some(Arc::new(Lecture::new("D:\\"))), ..Default::default() };
        ici.recevoir("lu", Box::new(crate::app::Arret), &mut c);
        assert!(ici.lecture.is_none() && ici.rate == "Ce disque ne peut pas être lu.", "le bouton « Relire » répond de nouveau");
    }
}
