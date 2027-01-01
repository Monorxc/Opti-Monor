//! Les dispositions : où va chaque élément, et l'allure de la barre. Quatre sont prêtes ; les siennes se gardent chacune dans un fichier
//! de texte, écrit comme `barre.ini`, qui se copie et se partage. Rien de personnel dedans : ni programme épinglé, ni appareil, ni dossier.
use crate::barre::Barre;
use crate::noter;
use crate::panneau::Detail;
use crate::reglages::{Champ, Reglages, CHAMPS, VERSION};
use std::path::{Path, PathBuf};
use windows::core::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow;

/// Ce qu'une disposition retient, en plus de la place des éléments et de la pilule.
const RETENUS: [Champ; 34] = [
    Champ::Transparence, Champ::Theme, Champ::Teinte, Champ::Vivacite, Champ::Clarte, Champ::Vive,
    Champ::Centre, Champ::Haut, Champ::Verre, Champ::Couleur, Champ::Colle, Champ::Reunis, Champ::Hauteur, Champ::Cote, Champ::Serre, Champ::Petites, Champ::Jour, Champ::Rond, Champ::Epingles, Champ::Noms, Champ::Large,
    Champ::Processeur, Champ::Graphique, Champ::Memoire, Champ::Hertz, Champ::Mesures, Champ::Piles, Champ::Morceau, Champ::Etat, Champ::Jourdate, Champ::Secondes, Champ::Cloche, Champ::Ligne, Champ::PSeul,
];
/// Le nom, puis la disposition elle-même. Ce qui n'est pas écrit reste comme la personne l'a choisi : sa taille, sa couleur, le bord de l'écran, les secondes.
pub const PRETES: [(&str, &str); 6] = [
    ("Îlots", "Colle=0\nReunis=0\nCentre=0\nJour=10\nRond=70\nVerre=20\nNoms=0\nMesures=0\nMorceau=1\nLigne=0\nPSeul=1\nIlots=g:Recherche,+g:Taches,-+g:Bureau,+g:Mode,g:Bureaux,g:Musique,-g:Fenetre,m:Demarrer,+m:Programmes,d:Systeme,+d:Batteries,d:Pilule,d:Avis,d:Cles,+d:Micro,+d:Langue,+d:Reseau,+d:Son,d:Heure\nPiluleFermee=Chaleur,Volume,Micro,Eveil"),
    ("Windows 11", "Colle=1\nReunis=0\nCentre=0\nVerre=35\nNoms=0\nLigne=0\nIlots=g:Bureaux,-g:Musique,-g:Mode,-g:Fenetre,m:Demarrer,+m:Recherche,+m:Taches,-+m:Bureau,+m:Programmes,-d:Systeme,-d:Batteries,-d:Pilule,d:Avis,+d:Cles,+d:Micro,+d:Langue,+d:Reseau,+d:Son,d:Heure"),
    ("À gauche", "Colle=1\nReunis=0\nCentre=0\nVerre=20\nNoms=0\nMesures=0\nMorceau=1\nLigne=0\nPSeul=1\nIlots=g:Demarrer,+g:Recherche,+g:Taches,-+g:Bureau,+g:Programmes,g:Bureaux,-g:Mode,-g:Fenetre,d:Musique,d:Systeme,+d:Batteries,d:Pilule,d:Avis,+d:Cles,+d:Micro,+d:Langue,+d:Reseau,+d:Son,d:Heure\nPiluleFermee=Chaleur,Volume,Micro,Eveil"),
    ("Fil", "Colle=1\nReunis=0\nCentre=0\nVerre=2\nNoms=0\nMorceau=1\nJourdate=1\nLigne=1\nCloche=0\nPSeul=1\nIlots=g:Demarrer,+g:Recherche,g:Bureaux,g:Fenetre,-g:Mode,-g:Taches,-g:Bureau,m:Programmes,d:Musique,-d:Systeme,-d:Batteries,d:Pilule,d:Avis,+d:Cles,+d:Micro,-d:Langue,+d:Reseau,+d:Son,d:Heure\nPiluleFermee=Batteries,Memoire"),
    ("Dock", "Colle=0\nReunis=1\nCentre=1\nJour=10\nRond=70\nVerre=20\nNoms=0\nLigne=0\nIlots=g:Bureaux,-g:Mode,-g:Musique,-g:Fenetre,m:Demarrer,+m:Recherche,+m:Programmes,-m:Taches,-m:Bureau,-d:Systeme,-d:Batteries,-d:Pilule,d:Avis,+d:Cles,+d:Micro,-d:Langue,+d:Reseau,+d:Son,d:Heure"),
    ("Jeu", "Colle=0\nReunis=0\nCentre=0\nJour=10\nRond=70\nVerre=20\nNoms=0\nMesures=1\nMorceau=0\nLigne=0\nPSeul=1\nIlots=g:Demarrer,+g:Programmes,g:Bureaux,-g:Recherche,-g:Taches,-g:Bureau,-g:Fenetre,m:Systeme,d:Musique,d:Batteries,-d:Pilule,d:Avis,+d:Cles,+d:Micro,-d:Langue,+d:Reseau,+d:Son,+d:Mode,d:Heure"),
];
/// Une ambiance : des couleurs seulement. Dans l'ordre : le thème, sa teinte, sa vivacité, sa clarté, la couleur vive et sa teinte.
pub const COLORES: [Champ; 6] = [Champ::Theme, Champ::Teinte, Champ::Vivacite, Champ::Clarte, Champ::Couleur, Champ::Vive];
pub const AMBIANCES: [(&str, [i32; 6]); 8] = [
    ("D'origine", [0, 215, 45, 22, 0, 200]),
    ("Givre", [1, 215, 45, 22, 1, 200]),
    ("Nuit", [2, 215, 45, 22, 1, 200]),
    ("Océan", [3, 205, 65, 20, 9, 187]),
    ("Améthyste", [3, 268, 48, 24, 9, 285]),
    ("Braise", [3, 12, 55, 18, 9, 24]),
    ("Forêt", [3, 152, 42, 16, 9, 140]),
    ("Sakura", [3, 338, 70, 86, 9, 338]),
];
/// Autant que le panneau en montre.
pub const AU_PLUS: usize = 10;
const FIN: &str = "disposition";
/// Un fichier de disposition fait moins de deux kilo-octets.
const TAILLE_AU_PLUS: u64 = 32 << 10;

