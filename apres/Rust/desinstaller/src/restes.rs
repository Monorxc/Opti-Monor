//! Ce qu'un programme a laissé. Lecture seule : rien n'est ouvert, rien n'est changé.
//!
//! Une preuve vaut mieux qu'un nom. Est sûr ce que le programme a lui-même écrit (son dossier dans le registre), ce qui pointe dans ce dossier, ou ce qui porte à la fois le nom de son éditeur et le sien.
//! Un nom seul, un nom que partage un autre programme, un dossier où il y a peut-être une sauvegarde : montré, jamais coché.
use crate::dossiers::{regarder, sans_lien, DOSSIER, LIEN};
use crate::lieux::{minuscules, net, propre, sous, Lieux};
use crate::noms::{simple, Lien, Noms};
use crate::programmes::{self, Moyen, Nature, Origine, Programme, CLES};
use crate::refus::{self, Autres, Refus, APP_PATHS, LOGICIELS, RUN, SERVICES};
use crate::{msi, processus, raccourcis, taches};
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Genre {
    Dossier,
    Raccourci,
    /// Une clé du registre, entière.
    Cle,
    /// Une ligne du démarrage automatique : `chemin` est la clé, `valeur` son nom.
    Demarrage,
    Service,
    Tache,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Niveau {
    /// Coché d'avance.
    Sur,
    /// Montré, à la personne de voir.
    Doute,
}
/// Pourquoi on pense que c'est à lui, ou pourquoi on n'en est pas sûr.
#[derive(Clone, Debug, PartialEq)]
pub enum Raison {
    /// Son installation a écrit ce dossier dans le registre.
    Declare,
    /// Son icône ou son désinstallateur était là.
    Deduit,
    /// Mène dans son dossier.
    Mene,
    /// Porte exactement son nom.
    Nom,
    /// Porte son nom, dans le dossier ou la clé de son éditeur.
    NomEtEditeur,
    /// Porte un nom proche.
    NomProche,
    /// Sa ligne dans la liste des programmes de Windows.
    SaCle,
    /// Contient l'adresse de son dossier.
    Contient,
    /// Le dossier de son éditeur, vide.
    EditeurVide,
    // --- Ce qui fait douter ---
    /// Un autre programme installé porte presque ce nom.
    Homonyme(String),
    /// Peut-être une sauvegarde ou un document : ce qui a été vu.
    Personnel(String),
    /// Dans Documents, Téléchargements...
    ChezElle,
    /// Dans AppData, dans ProgramData, ou dans la partie du registre qui est au compte : ses réglages y sont peut-être.
    Reglages,
    /// Porte le nom de son éditeur, et celui-ci a un autre programme installé.
    ChezEditeur(String),
    /// Son installation a écrit ce dossier, mais il ne porte pas son nom : il est peut-être à plusieurs programmes.
    NomAbsent,
    /// Mène dans un dossier dont on n'est pas sûr non plus.
    DossierDouteux,
    /// S'ouvre avec le mot de passe d'un compte : impossible à remettre comme avant.
    MotDePasse,
    /// Contient un fichier de pilote.
    ContientPilote,
    /// Contient un lien vers ailleurs.
    ContientLien,
    /// Pas pu tout regarder.
    PasToutVu,
    /// D'autres programmes s'en servent peut-être (Visual C++, .NET...).
    ProgrammePartage,
    ProgrammePilote,
    /// Installé par un lanceur de jeux.
    ParLanceur,
    /// Ce qu'il lance est encore là.
    CibleEncoreLa,
}
impl Raison {
    fn doute(&self) -> bool {
        use Raison::*;
        matches!(self, Homonyme(_) | Personnel(_) | ChezElle | Reglages | ChezEditeur(_) | NomAbsent | DossierDouteux | MotDePasse | ContientPilote | ContientLien | PasToutVu | ProgrammePartage | ProgrammePilote | ParLanceur | CibleEncoreLa)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Reste {
    pub genre: Genre,
    /// Un dossier, un raccourci, une clé, une tâche, ou le nom d'un service.
    pub chemin: String,
    pub valeur: String,
    /// Pour un dossier.
    pub octets: Option<u64>,
    pub fichiers: u64,
    pub niveau: Niveau,
    pub raisons: Vec<Raison>,
    /// Windows demandera l'autorisation : c'est à tout le PC.
    pub droits: bool,
}
impl Reste {
    /// Le même, d'une recherche à l'autre.
    pub fn memes(&self, r: &Reste) -> bool {
        self.genre == r.genre && self.chemin.eq_ignore_ascii_case(&r.chemin) && self.valeur == r.valeur
    }
    /// Une raison de douter qu'`avant` n'avait pas : la personne n'a pas dit oui à ça.
    pub fn plus_douteux(&self, avant: &Reste) -> bool {
        // Le premier fichier trouvé change d'une fois à l'autre : c'est le genre de raison qui compte.
        self.raisons.iter().filter(|x| x.doute()).any(|x| !avant.raisons.iter().any(|y| std::mem::discriminant(x) == std::mem::discriminant(y)))
    }
}
/// Ce qu'il faut savoir du programme, noté AVANT de le désinstaller : après, le registre ne le dit plus.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Empreinte {
    pub programme: Programme,
    pub dossiers: Vec<(PathBuf, Origine)>,
}
impl Empreinte {
    pub fn de(p: &Programme, l: &Lieux) -> Empreinte {
        let mut dossiers = programmes::dossiers(p, l);
        // Beaucoup de programmes de Windows Installer n'écrivent pas où ils sont : Windows, lui, le sait. Illisible, on fait sans : c'est une preuve de moins, pas une de plus.
        let (noms, installes) = (Noms::de(p), msi::lire(l).unwrap_or_default());
        for d in programmes::numeros(p).iter().flat_map(|n| installes.dossiers(n)) {
            let connu = l.programmes.iter().chain(&l.donnees).any(|r| sous(d, r)) && !l.menus.iter().chain(&l.temporaires).any(|r| sous(d, r));
            let Some(d) = connu.then(|| programmes::remonter(d, &noms, l)).flatten() else { continue };
            if refus::preuve(&d, l, &Autres::default()).is_ok() && !dossiers.iter().any(|x| sous(&d, &x.0)) {
                dossiers.push((d, Origine::Deduit));
            }
        }
        Empreinte { programme: p.clone(), dossiers }
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Restes {
    pub trouves: Vec<Reste>,
    /// Vus, à lui peut-être, et refusés : jamais proposés, mais dits.
    pub laisses: Vec<(String, Refus)>,
}

struct Recherche<'a> {
    l: &'a Lieux,
    p: &'a Programme,
    noms: Noms,
    autres: Autres,
    /// Ses dossiers, une fois écartés ceux qui ne prouvent rien. Vrai : rien ne dit qu'un autre programme y soit.
    siens: Vec<(PathBuf, bool)>,
    /// Ce qui fait douter de tout : la nature du programme, un homonyme.
    generales: Vec<Raison>,
    ouverts: Vec<PathBuf>,
    arret: &'a AtomicBool,
}
impl Recherche<'_> {
    /// Dans l'un de ses dossiers ? Et ce dossier est-il sûrement le sien ?
    fn chez_lui(&self, f: &Path) -> Option<bool> {
        let f = propre(f);
        self.siens.iter().filter(|d| sous(&f, &d.0)).map(|d| d.1).max()
    }
    /// Les raisons d'une chose qui mène à ce fichier. `None` : ce n'est pas chez lui.
    fn mene(&self, f: &Path) -> Option<Vec<Raison>> {
        let sur = self.chez_lui(f)?;
        Some([(true, Raison::Mene), (!sur, Raison::DossierDouteux), (f.exists(), Raison::CibleEncoreLa)].into_iter().filter(|x| x.0).map(|x| x.1).collect())
    }
    /// Ce qui fait douter que ce dossier soit à lui seul, d'après les noms : le sien doit y être, et ne pas être aussi celui d'un éditeur qui a un autre programme ici.
    fn noms_douteux(&self, d: &Path) -> Option<Raison> {
        doute_des_noms(d, self.l, &self.noms, &self.autres)
    }
    fn reste(&self, genre: Genre, chemin: String, raisons: Vec<Raison>, droits: bool) -> Reste {
        let mut r = Reste { genre, chemin, valeur: String::new(), octets: None, fichiers: 0, niveau: Niveau::Doute, raisons, droits };
        self.juger(&mut r);
        r
    }
    /// Une preuve, et aucun doute : sûr. Sinon, non.
    fn juger(&self, r: &mut Reste) {
        for g in &self.generales {
            if !r.raisons.contains(g) {
                r.raisons.push(g.clone());
            }
        }
        use Raison::*;
        let preuve = r.raisons.iter().any(|x| matches!(x, Declare | Mene | NomEtEditeur | SaCle | EditeurVide)) || (r.raisons.contains(&Nom) && r.raisons.iter().any(|x| matches!(x, Deduit | Contient)));
        r.niveau = if preuve && !r.raisons.iter().any(Raison::doute) { Niveau::Sur } else { Niveau::Doute };
    }

    // ------------------------------------------------------------ Les dossiers ------

    /// `pilotes` : les fichiers des pilotes que Windows connaît. Leur dossier ne part jamais : un pilote de démarrage sans son fichier peut empêcher Windows de s'ouvrir.
    /// `aveugle` : la liste des pilotes n'est pas complète.
    fn dossiers(&self, e: &Empreinte, pilotes: &[PathBuf], aveugle: bool, laisses: &mut Vec<(String, Refus)>) -> Vec<Reste> {
        let mut v: Vec<(PathBuf, Vec<Raison>)> = vec![];
        let mut mettre = |d: PathBuf, r: Raison| match v.iter_mut().find(|x| minuscules(&x.0) == minuscules(&d)) {
            Some(x) => {
                if !x.1.contains(&r) {
                    x.1.push(r);
                }
            }
            None => v.push((d, vec![r])),
        };
        for (d, o) in &e.dossiers {
            if d.is_dir() {
                mettre(d.clone(), if *o == Origine::Declare { Raison::Declare } else { Raison::Deduit });
                let nom = |d: Option<&Path>| d.and_then(|d| d.file_name()).unwrap_or_default().to_string_lossy().to_string();
                match self.noms.lien(&nom(Some(d))) {
                    Lien::Exact | Lien::Court if self.noms.chez_lui(&nom(d.parent())) => mettre(d.clone(), Raison::NomEtEditeur),
                    Lien::Exact => mettre(d.clone(), Raison::Nom),
                    _ => {}
                }
            }
        }
        for r in self.l.programmes.iter().chain(&self.l.donnees) {
            for (nom, d) in sous_dossiers(r) {
                match self.noms.lien(&nom) {
                    Lien::Exact => mettre(d, Raison::Nom),
                    Lien::Proche => mettre(d, Raison::NomProche),
                    _ if self.noms.editeur(&nom) => {
                        let dedans = sous_dossiers(&d);
                        for (n, x) in &dedans {
                            match self.noms.lien(n) {
                                Lien::Exact | Lien::Court => mettre(x.clone(), Raison::NomEtEditeur),
                                Lien::Proche => mettre(x.clone(), Raison::NomProche),
                                Lien::Rien => {}
                            }
                        }
                        // Le dossier de l'éditeur, s'il n'y a plus rien, et plus aucun de ses programmes.
                        if self.autres.editeur(&self.noms).is_none() && std::fs::read_dir(&d).is_ok_and(|mut x| x.next().is_none()) {
                            mettre(d, Raison::EditeurVide);
                        }
                    }
                    _ => {}
                }
            }
        }
        // Les fichiers temporaires : seulement un dossier à son nom exact, et jamais coché d'avance.
        for (nom, d) in self.l.temporaires.iter().flat_map(|t| sous_dossiers(t)) {
            if refus::temporaire(&d, self.l) && self.noms.lien(&nom) == Lien::Exact {
                mettre(d, Raison::Nom);
            }
        }
        // Un dossier déjà dans un autre de la liste : une seule ligne, celle du dehors, si elle est à lui.
        let dehors: Vec<PathBuf> = v.iter().map(|x| x.0.clone()).filter(|d| refus::dossier(d, self.l, &self.autres).is_ok()).collect();
        v.retain(|x| !dehors.iter().any(|d| minuscules(d) != minuscules(&x.0) && sous(&x.0, d)));
        let mut r = vec![];
        for (d, mut raisons) in v {
            let montre = d.to_string_lossy().to_string();
            if !raisons.contains(&Raison::EditeurVide) {
                raisons.extend(self.noms_douteux(&d).filter(|x| matches!(x, Raison::ChezEditeur(_)) || raisons.contains(&Raison::Declare)));
            }
            let pilote = if pilotes.iter().any(|f| sous(f, &d)) { Err(Refus::Pilote) } else { Ok(()) };
            match refus::dossier(&d, self.l, &self.autres).and(pilote).and_then(|_| refus::ouvert(&d, &self.ouverts)) {
                Err(Refus::Absent) => continue,
                // Un nom seulement proche, et refusé : ce n'est sans doute même pas à lui. Rien à en dire.
                Err(_) if raisons == [Raison::NomProche] => continue,
                Err(x) => {
                    laisses.push((montre, x));
                    continue;
                }
                Ok(()) => {}
            }
            // Là où sont les réglages, le doute reste toujours, même si le programme y était installé. Un dossier vide n'a rien à perdre.
            // Dans AppData\Local\Programs, c'est le programme : son contenu suffit à juger.
            let programmes = self.l.programmes.iter().any(|r| sous(&d, r));
            if !programmes && !refus::temporaire(&d, self.l) && self.l.donnees.iter().any(|r| sous(&d, r)) && !raisons.contains(&Raison::EditeurVide) {
                raisons.push(Raison::Reglages);
            }
            if self.l.personnels.iter().any(|x| sous(&d, x)) {
                raisons.push(Raison::ChezElle);
            }
            let c = regarder(&d, Duration::from_secs(20), self.arret);
            if let Some(x) = c.personnel.as_ref().or(c.vague.as_ref().filter(|_| !programmes)) {
                raisons.push(Raison::Personnel(x.file_name().unwrap_or_default().to_string_lossy().into()));
            }
            if c.pilote.is_some() {
                raisons.push(Raison::ContientPilote);
            }
            if c.lien.is_some() {
                raisons.push(Raison::ContientLien);
            }
            if c.incomplet || aveugle {
                raisons.push(Raison::PasToutVu);
            }
            let droits = !sous(&d, &self.l.profil);
            let mut x = self.reste(Genre::Dossier, montre, raisons, droits);
            (x.octets, x.fichiers) = ((!c.incomplet).then_some(c.octets), c.fichiers);
            r.push(x);
        }
        r
    }

    // ---------------------------------------------------------- Les raccourcis ------

    fn raccourcis(&self) -> Vec<Reste> {
        fn chercher(d: &Path, fond: usize, v: &mut Vec<PathBuf>) {
            for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
                let Ok(m) = e.metadata() else { continue };
                let (a, p) = (m.file_attributes(), e.path());
                if a & LIEN != 0 {
                } else if a & DOSSIER != 0 {
                    if fond > 0 {
                        chercher(&p, fond - 1, v);
                    }
                } else if p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk")) {
                    v.push(p);
                }
            }
        }
        if self.siens.is_empty() {
            return vec![];
        }
        let mut v = vec![];
        self.l.menus.iter().for_each(|m| chercher(m, 3, &mut v));
        self.l.bureaux.iter().for_each(|b| chercher(b, 0, &mut v));
        let v: Vec<(PathBuf, PathBuf)> = v.into_iter().filter_map(|f| raccourcis::cible(&f).filter(|c| self.chez_lui(c).is_some()).map(|c| (f, c))).filter(|x| refus::raccourci(&x.0, self.l).is_ok()).collect();
        // Un groupe du menu Démarrer qui n'a que les siens part en entier, avec ses liens vers des sites.
        let mut groupes: Vec<PathBuf> = v.iter().filter_map(|x| x.0.parent()).filter(|d| refus::raccourci(d, self.l).is_ok() && refus::groupe(d).is_some_and(|g| g.iter().all(|f| v.iter().any(|x| x.0 == *f)))).map(Path::to_path_buf).collect();
        groupes.dedup();
        let mut r: Vec<Reste> = groupes
            .iter()
            .map(|g| {
                let siens: Vec<_> = v.iter().filter(|x| x.0.parent() == Some(g)).collect();
                let mut raisons: Vec<Raison> = vec![];
                for r in siens.iter().filter_map(|x| self.mene(&x.1)).flatten() {
                    if !raisons.contains(&r) {
                        raisons.push(r);
                    }
                }
                let mut r = self.reste(Genre::Raccourci, g.to_string_lossy().into(), raisons, !sous(g, &self.l.profil));
                r.fichiers = siens.len() as u64;
                r
            })
            .collect();
        r.extend(v.into_iter()
            .filter(|x| !groupes.iter().any(|g| x.0.parent() == Some(g)))
            .filter_map(|(f, c)| {
                let raisons = self.mene(&c)?;
                let droits = !sous(&f, &self.l.profil);
                Some(self.reste(Genre::Raccourci, f.to_string_lossy().into(), raisons, droits))
            }));
        r
    }

    // ----------------------------------------------------------- Le registre ------

    fn cles(&self) -> Vec<Reste> {
        let g = &self.l.registre;
        let droits = |c: &str| c.starts_with("HKLM");
        let mut v: Vec<Reste> = vec![];
        let mut mettre = |c: String, mut raisons: Vec<Raison>| {
            // La partie du compte : ce sont ses réglages, comme dans AppData.
            if c.starts_with("HKCU") && raisons.iter().any(|x| matches!(x, Raison::Nom | Raison::NomEtEditeur | Raison::NomProche)) {
                raisons.push(Raison::Reglages);
            }
            if refus::cle(&c, self.l).is_ok() && !g.est_lien(&c) && !v.iter().any(|x| x.chemin.eq_ignore_ascii_case(&c)) {
                v.push(self.reste(Genre::Cle, c.clone(), raisons, droits(&c)));
            }
        };
        // Sa ligne dans la liste de Windows : la sienne exactement, pas une qui lui ressemble.
        if CLES.iter().any(|r| sous(Path::new(&self.p.cle), Path::new(r))) && g.existe(&self.p.cle) {
            // Jugée à la fin : sans elle, un programme encore là ne pourrait plus se désinstaller.
            mettre(self.p.cle.clone(), vec![Raison::SaCle, Raison::CibleEncoreLa]);
        }
        for r in LOGICIELS {
            for nom in g.cles(r) {
                let c = format!("{r}\\{nom}");
                match self.noms.lien(&nom) {
                    Lien::Exact => {
                        let mut raisons = vec![Raison::Nom];
                        if self.contient(&c) {
                            raisons.push(Raison::Contient);
                        }
                        // « Truc », de « Truc Inc. » : la clé de ses autres programmes aussi.
                        if let Some(n) = self.autres.editeur(&self.noms).filter(|_| self.noms.nom_d_editeur(&nom)) {
                            raisons.push(Raison::ChezEditeur(n.into()));
                        }
                        mettre(c, raisons);
                    }
                    Lien::Proche => {
                        if self.contient(&c) {
                            mettre(c, vec![Raison::NomProche, Raison::Contient]);
                        }
                    }
                    _ if self.noms.editeur(&nom) => {
                        let dedans = g.cles(&c);
                        for n in &dedans {
                            if self.noms.lien(n) >= Lien::Court {
                                mettre(format!("{c}\\{n}"), vec![Raison::NomEtEditeur]);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        for r in APP_PATHS {
            for nom in g.cles(r) {
                let c = format!("{r}\\{nom}");
                let f = g.ouvrir(&c).map(|k| k.texte("")).unwrap_or_default();
                let f = PathBuf::from(f.trim_matches('"'));
                if let Some(raisons) = self.mene(&f) {
                    mettre(c, raisons);
                }
            }
        }
        v
    }
    /// Une valeur de cette clé, ou d'une clé juste dedans, est l'adresse de son dossier.
    fn contient(&self, c: &str) -> bool {
        let g = &self.l.registre;
        let une = |c: &str| {
            g.ouvrir(c).and_then(|k| k.valeurs().ok()).unwrap_or_default().iter().filter_map(|v| v.texte()).any(|s| {
                let s = s.trim().trim_matches('"');
                s.len() > 3 && s.as_bytes()[1] == b':' && self.chez_lui(Path::new(s)) == Some(true)
            })
        };
        une(c) || g.cles(c).iter().take(50).any(|n| une(&format!("{c}\\{n}")))
    }
    fn demarrage(&self) -> Vec<Reste> {
        let mut v = vec![];
        for r in RUN {
            for x in self.l.registre.ouvrir(r).and_then(|k| k.valeurs().ok()).unwrap_or_default() {
                let Some(raisons) = x.texte().and_then(|s| self.mene(Path::new(&programmes::couper(&crate::etendre(&s)).0))) else { continue };
                if refus::valeur(r, &x.nom, self.l).is_ok() {
                    let mut y = self.reste(Genre::Demarrage, r.into(), raisons, r.starts_with("HKLM"));
                    y.valeur = x.nom;
                    v.push(y);
                }
            }
        }
        v
    }
    /// Ses services, et les fichiers de tous les pilotes du PC. Vrai à la fin : un service au moins ne se lit pas, et c'est peut-être un pilote.
    fn services(&self, laisses: &mut Vec<(String, Refus)>) -> Result<(Vec<Reste>, Vec<PathBuf>, bool), Refus> {
        let (mut v, mut pilotes, mut aveugle) = (vec![], vec![], false);
        let tous = self.l.registre.essayer(SERVICES).and_then(|k| k.map_or(Ok(vec![]), |k| k.cles())).map_err(|_| Refus::Illisible)?;
        for nom in tous {
            let k = match self.l.registre.essayer(&format!("{SERVICES}\\{nom}")) {
                Ok(Some(k)) => k,
                Ok(None) => continue,
                Err(_) => {
                    aveugle = true;
                    continue;
                }
            };
            let Some(f) = fichier_service(&k.texte("ImagePath"), self.l) else { continue };
            let genre = k.nombre("Type").unwrap_or(0);
            let f = propre(&f);
            if genre & 0x30 == 0 && !sous(&f, &self.l.windows) {
                pilotes.extend(net(&f));
            }
            let Some(mut raisons) = self.mene(&f) else { continue };
            // Un compte à part a son mot de passe : Windows l'oublie avec le service.
            let compte = k.texte("ObjectName").to_lowercase();
            if !(compte.is_empty() || compte == "localsystem" || compte.starts_with("nt authority\\") || compte.starts_with("nt service\\")) {
                raisons.push(Raison::MotDePasse);
            }
            match refus::service(&nom, genre, &f, self.l) {
                Ok(()) => v.push(self.reste(Genre::Service, nom, raisons, true)),
                Err(x) => laisses.push((nom, x)),
            }
        }
        Ok((v, pilotes, aveugle))
    }
    fn taches(&self) -> Result<Vec<Reste>, Refus> {
        if self.siens.is_empty() {
            return Ok(vec![]);
        }
        Ok(taches::lire(self.l)
            .map_err(|_| Refus::Illisible)?
            .into_iter()
            .filter_map(|t| {
                let f = t.programmes();
                // Toutes ses actions, pas une seule : elle fait peut-être autre chose.
                if f.is_empty() || t.autre_chose() || refus::tache(&t.chemin, self.l).is_err() {
                    return None;
                }
                let mut raisons: Vec<Raison> = vec![];
                for r in f.iter().map(|f| self.mene(f)).collect::<Option<Vec<_>>>()?.into_iter().flatten().chain(t.mot_de_passe().then_some(Raison::MotDePasse)) {
                    if !raisons.contains(&r) {
                        raisons.push(r);
                    }
                }
                Some(self.reste(Genre::Tache, t.chemin, raisons, true))
            })
            .collect())
    }
}
/// Voir `Recherche::noms_douteux`.
fn doute_des_noms(d: &Path, l: &Lieux, noms: &Noms, autres: &Autres) -> Option<Raison> {
    let avant = l.programmes.iter().chain(&l.donnees).filter(|r| sous(d, r)).map(|r| r.components().count()).max().unwrap_or(2);
    let m: Vec<String> = d.components().skip(avant).map(|c| c.as_os_str().to_string_lossy().to_string()).collect();
    let (mut porte, mut de_l_editeur) = (false, false);
    for (i, n) in m.iter().enumerate() {
        let chez_lui = i > 0 && noms.chez_lui(&m[i - 1]);
        if noms.son_nom(n) || noms.lien(n) == Lien::Exact {
            // « Truc\Truc » : le premier est l'éditeur, le deuxième est lui.
            if chez_lui || !noms.nom_d_editeur(n) {
                return None;
            }
            porte = true;
        }
        de_l_editeur |= noms.nom_d_editeur(n);
    }
    match autres.editeur(noms).filter(|_| de_l_editeur) {
        Some(n) => Some(Raison::ChezEditeur(n.into())),
        None => (!porte).then_some(Raison::NomAbsent),
    }
}
/// Le programme d'un service. Windows accepte « \??\C:\... », « \SystemRoot\... » et « system32\... ».
fn fichier_service(s: &str, l: &Lieux) -> Option<PathBuf> {
    let s = s.trim().trim_start_matches("\\??\\");
    if s.is_empty() {
        return None;
    }
    // Un pilote n'a pas de guillemets, même avec des espaces : tout jusqu'à « .sys ».
    let pilote = s.to_ascii_lowercase().find(".sys").map(|i| s[..i + 4].trim_matches('"').to_string()).filter(|_| !s.to_ascii_lowercase().contains(".exe"));
    let f = pilote.unwrap_or_else(|| programmes::couper(s).0);
    let bas = f.to_lowercase();
    Some(match bas.strip_prefix("\\systemroot\\") {
        Some(_) => l.windows.join(&f["\\systemroot\\".len()..]),
        None if bas.starts_with("system32\\") => l.windows.join(&f),
        None => PathBuf::from(f),
    })
}
fn sous_dossiers(d: &Path) -> Vec<(String, PathBuf)> {
    let mut v: Vec<_> = std::fs::read_dir(d).into_iter().flatten().flatten().filter(|e| e.metadata().is_ok_and(|m| m.file_attributes() & (DOSSIER | LIEN) == DOSSIER)).map(|e| (e.file_name().to_string_lossy().to_string(), e.path())).collect();
    v.sort();
    v
}

/// Sa ligne dans la liste de Windows compte comme un reste si elle est encore là : `forcer` le permet. Sinon, un programme encore installé n'a pas de restes.
pub fn chercher(e: &Empreinte, l: &Lieux, forcer: bool, arret: &AtomicBool) -> Result<Restes, Refus> {
    let p = &e.programme;
    if let Some(r) = refus::programme(p, l) {
        return Err(r);
    }
    // Une application du Store : Windows a tout enlevé, et chercher plus loin abîmerait le Store.
    if p.boutique() {
        return Ok(Restes::default());
    }
    if !forcer && crate::retrait::present(p, l) {
        return Err(Refus::Installe);
    }
    let (noms, autres) = (Noms::de(p), Autres::sauf(p, l)?);
    let mut generales = vec![];
    match p.nature {
        Nature::Partage => generales.push(Raison::ProgrammePartage),
        Nature::Pilote => generales.push(Raison::ProgrammePilote),
        _ => {}
    }
    if let Some(n) = autres.homonyme(&noms) {
        generales.push(Raison::Homonyme(n.into()));
    }
    if matches!(p.moyen, Moyen::Lanceur(..)) {
        generales.push(Raison::ParLanceur);
    }
    let siens = e.dossiers.iter().filter(|(d, _)| refus::preuve(d, l, &autres).is_ok() && (!d.exists() || sans_lien(d))).map(|x| (x.0.clone(), doute_des_noms(&x.0, l, &noms, &autres).is_none())).collect();
    let ouverts = processus::chemins().map_err(|_| Refus::Illisible)?;
    let r = Recherche { l, p, noms, autres, siens, generales, ouverts, arret };
    let (mut a, mut b) = (vec![], vec![]);
    let trouves = std::thread::scope(|s| {
        let t = [s.spawn(|| r.taches()), s.spawn(|| Ok(r.raccourcis())), s.spawn(|| Ok([r.cles(), r.demarrage()].concat()))];
        // Les services d'abord : ils disent quels dossiers ont un pilote. C'est court.
        let (services, pilotes, aveugle) = r.services(&mut b)?;
        let mut v = r.dossiers(e, &pilotes, aveugle, &mut a);
        for t in t {
            v.extend(t.join().unwrap_or_else(|e| std::panic::resume_unwind(e))?);
        }
        v.extend(services);
        Ok(v)
    });
    let mut trouves: Vec<Reste> = trouves?;
    // « Encore là » ne fait plus douter quand tous ses dossiers partent avec. Sa ligne dans la liste de Windows : aussi quand il n'a plus ni dossier ni désinstallateur.
    let partent: Vec<PathBuf> = trouves.iter().filter(|x| x.genre == Genre::Dossier && x.niveau == Niveau::Sur).map(|x| PathBuf::from(&x.chemin)).collect();
    let encore: Vec<&PathBuf> = e.dossiers.iter().map(|x| &x.0).filter(|d| d.exists()).collect();
    let tout_part = !encore.is_empty() && encore.iter().all(|d| partent.iter().any(|x| sous(d, x)));
    let vide = encore.is_empty() && match &p.moyen {
        Moyen::Perdu(_) | Moyen::Aucun => true,
        // Il était là au début, et il est parti avec son dossier.
        Moyen::Programme(f, _) => !programmes::la(f),
        _ => false,
    };
    for x in &mut trouves {
        if tout_part || (vide && x.raisons.contains(&Raison::SaCle)) {
            x.raisons.retain(|y| *y != Raison::CibleEncoreLa);
            r.juger(x);
        }
    }
    trouves.sort_by(|a, b| (a.niveau, a.genre, simple(&a.chemin)).cmp(&(b.niveau, b.genre, simple(&b.chemin))));
    a.extend(b);
    Ok(Restes { trouves, laisses: a })
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn fichiers_des_services() {
        let l = Lieux::du_pc();
        let f = |s: &str| fichier_service(s, &l);
        assert_eq!(f("\\??\\C:\\Program Files\\A b\\x.sys"), Some("C:\\Program Files\\A b\\x.sys".into()));
        assert_eq!((f("System32\\drivers\\x.sys"), f("\\SystemRoot\\System32\\drivers\\x.sys")), (Some(l.windows.join("System32\\drivers\\x.sys")), Some(l.windows.join("System32\\drivers\\x.sys"))));
        assert_eq!((f("\"C:\\Program Files\\A b\\s.exe\" -k x.sys"), f("")), (Some("C:\\Program Files\\A b\\s.exe".into()), None));
    }
}
