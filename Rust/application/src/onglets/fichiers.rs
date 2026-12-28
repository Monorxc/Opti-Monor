//! Onglet Fichiers : ce qui remplit un disque, dossier par dossier. Rien n'est effacé d'ici : « Montrer » ouvre le dossier dans Windows. La lecture elle-même est dans `fichiers.rs`.
use super::*;
use crate::disque::Lecteur;
use crate::donnees::{effet, mot};
use crate::fichiers::{self, Arbre, Objet};
use crate::{dates, pc};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub const TEXTES: &[(&str, &str)] = &[
    ("Fichiers", "Files"),
    ("Ce qui prend de la place sur tes disques, dossier par dossier. Rien n'est effacé d'ici : « Montrer » ouvre le dossier dans Windows, et c'est toi qui décides.", "What takes up space on your drives, folder by folder. Nothing is deleted from here: \"Show\" opens the folder in Windows, and you decide."),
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
const LIGNES: usize = 40;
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
#[derive(Default)]
pub struct Ici {
    disques: Vec<Lecteur>,
    /// Le disque en cours de lecture, et combien de fichiers sont vus.
    lecture: Option<(String, u64, Arc<AtomicBool>)>,
    arbre: Option<Arc<Arbre>>,
    endroit: Option<Endroit>,
    rate: String,
    loin: u32,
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
    fn lire(&mut self, racine: String, retour: String, c: &mut Ctx) {
        self.arreter();
        let arret = Arc::new(AtomicBool::new(false));
        (self.lecture, self.rate) = (Some((racine.clone(), 0, arret.clone())), String::new());
        c.faire_suivi("lu", move |s| {
            let suivre = (s.clone(), racine.clone());
            let a = fichiers::parcourir(&racine, &arret, &|n| suivre.0.dire((suivre.1.clone(), n)))?;
            let ou = a.trouver(&retour);
            let e = Endroit::lire(&a, ou);
            Some((Arc::new(a), e))
        });
    }
    fn arreter(&mut self) {
        if let Some(x) = self.lecture.take() {
            x.2.store(true, Ordering::Relaxed);
        }
    }
    /// La liste qui vient de changer commence en haut de la page.
    fn en_haut(&self, c: &mut Ctx) {
        if let Some(x) = &self.endroit {
            c.amener(tf("Montrer %1", &[&x.ici.nom]));
        }
    }
    fn aller(&mut self, numero: u32, c: &mut Ctx) {
        if let Some(a) = self.arbre.clone() {
            c.faire("endroit", move || Endroit::lire(&a, numero));
        }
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
        c.faire("disques", fichiers::lecteurs);
    }
    fn page(&self, _: &Etat) -> Contenu {
        let intro = t("Ce qui prend de la place sur tes disques, dossier par dossier. Rien n'est effacé d'ici : « Montrer » ouvre le dossier dans Windows, et c'est toi qui décides.");
        let mut parties = vec![];
        if !self.disques.is_empty() {
            parties.push(self.partie_disques());
        }
        if let Some((racine, n, _)) = &self.lecture {
            parties.push(Partie::nouvelle("", vec![Bloc::Texte(tf("Lecture du disque %1 : %2 fichiers vus...", &[&racine.trim_end_matches(['\\', ':']), &nombre(*n)]), Ton::Texte)]));
        }
        if let (Some(a), Some(x)) = (&self.arbre, &self.endroit) {
            parties.extend(self.partie_endroit(a, x));
        }
        Contenu { intro, alerte: self.rate.clone(), parties, ..Default::default() }
    }
    /// Les noms des fichiers ne vont pas dans la recherche de la page d'accueil : seulement les disques.
    fn index(&self, _: &Etat) -> Vec<Partie> {
        vec![self.partie_disques()]
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "voir disque" => {
                let racine = mot(v);
                if self.lecture.as_ref().is_some_and(|x| x.0 == racine) {
                    return;
                }
                match &self.arbre {
                    // Déjà lu : tout de suite, en haut du disque.
                    Some(a) if a.racine == racine => self.aller(0, c),
                    _ => {
                        (self.arbre, self.endroit) = (None, None);
                        self.lire(racine, String::new(), c);
                    }
                }
            }
            "voir relire" => {
                if let (Some(a), Some(x)) = (&self.arbre, &self.endroit) {
                    let (racine, ou) = (a.racine.clone(), x.ici.chemin.clone());
                    self.lire(racine, ou, c);
                    c.faire("disques", fichiers::lecteurs);
                }
            }
            "voir aller" => self.aller(v.as_u64().unwrap_or(0) as u32, c),
            "voir montrer" => {
                let f = mot(v);
                c.faire("montre", move || montrer_dans_windows(&f));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "disques" => self.disques = prendre(r).unwrap_or_default(),
            "+lu" => {
                if let (Some(x), Some((racine, n))) = (self.lecture.as_mut(), prendre::<(String, u64)>(r)) {
                    if x.0 == racine {
                        x.1 = n;
                    }
                }
            }
            "lu" => {
                // Interrompue : une autre lecture l'a remplacée.
                let Some((a, e)) = prendre::<Option<(Arc<Arbre>, Endroit)>>(r).flatten() else { return };
                if self.lecture.as_ref().is_some_and(|x| x.0 == a.racine) {
                    self.lecture = None;
                    self.rate = if a.fermes() > 0 && a.compte().1 == 0 { t("Ce disque ne peut pas être lu.") } else { String::new() };
                    (self.arbre, self.endroit) = (Some(a), Some(e));
                    self.en_haut(c);
                }
            }
            "endroit" => {
                self.endroit = prendre(r).filter(|_| self.arbre.is_some());
                self.en_haut(c);
            }
            "montre" => {
                if let Some(Err(e)) = prendre::<Rendu<()>>(r) {
                    c.dire(e);
                }
            }
            _ => {}
        }
    }
    fn vivant(&self) -> bool {
        self.arbre.is_some()
    }
    /// La liste d'un disque pèse jusqu'à cent mégaoctets : elle ne reste pas quand personne ne la regarde.
    fn seconde(&mut self, c: &mut Ctx) {
        self.loin = if c.e.page == ICI { 0 } else { self.loin + 1 };
        if self.loin > OUBLI {
            (self.arbre, self.endroit, self.loin) = (None, None, 0);
        }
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
}