impl Reglages {
    /// La disposition en place, prête à être écrite.
    pub fn disposition_ecrite(&self) -> String {
        let garde = |l: &&str| l.split_once('=').is_some_and(|(c, _)| ["Version", "Ilots", "PiluleFermee", "PiluleOuverte"].contains(&c) || CHAMPS.iter().any(|x| x.1 == c && RETENUS.contains(&x.0)));
        // Chaque écran a peut-être les siens : ceux de cette barre-ci, écrits comme s'il n'y en avait qu'une.
        let mut r = self.clone();
        r.une_seule_barre();
        r.texte().lines().filter(garde).map(|l| format!("{l}\n")).collect()
    }
    /// Prend cette disposition. Faux si ce n'en est pas une : rien ne change alors.
    pub fn prendre_disposition(&mut self, t: &str) -> bool {
        let a = |c: &str| t.lines().any(|l| l.split_once('=').is_some_and(|x| x.0 == c));
        // Un fichier quelconque, ou abîmé, n'a pas de liste d'éléments connus.
        if !t.lines().filter_map(|l| l.strip_prefix("Ilots=")).any(|l| l.split(',').filter(|m| crate::reglages::est_une_pose(m)).count() > 1) {
            return false;
        }
        let r = Reglages::depuis(&if a("Version") { t.to_string() } else { format!("Version={VERSION}\n{t}") }, PathBuf::new());
        if !r.ilots.iter().any(|p| p.montre) {
            return false;
        }
        CHAMPS.iter().filter(|c| RETENUS.contains(&c.0) && a(c.1)).for_each(|c| self.mettre(c.0, r.de(c.0)));
        self.profil = None;
        // La couleur choisie pour un élément le suit, sauf si la disposition a les siennes.
        let siennes = r.ilots.iter().any(|p| p.couleur > 0);
        let avant = std::mem::replace(&mut self.ilots, r.ilots);
        if !siennes {
            self.ilots.iter_mut().for_each(|p| p.couleur = avant.iter().find(|a| a.genre == p.genre).map_or(0, |a| a.couleur));
        }
        if a("PiluleFermee") {
            self.pilule.fermee = r.pilule.fermee;
        }
        if a("PiluleOuverte") {
            self.pilule.ouverte = r.pilule.ouverte;
        }
        true
    }
    pub fn prendre_ambiance(&mut self, n: usize) {
        COLORES.iter().zip(AMBIANCES[n].1).for_each(|(c, v)| self.mettre(*c, v));
    }
    pub fn a_l_ambiance(&self, n: usize) -> bool {
        let mut r = self.clone();
        r.prendre_ambiance(n);
        // Une teinte qui ne sert pas ne compte pas.
        let utile = |x: &Reglages| COLORES.map(|c| match c {
            Champ::Teinte | Champ::Vivacite | Champ::Clarte if x.de(Champ::Theme) != 3 => -1,
            Champ::Vive if x.de(Champ::Couleur) != 9 => -1,
            c => x.de(c),
        });
        utile(&r) == utile(self)
    }
    /// C'est elle qui est en place.
    pub fn a_la_disposition(&self, t: &str) -> bool {
        let mut r = self.clone();
        r.prendre_disposition(t) && r.disposition_ecrite() == self.disposition_ecrite()
    }
}

/// Un nom qui peut être celui d'un fichier.
fn nom_propre(n: &str) -> String {
    let n: String = n.chars().map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { ' ' } else { c }).take(40).collect();
    let n = n.split_whitespace().collect::<Vec<_>>().join(" ").trim_matches('.').trim().to_string();
    // Windows garde quelques noms pour lui, comme CON ou COM1.
    let debut = n.split('.').next().unwrap_or("").to_uppercase();
    let garde = ["CON", "PRN", "AUX", "NUL"].contains(&debut.as_str()) || debut.len() == 4 && (debut.starts_with("COM") || debut.starts_with("LPT")) && debut.ends_with(|c: char| c.is_ascii_digit());
    if garde { format!("{n}_") } else { n }
}
fn lire_fichier(f: &Path) -> Option<String> {
    let m = std::fs::metadata(f).ok()?;
    if !m.is_file() || m.len() > TAILLE_AU_PLUS {
        return None;
    }
    Some(String::from_utf8_lossy(&std::fs::read(f).ok()?).trim_start_matches('\u{feff}').to_string())
}

/// Les siennes, dans leur dossier.
#[derive(Clone, Debug, Default)]
pub struct Miennes {
    ou: PathBuf,
    /// Nom et contenu, par ordre alphabétique.
    pub liste: Vec<(String, String)>,
}
impl Miennes {
    pub fn lire(ou: PathBuf) -> Miennes {
        let mut liste: Vec<(String, String)> = std::fs::read_dir(&ou)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|f| f.extension().is_some_and(|x| x.eq_ignore_ascii_case(FIN)))
            .filter_map(|f| Some((f.file_stem()?.to_string_lossy().into_owned(), lire_fichier(&f)?)))
            .collect();
        liste.sort_by_key(|x| x.0.to_lowercase());
        liste.truncate(AU_PLUS);
        Miennes { ou, liste }
    }
    fn fichier(&self, nom: &str) -> PathBuf {
        self.ou.join(format!("{nom}.{FIN}"))
    }
    /// Ce nom, ou le premier numéro libre derrière lui. `sauf` : le sien, qui ne compte pas.
    fn libre(&self, nom: &str, sauf: &str) -> String {
        let pris = |n: &str| n != sauf && self.fichier(n).exists();
        if !pris(nom) { nom.to_string() } else { (2..).map(|n| format!("{nom} {n}")).find(|n| !pris(n)).unwrap() }
    }
    /// Garde celle-ci et rend le nom qu'elle a reçu.
    pub fn ajouter(&mut self, nom: &str, contenu: &str) -> std::io::Result<String> {
        std::fs::create_dir_all(&self.ou)?;
        let nom = self.libre(&nom_propre(nom), "");
        std::fs::write(self.fichier(&nom), contenu)?;
        *self = Miennes::lire(std::mem::take(&mut self.ou));
        Ok(nom)
    }
    pub fn renommer(&mut self, n: usize, nom: &str) -> std::io::Result<()> {
        let (Some((avant, _)), nom) = (self.liste.get(n).cloned(), nom_propre(nom)) else { return Ok(()) };
        if nom.is_empty() || nom == avant {
            return Ok(());
        }
        // Changer seulement une majuscule n'est pas un nom déjà pris.
        let nom = if nom.to_lowercase() == avant.to_lowercase() { nom } else { self.libre(&nom, &avant) };
        if nom == avant {
            return Ok(());
        }
        std::fs::rename(self.fichier(&avant), self.fichier(&nom))?;
        *self = Miennes::lire(std::mem::take(&mut self.ou));
        Ok(())
    }
    pub fn retirer(&mut self, n: usize) -> std::io::Result<()> {
        if let Some((nom, _)) = self.liste.get(n) {
            std::fs::remove_file(self.fichier(nom))?;
        }
        *self = Miennes::lire(std::mem::take(&mut self.ou));
        Ok(())
    }
}

/// Ce que le panneau retient pendant qu'il montre les dispositions.
#[derive(Default)]
pub struct Modeles {
    pub miennes: Miennes,
    /// Celle dont le nom s'écrit, son texte, et s'il est tout entier choisi.
    pub nom: Option<(usize, String, bool)>,
    /// Un premier clic sur la corbeille demande, le second retire.
    pub a_retirer: Option<usize>,
    /// Ce qui n'a pas marché.
    pub ennui: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Geste {
    Prete(usize),
    Ambiance(usize),
    Mienne(usize),
    Garder,
    Nommer(usize),
    Exporter(usize),
    Importer,
    Retirer(usize),
}

impl Barre {
    /// Le panneau s'ouvre sur les dispositions : les relire.
    pub fn lire_les_dispositions(&mut self) {
        self.panneau.modeles = Modeles { miennes: Miennes::lire(crate::lieux::donnees().join("dispositions")), ..Default::default() };
    }
    pub fn disposition_choisie(&mut self, g: Geste) -> Result<()> {
        self.finir_le_nom(true);
        let m = &mut self.panneau.modeles;
        m.ennui = None;
        let confirme = m.a_retirer.take();
        let r = match g {
            Geste::Prete(n) => {
                self.reglages.prendre_disposition(PRETES[n].1);
                return self.appliquer(true);
            }
            Geste::Ambiance(n) => {
                self.reglages.prendre_ambiance(n);
                return self.appliquer(true);
            }
            Geste::Mienne(n) => {
                let Some((_, t)) = m.miennes.liste.get(n).cloned() else { return Ok(()) };
                if self.reglages.prendre_disposition(&t) {
                    return self.appliquer(true);
                }
                m.ennui = Some(ILLISIBLE);
                Ok(())
            }
            Geste::Garder => {
                let t = self.reglages.disposition_ecrite();
                m.miennes.ajouter(crate::langue::t("Ma disposition"), &t).map(|nom| {
                    let n = m.miennes.liste.iter().position(|x| x.0 == nom);
                    m.nom = n.map(|n| (n, nom, true));
                })
            }
            Geste::Nommer(n) => {
                m.nom = m.miennes.liste.get(n).map(|x| (n, x.0.clone(), true));
                Ok(())
            }
            Geste::Retirer(n) if confirme == Some(n) => m.miennes.retirer(n),
            Geste::Retirer(n) => {
                m.a_retirer = Some(n);
                Ok(())
            }
            Geste::Exporter(n) => {
                if let Some((nom, _)) = m.miennes.liste.get(n) {
                    self.c.choisir_disposition(true, nom);
                }
                Ok(())
            }
            Geste::Importer => {
                self.c.choisir_disposition(false, "");
                Ok(())
            }
        };
        if let Err(e) = r {
            noter(&format!("dispositions : {e}"));
            self.panneau.modeles.ennui = Some(REFUSE);
        }
        if self.panneau.modeles.nom.is_some() {
            self.prendre_le_clavier();
        }
        self.replacer_panneau()
    }
    fn prendre_le_clavier(&self) {
        #[cfg(feature = "scenario")]
        if crate::scenario::SOUS.load(std::sync::atomic::Ordering::Relaxed) {
            return;
        }
        let f = self.panneau.p.s.saisie;
        unsafe {
            let _ = SetForegroundWindow(f);
            let _ = SetFocus(Some(f));
        }
    }
    /// La personne a choisi où écrire, ou quoi lire.
    pub fn fichier_choisi(&mut self, enregistrer: bool, nom: &str, ou: &Path) -> Result<()> {
        // La fenêtre de Windows a pu refermer le panneau : il revient montrer ce qui a été importé.
        if self.panneau.ouvert != Some(Detail::Reglages) {
            if enregistrer {
                self.lire_les_dispositions();
            } else {
                self.panneau.onglet = crate::panneau::MODELES;
                self.ouvrir(Detail::Reglages)?;
            }
        }
        let m = &mut self.panneau.modeles;
        m.ennui = None;
        if enregistrer {
            if let Some((_, t)) = m.miennes.liste.iter().find(|x| x.0 == nom) {
                if let Err(e) = std::fs::write(ou, t) {
                    noter(&format!("disposition non exportée : {e}"));
                    m.ennui = Some(REFUSE);
                }
            }
        } else {
            // Lue et vérifiée avant d'être gardée : seulement ce qui fait une disposition, rien d'autre du fichier.
            let mut r = self.reglages.clone();
            let bonne = lire_fichier(ou).is_some_and(|t| r.prendre_disposition(&t));
            if !bonne {
                m.ennui = Some(ILLISIBLE);
            } else if m.miennes.liste.len() >= AU_PLUS {
                m.ennui = Some(PLEIN);
            } else {
                let nom = ou.file_stem().map(|n| nom_propre(&n.to_string_lossy())).filter(|n| !n.is_empty()).unwrap_or_else(|| crate::langue::t("Ma disposition").into());
                if let Err(e) = m.miennes.ajouter(&nom, &r.disposition_ecrite()) {
                    noter(&format!("disposition non importée : {e}"));
                    m.ennui = Some(REFUSE);
                }
            }
        }
        if self.panneau.ouvert == Some(Detail::Reglages) { self.replacer_panneau() } else { Ok(()) }
    }

    // --------------------------------------------------------------- Le nom ------

    /// Le nom en cours d'écriture est gardé, ou abandonné.
    pub fn finir_le_nom(&mut self, garder: bool) {
        let m = &mut self.panneau.modeles;
        if let Some((n, nom, _)) = m.nom.take().filter(|_| garder) {
            if let Err(e) = m.miennes.renommer(n, &nom) {
                noter(&format!("disposition non renommée : {e}"));
                m.ennui = Some(REFUSE);
            }
        }
    }
    pub fn lettre_panneau(&mut self, c: char) -> Result<()> {
        let Some((_, nom, tout)) = &mut self.panneau.modeles.nom else { return Ok(()) };
        if c.is_control() {
            return Ok(());
        }
        if std::mem::take(tout) {
            nom.clear();
        }
        if nom.chars().count() < 40 {
            nom.push(c);
        }
        self.peindre_panneau()
    }
    pub fn touche_panneau(&mut self, t: VIRTUAL_KEY) -> Result<()> {
        let Some((_, nom, tout)) = &mut self.panneau.modeles.nom else { return Ok(()) };
        match t {
            VK_RETURN | VK_ESCAPE | VK_TAB => {
                self.finir_le_nom(t != VK_ESCAPE);
                return self.replacer_panneau();
            }
            VK_BACK if std::mem::take(tout) => nom.clear(),
            VK_BACK => drop(nom.pop()),
            VK_DELETE if std::mem::take(tout) => nom.clear(),
            VK_LEFT | VK_RIGHT | VK_HOME | VK_END => *tout = false,
            _ => return Ok(()),
        }
        self.peindre_panneau()
    }
}
pub const ILLISIBLE: &str = "Ce fichier n'est pas une disposition de la barre : rien n'a changé.";
pub const REFUSE: &str = "Windows a refusé d'écrire ce fichier.";
pub const PLEIN: &str = "Dix au plus : retires-en une pour en garder une autre.";

#[cfg(test)]
mod essais {
    use super::*;
    use crate::reglages::{Cote, Genre};
    fn de(t: &str) -> Reglages {
        Reglages::depuis(t, PathBuf::new())
    }
    #[test]
    fn les_pretes_se_prennent() {
        for (n, (nom, t)) in PRETES.iter().enumerate() {
            let mut r = de("Version=7\nCouleur=3\nSecondes=1\nHaut=1\nTous=1\nProgrammesEpingles=a|b\n");
            assert!(r.prendre_disposition(t), "{nom}");
            // Ce qu'elle ne dit pas reste.
            assert_eq!([Champ::Couleur, Champ::Secondes, Champ::Haut, Champ::Tous].map(|c| r.de(c)), [3, 1, 1, 1], "{nom}");
            assert_eq!(r.epingles.as_ref().map(|e| e.len()), Some(2));
            assert_eq!((0..PRETES.len()).filter(|n| r.a_la_disposition(PRETES[*n].1)).collect::<Vec<_>>(), [n], "une seule est en place");
            // Tous les éléments y ont une place, écrite une fois.
            assert!(Genre::TOUS.iter().all(|g| t.split([',', '\n']).filter(|m| m.ends_with(&format!(":{g:?}"))).count() == 1), "{nom}");
            assert_eq!(r.ilots.len(), Genre::TOUS.len());
        }
        let mut r = de("Version=7\n");
        r.prendre_disposition(PRETES[2].1);
        assert_eq!((r.pose(Genre::Programmes).cote, r.logo_avec()), (Cote::Gauche, false));
        r.prendre_disposition(PRETES[3].1);
        assert!(r.pose(Genre::Fenetre).montre && r.oui(Champ::Ligne) && r.oui(Champ::Colle));
        r.prendre_disposition(PRETES[0].1);
        assert_eq!(r.ilots, de("Version=7\n").ilots, "les îlots sont l'allure de départ");
    }
    #[test]
    fn les_ambiances_ne_changent_que_les_couleurs() {
        let depart = de("Version=7\n");
        assert!(depart.a_l_ambiance(0), "celle d'origine est l'allure de départ");
        for n in 0..AMBIANCES.len() {
            let mut r = depart.clone();
            r.prendre_ambiance(n);
            assert_eq!((0..AMBIANCES.len()).filter(|m| r.a_l_ambiance(*m)).collect::<Vec<_>>(), [n]);
            assert!(CHAMPS.iter().all(|c| COLORES.contains(&c.0) || r.de(c.0) == depart.de(c.0)) && r.ilots == depart.ilots);
            // Gardée avec la disposition, pour la donner à quelqu'un.
            let mut autre = depart.clone();
            assert!(autre.prendre_disposition(&r.disposition_ecrite()) && autre.a_l_ambiance(n));
        }
    }
    #[test]
    fn rien_de_personnel_et_rien_de_casse() {
        let mut r = de("Version=7\nRemplacer=1\nDossiers=C:\\Moi\\Dossiers.exe\nProgrammesEpingles=C:\\Moi\\jeu.exe\nBatteriesRetirees=Casque de Moi\nVerre=55\nPiluleFermee=Heure\nIlots=m:Heure:2,d:Programmes\n");
        let t = r.disposition_ecrite();
        assert!(!t.contains("Moi") && !t.contains("Remplacer") && !t.contains("Dossiers"), "{t}");
        let avant = r.clone();
        for m in ["", "bonjour", "Ilots=", "Ilots=x:y,z", "Ilots=-g:Heure,-g:Programmes,-m:Demarrer", "Verre=3\n"] {
            // La dernière forme cache tout ce qu'elle nomme, mais les autres éléments restent.
            if r.prendre_disposition(m) {
                assert!(r.ilots.iter().any(|p| p.montre));
                r = avant.clone();
            }
            assert_eq!(r, avant, "{m}");
        }
        let mut autre = de("Version=7\n");
        assert!(autre.prendre_disposition(&t) && autre.a_la_disposition(&t));
        assert_eq!((autre.de(Champ::Verre), autre.pose(Genre::Heure).couleur, autre.oui(Champ::Remplacer), autre.epingles), (55, 2, false, None));
    }
    #[test]
    fn noms_de_fichiers() {
        assert_eq!(["a/b:c", "  Jeu   du soir ", "..", "con", "COM1.x", "Été ?"].map(nom_propre), ["a b c", "Jeu du soir", "", "con_", "COM1.x_", "Été"]);
        let d = std::env::temp_dir().join(format!("opti-dispositions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mut m = Miennes::lire(d.clone());
        let t = de("").disposition_ecrite();
        assert_eq!(m.ajouter("Bureau", &t).unwrap(), "Bureau");
        assert_eq!(m.ajouter("Bureau", &t).unwrap(), "Bureau 2");
        m.renommer(1, "Bureau").unwrap();
        m.renommer(0, "BUREAU").unwrap();
        m.renommer(1, "  ").unwrap();
        assert_eq!(m.liste.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["BUREAU", "Bureau 2"]);
        m.retirer(0).unwrap();
        std::fs::write(d.join("gros.disposition"), vec![b'a'; 40 << 10]).unwrap();
        assert_eq!(Miennes::lire(d.clone()).liste.len(), 1, "un fichier énorme est ignoré");
        let _ = std::fs::remove_dir_all(&d);
    }
}
