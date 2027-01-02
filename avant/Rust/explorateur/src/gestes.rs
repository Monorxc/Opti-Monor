//! Ce que fait chaque clic et chaque touche. Les raccourcis sont ceux de l'Explorateur de Windows.
use crate::appli::*;
use crate::chemins;
use crate::chercher;
use crate::defaut::Etat as Qui;
use crate::grille::Sens;
use crate::langue::{t, tf};
use crate::lien::{Clic, Demande};
use crate::liste::{self, Sorte};
use crate::operations::Op;
use crate::reglages::Vue;
use crate::themes::{Teintes, THEMES};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use windows::Win32::UI::Input::KeyboardAndMouse::*;

/// Les touches tenues en même temps.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Avec {
    pub ctrl: bool,
    pub maj: bool,
    pub alt: bool,
}
const TEXTES: [&str; 46] = ["txt", "md", "log", "ini", "cfg", "conf", "json", "xml", "yml", "yaml", "toml", "csv", "tsv", "rs", "py", "js", "ts", "css", "html", "htm", "c", "h", "cpp", "hpp", "cs", "java", "ps1", "psm1", "psd1", "bat", "cmd", "sh", "sql", "lua", "go", "rb", "php", "srt", "vtt", "reg", "inf", "url", "nfo", "tex", "gitignore", "editorconfig"];

impl Appli {
    // ---------------------------------------------------------------- Le choix ------
    pub fn choisir(&mut self, pos: usize, a: Avec) {
        let o = self.onglet_mut();
        let Some(i) = o.elem(pos) else { return };
        if a.maj {
            let (d, f) = (o.ancre().min(pos), o.ancre().max(pos));
            if !a.ctrl {
                o.choix.vider();
            }
            let ordre = o.ordre.clone();
            ordre[d..=f].iter().for_each(|i| o.choix.mettre(*i, true));
        } else if a.ctrl {
            let oui = !o.choix.a(i);
            o.choix.mettre(i, oui);
            o.ancrer(pos);
        } else {
            o.choix.vider();
            o.choix.mettre(i, true);
            o.ancrer(pos);
        }
        o.foyer = pos;
        self.apres_choix();
    }
    fn apres_choix(&mut self) {
        self.onglet_mut().mouvements += 1;
        self.regarder_apercu();
        self.tout();
    }
    pub fn montrer(&mut self, pos: usize) {
        let g = self.grille;
        let o = self.onglet_mut();
        o.defile = g.montrer(pos, o.defile);
    }
    fn bouger(&mut self, s: Sens, a: Avec) {
        let o = self.onglet();
        if o.ordre.is_empty() {
            return;
        }
        // Rien n'est choisi : la première flèche choisit celui qui a le foyer, sans avancer.
        let pos = if o.choix.n == 0 && !a.ctrl && !matches!(s, Sens::Debut | Sens::Fin) { o.foyer } else { self.grille.aller(o.foyer, s) };
        if a.ctrl && !a.maj {
            self.onglet_mut().foyer = pos;
        } else {
            self.choisir(pos, Avec { ctrl: false, ..a });
        }
        self.montrer(pos);
        self.tout();
    }
    pub fn tout_choisir(&mut self) {
        let o = self.onglet_mut();
        let ordre = o.ordre.clone();
        ordre.iter().for_each(|i| o.choix.mettre(*i, true));
        self.apres_choix();
    }
    pub fn rien_choisir(&mut self) {
        self.onglet_mut().choix.vider();
        self.apres_choix();
    }
    /// Une lettre tapée : va au premier nom qui commence ainsi. La même lettre répétée passe au suivant.
    pub fn frapper(&mut self, c: &[u16]) {
        if self.menu.is_some() {
            return self.menu_lettre(c);
        }
        let encore = self.frappe.1.is_some_and(|q| q.elapsed() < Duration::from_millis(1000));
        if !encore {
            self.frappe.0.clear();
        }
        self.frappe.1 = Some(Instant::now());
        self.frappe.0.extend(c);
        let f = &self.frappe.0;
        let meme = f.len() > 1 && f.iter().all(|x| x == &f[0]);
        let cherche: Vec<u16> = if meme { f[..1].to_vec() } else { f.clone() };
        let o = self.onglet();
        let n = o.ordre.len();
        if n == 0 {
            return;
        }
        // Un mot qui s'allonge garde celui où l'on est, s'il convient encore.
        let depart = o.foyer + (cherche.len() == 1 && o.choix.n > 0) as usize;
        let mut u = Vec::with_capacity(260);
        let trouve = (0..n).map(|d| (depart + d) % n).find(|p| {
            use std::os::windows::ffi::OsStrExt;
            u.clear();
            u.extend(o.liste.nom_brut(o.ordre[*p]).encode_wide().take(cherche.len()));
            chercher::commence(&u, &cherche)
        });
        if let Some(p) = trouve {
            self.choisir(p, Avec::default());
            self.montrer(p);
        }
    }

    // -------------------------------------------------------------- Les gestes ------
    pub fn faire(&mut self, g: Geste) {
        if !matches!(g, Geste::Options | Geste::Theme(_) | Geste::Caches | Geste::Dossiers | Geste::DePlus | Geste::Rien) && std::mem::take(&mut self.options) {
            self.tout();
        }
        match g {
            Geste::Rien | Geste::Defiler => {}
            Geste::Reduire => self.apres.push(Apres::Reduire),
            Geste::Agrandir => self.apres.push(Apres::Agrandir),
            Geste::Fermer => self.apres.push(Apres::Fermer),
            Geste::Onglet(n) => self.choisir_onglet(n),
            Geste::FermerOnglet(n) => self.fermer_onglet(n),
            Geste::NouvelOnglet => self.ouvrir_onglet(Lieu::Accueil, true),
            Geste::Precedent => self.historique(true),
            Geste::Suivant => self.historique(false),
            Geste::Haut => self.monter(),
            Geste::Relire => {
                self.regarder_disques();
                self.images.vider();
                self.reprendre();
                self.tout();
            }
            Geste::Aller(l) => self.aller(l),
            Geste::Adresse => self.apres.push(Apres::Editer(QuelChamp::Adresse)),
            Geste::Chercher => {
                if self.onglet().lieu.dossier().is_some() || self.onglet().lieu.corbeille() {
                    self.apres.push(Apres::Editer(QuelChamp::Recherche));
                } else {
                    self.dire(t("Ouvre d'abord un disque ou un dossier : la recherche se fait dedans.").into(), false);
                }
            }
            Geste::EffacerRecherche => {
                match self.onglet().lieu.clone() {
                    Lieu::Recherche(p, _) => self.aller(Lieu::Dossier(p)),
                    Lieu::Corbeille(_) => self.aller(Lieu::Corbeille(String::new())),
                    _ => {}
                }
            }
            Geste::NouveauDossier => {
                if let Some(d) = self.dossier_ouvert() {
                    self.operer(Op::NouveauDossier { dans: d, nom: t("Nouveau dossier").into() });
                }
            }
            Geste::Vue(v) => self.voir(v),
            Geste::Apercu => {
                self.reglages.apercu = !self.reglages.apercu;
                self.garder();
                self.apercu = Apercu::default();
                self.regarder_apercu();
                self.tout();
            }
            Geste::Carte => self.apres.push(Apres::Carte),
            Geste::Options => {
                self.options = !self.options;
                self.dossiers_ici = self.options && crate::defaut::etat() == Qui::Nous;
                self.tout();
            }
            Geste::Theme(n) => {
                self.reglages.theme = n;
                self.teintes = Teintes::nouvelles(&THEMES[n]);
                self.garder();
                self.apres.push(Apres::Habiller);
                self.tout();
            }
            Geste::Caches => {
                self.reglages.caches = Some(!self.caches());
                self.garder();
                self.charger(self.ici, true);
                self.tout();
            }
            Geste::DePlus => {
                self.reglages.de_plus = !self.reglages.de_plus;
                self.garder();
                self.tout();
            }
            Geste::Dossiers => self.demander_les_dossiers(),
            Geste::Trier(p) => self.trier(p),
            Geste::Reponse(oui) => self.repondre(oui),
            Geste::Annuler => self.defaire(false),
            Geste::Restaurer => {
                let v = self.onglet().chemins_choisis();
                self.restaurer(v);
            }
            Geste::Effacer => {
                let v = self.onglet().choisis();
                self.effacer_de_la_corbeille(v, false);
            }
            Geste::Vider => self.vider_la_corbeille(),
        }
    }
    /// Rendre se fait tout de suite ; prendre se demande d'abord.
    fn demander_les_dossiers(&mut self) {
        let etat = crate::defaut::etat();
        if etat != Qui::Nous {
            let mut texte = vec![
                t("Un dossier, un disque, « Ce PC », Windows + E et, le plus souvent, « Ouvrir l'emplacement du fichier » s'ouvriront ici, au lieu de l'explorateur de Windows.").to_string(),
                t("L'icône de la Corbeille sur le bureau, le Panneau de configuration, les téléphones et les fenêtres « Ouvrir » et « Enregistrer sous » restent à Windows. Ta Corbeille s'ouvre aussi ici, dans la colonne de gauche.").into(),
                t("Si ce programme disparaît ou plante, tes dossiers s'ouvrent quand même avec Windows. Une limite : si le petit fichier Dossiers-relais.exe est effacé, un double-clic sur un dossier donne une erreur, jusqu'à ce que tu ouvres Dossiers.").into(),
                t("Pour revenir en arrière, coupe ce réglage, ou ouvre « Rendre les dossiers à Windows », dans Documents, Opti Monor.").into(),
            ];
            if let Qui::Autre(n) = etat {
                texte.insert(1, tf("En ce moment, un autre programme les ouvre (%1). Son réglage est noté, et rendu quand tu coupes celui-ci.", &[&n]));
            }
            return self.questionner(Question { titre: t("Ouvrir tes dossiers ici ?").into(), texte: texte.join("\n\n"), oui: t("Ouvrir ici").into(), danger: false, sur_oui: true, depuis: Instant::now(), suite: Suite::PrendreDossiers });
        }
        let s = match crate::defaut::rendre(&self.donnees) {
            Ok(Qui::Autre(n)) => tf("Un autre programme ouvre tes dossiers (%1) : son réglage n'est pas touché.", &[&n]),
            r => t(r.err().unwrap_or(crate::langue::mot("C'est fait : tes dossiers s'ouvrent de nouveau avec Windows."))).into(),
        };
        self.dossiers_ici = crate::defaut::etat() == Qui::Nous;
        self.dire(s, false);
    }
    pub fn prendre_les_dossiers(&mut self) {
        let r = crate::defaut::prendre(&self.donnees);
        self.dire(t(r.err().unwrap_or(crate::langue::mot("C'est fait : tes dossiers s'ouvrent ici."))).into(), false);
    }
    fn monter(&mut self) {
        match self.onglet().lieu.clone() {
            Lieu::Dossier(p) => self.aller(p.parent().map_or(Lieu::Accueil, |d| Lieu::Dossier(d.into()))),
            Lieu::Recherche(p, _) => self.aller(Lieu::Dossier(p)),
            Lieu::Corbeille(m) if !m.is_empty() => self.aller(Lieu::Corbeille(String::new())),
            Lieu::Corbeille(_) => self.aller(Lieu::Accueil),
            Lieu::Accueil => {}
        }
    }
    // --------------------------------------------------------------- La Corbeille ------
    /// Tout de suite, sans question : Annuler les y remet.
    fn restaurer(&mut self, v: Vec<PathBuf>) {
        if !v.is_empty() && self.onglet().lieu.corbeille() {
            self.operer(Op::Restaurer { v, cote: false });
        }
    }
    /// Entrée ou un double-clic : rien ne s'ouvre depuis la Corbeille, on propose de le reprendre.
    fn proposer_de_restaurer(&mut self) {
        let o = self.onglet();
        let v = o.choisis();
        let texte = match v[..] {
            [] => return,
            [i] => tf("« %1 » est dans la Corbeille. Il reviendra dans « %2 ».", &[&o.liste.nom(i), &o.liste.dossier_de(i).display()]),
            _ => tf("%1 éléments sont dans la Corbeille. Chacun reviendra dans son dossier d'origine.", &[&crate::pages::nombre(v.len())]),
        };
        let v = o.chemins_choisis();
        self.questionner(Question { titre: t("Restaurer ?").into(), texte, oui: t("Restaurer").into(), danger: false, sur_oui: true, depuis: Instant::now(), suite: Suite::Operer(Op::Restaurer { v, cote: false }, Sens3::Fait) });
    }
    /// Combien, quelle taille, et que c'est définitif. « Oui » n'efface que ceux qui sont comptés ici.
    fn effacer_de_la_corbeille(&mut self, v: Vec<u32>, tout: bool) {
        let o = self.onglet();
        if v.is_empty() || !o.lieu.corbeille() {
            return;
        }
        let taille = crate::pages::taille(v.iter().map(|i| o.liste.v[*i as usize].taille).sum());
        let quoi = if let [i] = v[..] {
            tf("« %1 » (%2) sera effacé pour de bon.", &[&o.liste.nom(i), &taille])
        } else {
            tf("%1 éléments (%2) seront effacés pour de bon.", &[&crate::pages::nombre(v.len()), &taille])
        };
        let v = v.iter().map(|i| o.liste.chemin(*i)).collect();
        self.questionner(Question {
            titre: if tout { t("Vider la Corbeille ?") } else { t("Supprimer pour toujours ?") }.into(),
            texte: format!("{quoi}\n{}", t("C'est définitif : rien ne pourra être repris, ni ici ni dans Windows.")),
            oui: if tout { t("Vider la Corbeille") } else { t("Supprimer pour toujours") }.into(),
            danger: true,
            sur_oui: false,
            depuis: Instant::now(),
            suite: Suite::Operer(Op::Vider { v }, Sens3::Fait),
        });
    }
    fn vider_la_corbeille(&mut self) {
        match &self.onglet().lieu {
            Lieu::Corbeille(m) if !m.is_empty() => self.dire(t("Tu n'en vois qu'une partie : quitte d'abord la recherche.").into(), false),
            Lieu::Corbeille(_) if !matches!(self.onglet().etat, Etat::Pret) => self.dire(t("La Corbeille est encore en train de se lire.").into(), false),
            Lieu::Corbeille(_) if self.onglet().ordre.is_empty() => self.dire(t("La Corbeille est déjà vide.").into(), false),
            Lieu::Corbeille(_) => {
                let v = self.onglet().ordre.to_vec();
                self.effacer_de_la_corbeille(v, true);
            }
            _ => {}
        }
    }
    fn voir(&mut self, v: Vue) {
        if !self.onglet().lieu.corbeille() {
            self.reglages.vue = v;
            self.garder();
        }
        self.onglet_mut().vue = v;
        self.images.changer_de_dossier();
        self.mesurer();
        let f = self.onglet().foyer;
        self.montrer(f);
        self.tout();
    }
    fn trier(&mut self, p: crate::liste::Par) {
        let o = self.onglet_mut();
        o.tri = if o.tri.par == p { liste::Tri { par: p, inverse: !o.tri.inverse } } else { liste::Tri { par: p, inverse: false } };
        if !o.lieu.corbeille() {
            self.reglages.tri = o.tri;
            self.garder();
        }
        self.retrier(self.ici);
        self.tout();
    }
    /// Le dossier où créer et coller. Rien dans l'accueil ni dans une recherche.
    pub fn dossier_ouvert(&mut self) -> Option<PathBuf> {
        match &self.onglet().lieu {
            Lieu::Dossier(p) if !matches!(self.onglet().etat, Etat::Souci(_)) => Some(p.clone()),
            _ => {
                self.dire(t("Ouvre d'abord un dossier.").into(), false);
                None
            }
        }
    }
    pub fn ouvrir_choisis(&mut self, onglet: bool) {
        if self.onglet().lieu.corbeille() {
            return self.proposer_de_restaurer();
        }
        let o = self.onglet();
        let v = o.choisis();
        let (dossiers, fichiers): (Vec<u32>, Vec<u32>) = v.into_iter().partition(|i| o.liste.v[*i as usize].dossier());
        let chemins = |v: &[u32]| v.iter().map(|i| o.liste.chemin(*i)).collect::<Vec<_>>();
        let (d, f) = (chemins(&dossiers), chemins(&fichiers));
        if d.len() + f.len() > 15 {
            return self.dire(t("C'est beaucoup d'un coup : choisis-en 15 au plus.").into(), false);
        }
        match (&d[..], f.is_empty()) {
            ([un], true) if !onglet => return self.aller(Lieu::Dossier(un.clone())),
            _ => d.into_iter().for_each(|p| self.ouvrir_onglet(Lieu::Dossier(p), false)),
        }
        if !onglet {
            f.into_iter().for_each(|p| self.ouvrir_fichier(p));
        }
    }
    fn jeter(&mut self, pour_toujours: bool) {
        if self.onglet().lieu.corbeille() {
            return self.faire(Geste::Effacer);
        }
        let v = self.onglet().chemins_choisis();
        self.jeter_ceux(v, pour_toujours);
    }
    fn jeter_ceux(&mut self, v: Vec<PathBuf>, pour_toujours: bool) {
        if !v.is_empty() && !matches!(self.onglet().liste.sorte, Sorte::Accueil | Sorte::Corbeille) {
            // L'aide regarde d'abord ce qu'il faut savoir : la question revient avec tout.
            self.operer(if pour_toujours { Op::Effacer { v, sur: false } } else { Op::Jeter { v, sur: false } });
        }
    }
    /// Une action du clavier : sur ce qui est choisi en ce moment.
    pub fn verbe(&mut self, v: &str) {
        let c = self.clique();
        self.verbe_sur(v, c);
    }
    pub fn clique(&self) -> Clique {
        let o = self.onglet();
        let v = o.choisis();
        Clique {
            onglet: o.id,
            un_dossier: v.len() == 1 && o.liste.v[v[0] as usize].dossier(),
            v: v.iter().map(|i| o.liste.chemin(*i)).collect(),
            ici: if let Lieu::Dossier(p) = &o.lieu { Some(p.clone()) } else { None },
            montre: false,
        }
    }
    /// Une action du menu du clic droit : sur ce qui était choisi à ce moment-là, pas sur ce qui l'est devenu.
    pub fn verbe_sur(&mut self, v: &str, c: Clique) {
        let accueil = self.onglet().liste.sorte == Sorte::Accueil;
        let meme = self.onglet().id == c.onglet;
        if self.onglet().lieu.corbeille() {
            // Son vrai nom est un numéro : rien ne se copie ni ne se renomme d'ici.
            return match v {
                "restaurer" if meme => self.restaurer(c.v),
                "delete" if meme && self.onglet().chemins_choisis() == c.v => self.faire(Geste::Effacer),
                "cut" | "copy" | "rename" | "properties" if !c.v.is_empty() => self.dire(t("Restaure-le d'abord : dans la Corbeille, il ne se copie, ne se renomme et ne s'ouvre pas.").into(), false),
                "coller" => self.dire(t("Rien ne se colle dans la Corbeille.").into(), false),
                _ => {}
            };
        }
        match v {
            // Ce que le menu montrait, s'il est encore choisi.
            "ouvrir" if meme && self.onglet().chemins_choisis() == c.v => self.ouvrir_choisis(false),
            "extraire" => self.menu_de_windows(-1, -1, false, "extract"),
            "delete" => self.jeter_ceux(c.v, false),
            "rename" if !accueil && meme => {
                // Plusieurs choisis : celui qui a le foyer change de nom.
                let o = self.onglet();
                let vise = |i: &u32| c.v.contains(&o.liste.chemin(*i));
                let Some(pos) = Some(o.foyer).filter(|p| o.elem(*p).as_ref().is_some_and(vise)).or_else(|| c.v.first().and_then(|p| o.ordre.iter().position(|i| o.liste.chemin(*i) == *p))) else { return };
                self.choisir(pos, Avec::default());
                self.montrer(pos);
                self.apres.push(Apres::Editer(QuelChamp::Nom));
            }
            "cut" | "copy" if !accueil && !c.v.is_empty() => self.apres.push(Apres::Copier(c.v, v == "cut")),
            // Au clavier, dans le dossier montré.
            "coller" => {
                if let Some(d) = self.dossier_ouvert() {
                    self.apres.push(Apres::Coller(d));
                }
            }
            // Au menu, dans le dossier sur lequel il a été ouvert.
            "paste" => {
                if let Some(d) = c.v.into_iter().next().filter(|_| c.un_dossier).or(c.ici) {
                    self.apres.push(Apres::Coller(d));
                }
            }
            // Un dossier créé ici prend tout de suite son nom, et se défait comme le reste.
            "newfolder" => {
                if let Some(d) = c.ici {
                    self.operer(Op::NouveauDossier { dans: d, nom: t("Nouveau dossier").into() });
                }
            }
            // Créé par Windows : son nom s'écrit dès qu'il est dans la liste.
            _ if v.starts_with("neuf:") && meme => self.cree_par_windows(PathBuf::from(&v[5..])),
            "properties" => self.menu_de_windows(-1, -1, false, "properties"),
            "open" | "explore" if c.un_dossier && meme => self.aller(Lieu::Dossier(c.v[0].clone())),
            "onglet" | "opennewwindow" | "opennewtab" | "opennewprocess" | "open" | "explore" if c.un_dossier => self.ouvrir_onglet(Lieu::Dossier(c.v[0].clone()), false),
            "epingler" => {
                if let Some(p) = c.v.into_iter().next() {
                    match self.reglages.epingles.iter().position(|e| chemins::meme(e, &p)) {
                        Some(n) => drop(self.reglages.epingles.remove(n)),
                        None => self.reglages.epingles.push(p),
                    }
                    self.garder();
                    self.tout();
                }
            }
            _ => {}
        }
    }
    /// Le vrai menu de Windows, à cet endroit de l'écran, ou une de ses actions tout de suite.
    pub fn menu_de_windows(&mut self, x: i32, y: i32, etendu: bool, verbe: &str) {
        // Un seul menu à la fois.
        self.fermer_menu();
        let Some(clic) = self.clic_pour_windows(x, y, etendu, verbe) else { return };
        let c = Clique { montre: verbe.is_empty(), ..self.clique() };
        let id = self.attendre_menu(c);
        self.apres.push(Apres::Aide(Demande::Menu { id, clic }));
    }
    /// Ce qui est choisi, dit comme Windows le comprend. Rien de choisi : le dossier lui-même.
    pub fn clic_pour_windows(&mut self, x: i32, y: i32, etendu: bool, verbe: &str) -> Option<Clic> {
        let o = self.onglet();
        if o.lieu.corbeille() {
            return None;
        }
        let v = o.choisis();
        let un_dossier = v.len() == 1 && o.liste.v[v[0] as usize].dossier();
        let (dossier, noms) = match (&o.lieu, v.first()) {
            (Lieu::Dossier(p), None) => (p.clone(), vec![]),
            (_, None) => return None,
            (_, Some(premier)) => {
                let p = o.liste.chemin(*premier);
                match p.parent() {
                    // Un disque : seul, il n'a pas de dossier au-dessus.
                    None => (PathBuf::new(), vec![p.into_os_string()]),
                    Some(d) if o.liste.sorte == Sorte::Accueil => (d.to_path_buf(), p.file_name().map(Into::into).into_iter().collect()),
                    // Dans une recherche, Windows ne sait faire un menu que pour des éléments du même dossier.
                    Some(d) => {
                        let meme: Vec<_> = v.iter().filter(|i| o.liste.dossier_de(**i) == d).map(|i| o.liste.nom_brut(*i).into()).collect();
                        if meme.len() < v.len() {
                            self.dire(t("Ces éléments ne sont pas dans le même dossier : choisis-en un seul pour avoir le menu.").into(), false);
                            return None;
                        }
                        (d.to_path_buf(), meme)
                    }
                }
            }
        };
        let epingle = un_dossier && self.reglages.epingles.iter().any(|e| chemins::meme(e, &o.liste.chemin(v[0])));
        Some(Clic { fenetre: self.f.0 as isize, x, y, dossier, noms, etendu, verbe: verbe.into(), un_dossier, epingle })
    }

    // ----------------------------------------------------------------- L'aperçu ------
    pub fn regarder_apercu(&mut self) {
        let o = self.onglet();
        let quoi = o.seul().filter(|_| self.reglages.apercu && o.liste.sorte != Sorte::Accueil);
        let neuf = quoi.map(|i| (o.liste.chemin(i), o.liste.v[i as usize].date));
        if neuf == self.apercu.chemin {
            return;
        }
        let texte = quoi.filter(|i| {
            let e = &o.liste.v[*i as usize];
            !e.dossier() && !e.en_ligne() && TEXTES.contains(&o.liste.ext(*i))
        });
        self.apercu = Apercu { chemin: neuf, texte: String::new() };
        if let (Some(_), Some((p, _))) = (texte, &self.apercu.chemin) {
            let (p, m) = (p.clone(), self.messager.clone());
            fil(move || {
                if let Some(s) = debut_de_texte(&p) {
                    m.dire(Nouvelle::Texte(p, s));
                }
            });
        }
    }

    // ------------------------------------------------------------------ Le clavier ------
    /// Rend vrai si la touche a servi.
    pub fn clavier(&mut self, v: VIRTUAL_KEY, a: Avec) -> bool {
        let lettre = |c: char| v.0 == c as u16;
        if let Some(q) = &mut self.question {
            let (sur_oui, prete) = (q.sur_oui, q.prete());
            match v {
                VK_TAB | VK_LEFT | VK_RIGHT if prete => {
                    q.sur_oui = !sur_oui;
                    self.tout();
                }
                VK_RETURN if prete => self.faire(Geste::Reponse(sur_oui)),
                VK_ESCAPE if prete => self.faire(Geste::Reponse(false)),
                _ => {}
            }
            return true;
        }
        if self.menu.is_some() {
            self.menu_touche(v, a);
            return true;
        }
        if a.alt {
            match v {
                VK_LEFT => self.historique(true),
                VK_RIGHT => self.historique(false),
                VK_UP => self.monter(),
                VK_RETURN => self.verbe("properties"),
                _ if lettre('D') => self.faire(Geste::Adresse),
                _ if lettre('P') => self.faire(Geste::Apercu),
                _ => return false,
            }
            return true;
        }
        if a.ctrl {
            let n = self.onglets.len();
            match v {
                VK_TAB => self.choisir_onglet(if a.maj { (self.ici + n - 1) % n } else { (self.ici + 1) % n }),
                VK_NEXT => self.choisir_onglet((self.ici + 1) % n),
                VK_PRIOR => self.choisir_onglet((self.ici + n - 1) % n),
                VK_F4 => self.fermer_onglet(self.ici),
                _ if lettre('N') && a.maj => self.faire(Geste::NouveauDossier),
                _ if lettre('T') || lettre('N') => {
                    let l = if lettre('N') { self.onglet().lieu.clone() } else { Lieu::Accueil };
                    self.ouvrir_onglet(l, true);
                }
                _ if lettre('W') => self.fermer_onglet(self.ici),
                _ if lettre('L') => self.faire(Geste::Adresse),
                _ if lettre('F') || lettre('E') => self.faire(Geste::Chercher),
                _ if lettre('R') => self.faire(Geste::Relire),
                _ if lettre('A') => self.tout_choisir(),
                _ if lettre('C') || v == VK_INSERT => self.verbe("copy"),
                _ if lettre('X') => self.verbe("cut"),
                _ if lettre('V') => self.verbe("coller"),
                _ if lettre('Z') => self.defaire(false),
                _ if lettre('Y') => self.defaire(true),
                _ if lettre('H') => self.faire(Geste::Caches),
                _ if lettre('D') => self.jeter(false),
                VK_DELETE if a.maj => self.faire(Geste::Vider),
                _ if (0x31..=0x39).contains(&v.0) => {
                    let i = v.0 as usize - 0x31;
                    self.choisir_onglet(if i == 8 { n - 1 } else { i });
                }
                VK_SPACE => {
                    let f = self.onglet().foyer;
                    self.choisir(f, Avec { ctrl: true, ..Default::default() });
                }
                VK_UP => self.bouger(Sens::Haut, a),
                VK_DOWN => self.bouger(Sens::Bas, a),
                VK_LEFT => self.bouger(Sens::Gauche, a),
                VK_RIGHT => self.bouger(Sens::Droite, a),
                VK_HOME => self.bouger(Sens::Debut, a),
                VK_END => self.bouger(Sens::Fin, a),
                VK_RETURN => self.ouvrir_choisis(true),
                _ => return false,
            }
            return true;
        }
        match v {
            VK_UP => self.bouger(Sens::Haut, a),
            VK_DOWN => self.bouger(Sens::Bas, a),
            VK_LEFT => self.bouger(Sens::Gauche, a),
            VK_RIGHT => self.bouger(Sens::Droite, a),
            VK_HOME => self.bouger(Sens::Debut, a),
            VK_END => self.bouger(Sens::Fin, a),
            VK_PRIOR => self.bouger(Sens::PageHaut, a),
            VK_NEXT => self.bouger(Sens::PageBas, a),
            VK_RETURN => self.ouvrir_choisis(false),
            VK_BACK => self.historique(true),
            VK_DELETE => self.jeter(a.maj),
            VK_INSERT if a.maj => self.verbe("coller"),
            VK_F2 => self.verbe("rename"),
            VK_F3 => self.faire(Geste::Chercher),
            VK_F4 | VK_F6 => self.faire(Geste::Adresse),
            VK_F5 => self.faire(Geste::Relire),
            VK_ESCAPE => {
                if std::mem::take(&mut self.options) || self.bulle.take().is_some() {
                    self.tout();
                } else if !self.coupes.0.is_empty() {
                    // Plus pâles, donc plus coupés pour les autres programmes non plus.
                    self.coupes.0.clear();
                    self.apres.push(Apres::OublierCoupe(self.coupes.1));
                    self.tout();
                } else {
                    self.rien_choisir();
                }
            }
            _ => return false,
        }
        true
    }
    /// Ce qui a été écrit dans un champ, validé.
    pub fn champ_valide(&mut self, quoi: QuelChamp, element: Option<PathBuf>, s: &str) {
        match quoi {
            QuelChamp::Adresse if crate::corbeille::est_elle(s.as_ref()) => self.aller(Lieu::Corbeille(String::new())),
            QuelChamp::Adresse => match chemins::compris(s) {
                Some(p) => self.aller(Lieu::Dossier(p)),
                None if s.trim().is_empty() => {}
                None => self.dire(tf("« %1 » n'est pas un chemin. Il commence par un disque, comme C:\\, ou par \\\\serveur\\dossier.", &[&s.trim()]), false),
            },
            QuelChamp::Recherche => self.lancer_recherche(s),
            QuelChamp::Nom => {
                let Some(p) = element else { return };
                if p.file_name().is_some_and(|n| n.to_string_lossy() == s) {
                    return;
                }
                // Les espaces oubliées autour d'un nom n'y entrent pas, comme dans l'Explorateur.
                let n = s.trim_start().trim_end_matches([' ', '.']);
                match chemins::nom_refuse(n) {
                    Some(raison) => self.dire(raison.into(), false),
                    None => drop(self.operer(Op::Renommer { chemin: p, nom: n.into() })),
                }
            }
        }
    }
    pub fn lancer_recherche(&mut self, s: &str) {
        self.minuteur(T_CHERCHE, 0);
        if self.onglet().lieu.corbeille() {
            let neuf = Lieu::Corbeille(s.trim().into());
            if self.onglet().lieu != neuf {
                self.aller(neuf);
            }
            return;
        }
        let Some(d) = self.onglet().lieu.dossier().map(|p| p.to_path_buf()) else { return };
        let s = s.trim();
        if chercher::Mots::de(s).vide() {
            if matches!(self.onglet().lieu, Lieu::Recherche(..)) {
                self.aller(Lieu::Dossier(d));
            }
        } else if self.onglet().lieu != Lieu::Recherche(d.clone(), s.into()) {
            self.aller(Lieu::Recherche(d, s.into()));
        }
    }
}
/// Les premières lignes d'un fichier de texte. `None` : ce n'en est pas un.
pub fn debut_de_texte(p: &std::path::Path) -> Option<String> {
    use std::io::Read;
    use std::os::windows::ffi::OsStringExt;
    let c = chemins::long(p);
    let mut o = vec![];
    std::fs::File::open(PathBuf::from(std::ffi::OsString::from_wide(&c[..c.len() - 1]))).ok()?.take(24 << 10).read_to_end(&mut o).ok()?;
    let large = |o: &[u8], f: fn([u8; 2]) -> u16| String::from_utf16_lossy(&o.chunks_exact(2).map(|c| f([c[0], c[1]])).collect::<Vec<_>>());
    let s = match &o[..] {
        [0xff, 0xfe, r @ ..] => large(r, u16::from_le_bytes),
        [0xfe, 0xff, r @ ..] => large(r, u16::from_be_bytes),
        o if o.contains(&0) => return None,
        o => match std::str::from_utf8(o.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(o)) {
            Ok(s) => s.into(),
            // Coupé au milieu d'une lettre, à la fin du morceau lu.
            Err(e) if e.error_len().is_none() => String::from_utf8_lossy(&o[..e.valid_up_to()]).into_owned(),
            // L'ancienne façon d'écrire de Windows : une lettre par octet.
            Err(_) => o.iter().map(|c| *c as char).collect(),
        },
    };
    Some(s.lines().take(400).map(|l| l.replace('\t', "    ")).collect::<Vec<_>>().join("\n"))
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::liste::essais::Bac;
    use crate::reglages::Reglages;
    use std::sync::mpsc::Receiver;
    use windows::Win32::Foundation::HWND;

    /// Une fenêtre sans fenêtre : tout le reste est vrai. Les demandes à l'aide ne partent pas.
    fn appli(lieu: &std::path::Path) -> (Appli, Receiver<Nouvelle>) {
        let (m, r) = Messager::nouveau(HWND::default());
        let mut a = Appli::nouvelle(HWND::default(), 1.0, std::env::temp_dir().join("opti-dossiers-rien"), Reglages { caches: Some(false), ..Default::default() }, m, vec![]).unwrap();
        a.ouvrir_onglet(Lieu::Dossier(lieu.into()), true);
        attendre(&mut a, &r);
        (a, r)
    }
    fn attendre(a: &mut Appli, r: &Receiver<Nouvelle>) {
        let fin = Instant::now() + Duration::from_secs(10);
        while matches!(a.onglet().etat, Etat::Lecture(_)) {
            assert!(Instant::now() < fin, "la lecture ne finit pas");
            if let Ok(n) = r.recv_timeout(Duration::from_millis(200)) {
                a.recevoir(n);
            }
        }
        a.mesurer();
    }
    fn choisis(a: &Appli) -> Vec<String> {
        a.onglet().choisis().iter().map(|i| a.onglet().liste.nom(*i).into_owned()).collect()
    }
    const RIEN: Avec = Avec { ctrl: false, maj: false, alt: false };
    const CTRL: Avec = Avec { ctrl: true, maj: false, alt: false };
    const MAJ: Avec = Avec { ctrl: false, maj: true, alt: false };
    const ALT: Avec = Avec { ctrl: false, maj: false, alt: true };
    fn bac(nom: &str) -> Bac {
        let b = Bac::new(nom);
        for n in ["a.txt", "b.txt", "banane.txt", "c.txt", "sous/deux.txt"] {
            b.fichier(n, b"bonjour");
        }
        b
    }
    #[test]
    fn choisir_au_clavier() {
        let b = bac("clavier");
        let (mut a, _r) = appli(&b.0);
        assert_eq!(a.onglet().ordre.len(), 5);
        a.clavier(VK_DOWN, RIEN);
        assert_eq!(choisis(&a), ["sous"], "la première flèche choisit le premier");
        a.clavier(VK_DOWN, RIEN);
        a.clavier(VK_DOWN, MAJ);
        assert_eq!(choisis(&a), ["a.txt", "b.txt"]);
        a.clavier(VK_END, MAJ);
        a.clavier(VK_UP, MAJ);
        assert_eq!(choisis(&a), ["a.txt", "b.txt", "banane.txt"]);
        a.clavier(VK_UP, CTRL);
        a.clavier(VK_UP, CTRL);
        a.clavier(VK_SPACE, CTRL);
        assert_eq!(choisis(&a), ["b.txt", "banane.txt"], "Ctrl + Espace retire celui où l'on est");
        a.clavier(VIRTUAL_KEY(b'A' as u16), CTRL);
        assert_eq!(a.onglet().choix.n, 5);
        a.clavier(VK_ESCAPE, RIEN);
        assert_eq!(a.onglet().choix.n, 0);
        let taper = |a: &mut Appli, s: &str| s.encode_utf16().for_each(|c| a.frapper(&[c]));
        taper(&mut a, "ba");
        assert_eq!(choisis(&a), ["banane.txt"]);
        a.frappe.1 = None;
        taper(&mut a, "bb");
        assert_eq!(choisis(&a), ["banane.txt"], "la même lettre passe de l'un à l'autre");
    }
    #[test]
    fn aller_et_revenir() {
        let b = bac("historique");
        let (mut a, r) = appli(&b.0);
        a.clavier(VK_HOME, RIEN);
        a.clavier(VK_RETURN, RIEN);
        attendre(&mut a, &r);
        assert_eq!((a.onglet().lieu.clone(), a.onglet().ordre.len()), (Lieu::Dossier(b.0.join("sous")), 1));
        a.clavier(VK_UP, ALT);
        attendre(&mut a, &r);
        assert_eq!((a.onglet().lieu.clone(), choisis(&a)), (Lieu::Dossier(b.0.clone()), vec!["sous".to_string()]), "on voit d'où l'on vient");
        a.clavier(VK_LEFT, ALT);
        attendre(&mut a, &r);
        a.clavier(VK_LEFT, ALT);
        attendre(&mut a, &r);
        assert_eq!((a.onglet().lieu.clone(), a.onglet().passe.len(), a.onglet().futur.len()), (Lieu::Dossier(b.0.clone()), 0, 2));
        a.clavier(VK_RIGHT, ALT);
        attendre(&mut a, &r);
        assert_eq!(a.onglet().lieu, Lieu::Dossier(b.0.join("sous")));
        // Un fichier donné comme un dossier : le sien s'ouvre, et il est choisi.
        a.champ_valide(QuelChamp::Adresse, None, &format!("\"{}\"", b.0.join("c.txt").display()));
        attendre(&mut a, &r);
        assert_eq!((a.onglet().lieu.clone(), choisis(&a)), (Lieu::Dossier(b.0.clone()), vec!["c.txt".to_string()]));
        a.champ_valide(QuelChamp::Adresse, None, "n'importe quoi");
        assert!(a.bulle.is_some());
        a.champ_valide(QuelChamp::Adresse, None, &b.0.join("absent").display().to_string());
        attendre(&mut a, &r);
        assert!(matches!(a.onglet().etat, Etat::Souci(crate::liste::Souci::Introuvable)));
    }
    #[test]
    fn onglets_et_changements() {
        let b = bac("onglets");
        let (mut a, r) = appli(&b.0);
        a.clavier(VK_END, RIEN);
        a.clavier(VIRTUAL_KEY(b'T' as u16), CTRL);
        assert_eq!((a.onglets.len(), a.ici, a.onglet().lieu.clone()), (2, 1, Lieu::Accueil));
        assert!(!a.onglet().ordre.is_empty() && a.onglets[0].liste.v.is_empty(), "l'onglet derrière ne garde rien");
        // Pendant ce temps, un fichier arrive.
        b.fichier("aa.txt", b"x");
        a.clavier(VK_TAB, CTRL);
        a.onglet_mut().etat = Etat::Lecture(Instant::now());
        attendre(&mut a, &r);
        assert_eq!((a.onglet().ordre.len(), choisis(&a)), (6, vec!["c.txt".to_string()]), "relu, et le choix est resté");
        a.relire();
        a.onglet_mut().etat = Etat::Lecture(Instant::now());
        std::fs::remove_file(b.0.join("a.txt")).unwrap();
        attendre(&mut a, &r);
        assert_eq!(choisis(&a), ["c.txt"]);
        a.fermer_onglet(1);
        assert_eq!((a.onglets.len(), a.ici), (1, 0));
        a.fermer_onglet(0);
        assert!(a.apres.iter().any(|x| matches!(x, Apres::Fermer)));
    }
    #[test]
    fn chercher_et_revenir() {
        let b = bac("recherche");
        let (mut a, r) = appli(&b.0);
        a.lancer_recherche("deux");
        a.lancer_recherche("deu");
        attendre(&mut a, &r);
        assert_eq!((a.onglet().ordre.len(), a.onglet().liste.chemin(0), a.onglet().passe.len()), (1, b.0.join("sous\\deux.txt"), 1));
        a.lancer_recherche(" ");
        attendre(&mut a, &r);
        assert_eq!(a.onglet().lieu, Lieu::Dossier(b.0.clone()));
    }
    /// Fait ce que l'aide aurait fait, dans le dossier de l'essai, et rend la réponse.
    fn aider(a: &mut Appli) {
        use crate::lien::Reponse;
        for d in std::mem::take(&mut a.demandes) {
            if let Demande::Operation { id, op } = d {
                let bilan = crate::operations::faire(&op, &crate::operations::essais::rien);
                a.recevoir(Nouvelle::Aide(a.aide.tour, Some(Reponse::Operation { id, bilan })));
            }
        }
    }
    /// Le temps qu'une question soit prête à recevoir sa réponse.
    fn lire_la_question(a: &mut Appli) {
        a.question.as_mut().unwrap().depuis -= Duration::from_secs(1);
    }
    fn a_moi(nom: &str) -> Bac {
        let b = crate::operations::essais::bac(nom);
        for n in ["a.txt", "b.txt", "c.txt", "sous/deux.txt", "autre/deux.txt"] {
            b.fichier(n, b"bonjour");
        }
        b
    }
    #[test]
    fn supprimer_demande() {
        let b = a_moi("question");
        let (mut a, _r) = appli(&b.0);
        a.clavier(VK_END, RIEN);
        a.clavier(VK_DELETE, MAJ);
        // Une autre question arrive avant qu'elle ait sa réponse : elle attend son tour.
        a.clavier(VK_UP, RIEN);
        a.clavier(VK_DELETE, MAJ);
        aider(&mut a);
        let q = a.question.as_ref().unwrap();
        assert!(q.danger && !q.sur_oui && q.texte.contains("c.txt") && !q.texte.contains("b.txt"));
        a.clavier(VK_RETURN, RIEN);
        assert!(a.question.as_ref().is_some_and(|q| q.texte.contains("c.txt")), "une touche déjà partie ne répond pas");
        lire_la_question(&mut a);
        a.clavier(VK_RETURN, RIEN);
        assert!(a.demandes.is_empty() && a.question.as_ref().is_some_and(|q| q.texte.contains("b.txt")), "Entrée tout seul ne supprime pas");
        lire_la_question(&mut a);
        a.clavier(VK_TAB, RIEN);
        a.clavier(VK_RETURN, RIEN);
        aider(&mut a);
        assert!(a.question.is_none() && b.0.join("c.txt").is_file() && !b.0.join("b.txt").exists() && !a.peut_annuler());
    }
    #[test]
    fn annuler_reste_a_faire() {
        let b = a_moi("annuler-geste");
        let (mut a, r) = appli(&b.0);
        a.faire(Geste::NouveauDossier);
        aider(&mut a);
        a.onglet_mut().etat = Etat::Lecture(Instant::now());
        attendre(&mut a, &r);
        let neuf = b.0.join("Nouveau dossier");
        assert!(neuf.is_dir() && a.peut_annuler());
        std::thread::sleep(Duration::from_millis(30));
        std::fs::write(neuf.join("important.txt"), b"x").unwrap();
        for (oui, reste) in [(false, true), (true, false)] {
            a.clavier(VIRTUAL_KEY(b'Z' as u16), CTRL);
            aider(&mut a);
            assert!(a.question.as_ref().is_some_and(|q| q.texte.contains("Nouveau dossier")));
            a.faire(Geste::Reponse(oui));
            aider(&mut a);
            assert_eq!((neuf.is_dir(), a.peut_annuler()), (reste, reste), "non : rien ne bouge, et cela reste à annuler");
        }
    }
    #[test]
    fn une_etape_impossible_ne_barre_pas_les_autres() {
        use std::os::windows::fs::OpenOptionsExt;
        let b = a_moi("barrage");
        let (mut a, _r) = appli(&b.0);
        for (de, vers) in [("a.txt", "un.txt"), ("b.txt", "deux.txt")] {
            a.operer(Op::Renommer { chemin: b.0.join(de), nom: vers.into() });
            aider(&mut a);
        }
        let _tenu = std::fs::OpenOptions::new().read(true).share_mode(1).open(b.0.join("deux.txt")).unwrap();
        for _ in 0..3 {
            a.clavier(VIRTUAL_KEY(b'Z' as u16), CTRL);
            aider(&mut a);
        }
        assert!(b.0.join("deux.txt").is_file() && b.0.join("a.txt").is_file() && !a.peut_annuler());
    }
    #[test]
    fn un_nom_en_cours_passe_avant_une_question() {
        let b = a_moi("nom-question");
        let (mut a, _r) = appli(&b.0);
        a.clavier(VK_END, RIEN);
        a.clavier(VK_DELETE, MAJ);
        a.champ = Some(Champ { quoi: QuelChamp::Nom, fenetre: HWND::default(), element: None });
        aider(&mut a);
        assert!(a.question.is_none());
        a.champ = None;
        a.question_suivante();
        a.clavier(VK_LEFT, RIEN);
        assert!(a.question.as_ref().is_some_and(|q| !q.sur_oui), "une flèche déjà partie ne choisit pas « oui »");
    }
    const ECRAN: [i32; 4] = [0, 0, 1920, 1032];
    fn lignes_de(a: &Appli, n: usize) -> Vec<String> {
        a.menu.as_ref().unwrap().niveaux[n].lignes.iter().map(|l| l.texte.clone()).collect()
    }
    fn demande(a: &mut Appli) -> Vec<Demande> {
        std::mem::take(&mut a.apres).into_iter().filter_map(|x| if let Apres::Aide(d) = x { Some(d) } else { None }).collect()
    }
    fn ligne(texte: &str, commande: u32, sous: u32) -> crate::lien::LigneWin {
        crate::lien::LigneWin { texte: texte.into(), commande, sous, ..Default::default() }
    }
    #[test]
    fn menu_essentiel() {
        let b = a_moi("menu-essentiel");
        let (mut a, _r) = appli(&b.0);
        a.apres.clear();
        // Dans le vide.
        a.ouvrir_menu((100, 100), ECRAN, false, false);
        assert!(lignes_de(&a, 0).iter().any(|t| t == "Nouveau") && !lignes_de(&a, 0).iter().any(|t| t == "Couper"));
        assert!(demande(&mut a).is_empty(), "rien n'est demandé à l'aide pour l'essentiel");
        // Sur un fichier : « Renommer » ouvre le nom, et le menu n'est plus là.
        a.fermer_menu();
        a.clavier(VK_END, RIEN);
        a.apres.clear();
        a.ouvrir_menu((100, 100), ECRAN, false, true);
        assert!(demande(&mut a).is_empty());
        let n = lignes_de(&a, 0).iter().position(|t| t == "Renommer").unwrap();
        a.activer(0, n, true);
        assert!(a.menu.is_none() && a.apres.iter().any(|x| matches!(x, Apres::Editer(QuelChamp::Nom))));
        // « Supprimer » passe par nos opérations.
        a.ouvrir_menu((100, 100), ECRAN, false, true);
        let n = lignes_de(&a, 0).iter().position(|t| t == "Supprimer").unwrap();
        a.demandes.clear();
        a.activer(0, n, true);
        assert!(matches!(&a.demandes[..], [Demande::Operation { op: Op::Jeter { v, sur: false }, .. }] if *v == [b.0.join("c.txt")]));
    }
    #[test]
    fn menu_au_clavier() {
        let b = a_moi("menu-clavier");
        let (mut a, _r) = appli(&b.0);
        a.clavier(VK_END, RIEN);
        a.ouvrir_menu((100, 100), ECRAN, false, true);
        let sur = |a: &Appli| a.menu.as_ref().and_then(|m| m.niveaux.last().and_then(|n| n.sur.map(|i| n.lignes[i].texte.clone())));
        assert_eq!(sur(&a).as_deref(), Some("Ouvrir"));
        a.clavier(VK_UP, RIEN);
        assert_eq!(sur(&a).as_deref(), Some("Afficher plus d'options"), "de la première à la dernière");
        a.frapper(&[b'r' as u16]);
        assert_eq!(sur(&a).as_deref(), Some("Renommer"), "une lettre choisit sans lancer");
        // La liste derrière ne bouge pas, et un raccourci n'y fait rien.
        a.demandes.clear();
        a.clavier(VK_DELETE, RIEN);
        a.clavier(VIRTUAL_KEY(b'A' as u16), CTRL);
        assert!(a.menu.is_some() && a.demandes.is_empty() && choisis(&a) == ["c.txt"]);
        a.clavier(VK_ESCAPE, RIEN);
        assert!(a.menu.is_none() && choisis(&a) == ["c.txt"]);
        // Dans le vide : un sous-menu à nous, puis retour.
        a.rien_choisir();
        a.ouvrir_menu((100, 100), ECRAN, false, true);
        a.frapper(&[b't' as u16]);
        a.clavier(VK_RIGHT, RIEN);
        assert_eq!(sur(&a).as_deref(), Some("Nom"));
        a.clavier(VK_ESCAPE, RIEN);
        assert_eq!((a.menu.as_ref().unwrap().niveaux.len(), sur(&a).as_deref()), (1, Some("Trier par")));
    }
    #[test]
    fn menu_complet() {
        use crate::lien::{Quoi, Reponse};
        let b = a_moi("menu-complet");
        let (mut a, _r) = appli(&b.0);
        a.clavier(VK_END, RIEN);
        a.apres.clear();
        a.ouvrir_menu((100, 100), ECRAN, true, false);
        let [Demande::Lister { id, quoi: Quoi::Tout, .. }] = demande(&mut a)[..] else { panic!("Majuscule demande tout de suite le menu complet") };
        assert!(lignes_de(&a, 0).is_empty());
        let git = crate::lien::LigneWin { dessous: vec![ligne("GUI", 5, 0), ligne("Bash", 6, 0)], ..ligne("Git", 0, 0) };
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 0, manque: true, lignes: vec![ligne("", 0, 0), crate::lien::LigneWin { fort: true, ..ligne("Ouvrir", 1, 0) }, git, ligne("Envoyer vers", 0, 3)] })));
        assert_eq!(lignes_de(&a, 0), ["Ouvrir", "Épingler", "Git", "Envoyer vers", "", "Menu de Windows"], "ce qui manque reste dans le menu de Windows");
        // Un sous-menu de Windows est demandé quand on l'ouvre, une seule fois.
        a.activer(0, 3, true);
        assert!(matches!(demande(&mut a)[..], [Demande::Deplier { id: i, sous: 3 }] if i == id));
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 3, manque: false, lignes: vec![ligne("Bureau", 9, 0)] })));
        assert_eq!(lignes_de(&a, 1), ["Bureau"]);
        a.activer(0, 2, true);
        a.activer(0, 3, true);
        assert!(demande(&mut a).is_empty());
        // Le programme réuni se lance dans l'aide, avant que les autres menus se ferment.
        a.activer(0, 2, true);
        a.activer(1, 1, true);
        assert!(a.menu.is_none() && a.attendue(id));
        assert!(matches!(demande(&mut a)[..], [Demande::Choisir { id: i, commande: 6 }] if i == id));
        // Un menu fermé pendant qu'il se lit : la réponse ne le rouvre pas.
        a.ouvrir_menu((100, 100), ECRAN, true, false);
        let [Demande::Lister { id, .. }] = demande(&mut a)[..] else { panic!() };
        a.clavier(VK_ESCAPE, RIEN);
        assert!(matches!(demande(&mut a)[..], [Demande::FermerMenu]));
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 0, manque: false, lignes: vec![ligne("x", 1, 0)] })));
        assert!(a.menu.is_none());
        // Un programme fait tomber la lecture : l'essentiel est là quand même.
        a.ouvrir_menu((100, 100), ECRAN, true, false);
        let [Demande::Lister { id, .. }] = demande(&mut a)[..] else { panic!() };
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Menu { id, verbe: String::new() })));
        assert!(lignes_de(&a, 0).iter().any(|t| t == "Renommer") && a.bulle.is_some());
    }
    #[test]
    fn menu_epingler() {
        use crate::lien::{LigneWin, Quoi, Reponse};
        let b = a_moi("menu-epingler");
        b.fichier("programme.exe", b"");
        let (mut a, _r) = appli(&b.0);
        let win = |texte: &str, verbe: &str, commande: u32| LigneWin { verbe: verbe.into(), ..ligne(texte, commande, 0) };
        let montre = |a: &Appli, n: usize| -> Vec<(String, String, bool)> { a.menu.as_ref().unwrap().niveaux[n].lignes.iter().map(|l| (l.texte.clone(), l.touche.clone(), l.permis)).collect() };
        let sur = |a: &mut Appli, nom: &str| {
            let pos = (0..a.onglet().ordre.len()).find(|p| a.onglet().liste.nom(a.onglet().ordre[*p]) == nom).unwrap();
            a.choisir(pos, RIEN);
            a.apres.clear();
            a.ouvrir_menu((100, 100), ECRAN, false, false);
            assert!(demande(a).is_empty(), "rien n'est lu avant que la flèche soit ouverte");
            let n = lignes_de(a, 0).iter().position(|t| t == "Épingler").unwrap();
            a.activer(0, n, true);
            let [Demande::Lister { id, quoi: Quoi::Epingler, .. }] = demande(a)[..] else { panic!() };
            id
        };
        // Un dossier : la nôtre tout de suite, les autres quand Windows a répondu.
        let id = sur(&mut a, "sous");
        assert_eq!(montre(&a, 1).iter().map(|l| l.2).collect::<Vec<_>>(), [true, false, false]);
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 0, manque: false, lignes: vec![win("Épingler au menu", "pintostartscreen", 1)] })));
        let v = montre(&a, 1);
        assert_eq!(v.iter().map(|l| (l.0.as_str(), l.1.as_str(), l.2)).collect::<Vec<_>>(), [("À l'accès rapide", "", true), ("À la barre des tâches", "Programmes seulement", false), ("Au menu Démarrer", "", true)]);
        // La bonne commande part dans l'aide.
        a.activer(1, 1, true);
        assert!(demande(&mut a).is_empty(), "une ligne grisée ne fait rien");
        a.activer(1, 2, true);
        assert!(matches!(demande(&mut a)[..], [Demande::Choisir { id: i, commande: 1 }] if i == id));
        // La nôtre, puis son contraire.
        for (avant, apres) in [("À l'accès rapide", 1), ("Retirer de l'accès rapide", 0)] {
            sur(&mut a, "sous");
            assert_eq!(montre(&a, 1)[0].0, avant);
            a.activer(1, 0, true);
            assert_eq!(a.reglages.epingles.len(), apres);
        }
        // Un programme, si Windows proposait la barre et l'avait déjà au menu Démarrer.
        let id = sur(&mut a, "programme.exe");
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 0, manque: false, lignes: vec![win("x", "unpinfromstartscreen", 1), win("y", "taskbarpin", 0x4001)] })));
        let v = montre(&a, 1);
        assert_eq!(v.iter().map(|l| (l.0.as_str(), l.1.as_str(), l.2)).collect::<Vec<_>>(), [("À l'accès rapide", "Dossiers seulement", false), ("À la barre des tâches", "", true), ("Retirer du menu Démarrer", "", true)]);
        a.activer(1, 1, true);
        assert!(matches!(demande(&mut a)[..], [Demande::Choisir { commande: 0x4001, .. }]));
        let id = sur(&mut a, "programme.exe");
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 0, manque: false, lignes: vec![] })));
        assert_eq!((montre(&a, 1)[1].1.as_str(), montre(&a, 1)[2].1.as_str()), ("Réservé à l'Explorateur de Windows", "Non proposé par Windows"));
        a.fermer_menu();
        demande(&mut a);
        // Dans le menu complet : une seule ligne, à la place de la première de Windows.
        a.ouvrir_menu((100, 100), ECRAN, true, false);
        let [Demande::Lister { id, .. }] = demande(&mut a)[..] else { panic!() };
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Lignes { id, sous: 0, manque: false, lignes: vec![win("Ouvrir", "open", 1), win("Épingler à l'accès rapide", "pintohome", 2), win("Code", "", 3), win("Épingler au menu", "pintostartscreen", 4), win("Favoris", "pintohomefile", 5)] })));
        assert_eq!(lignes_de(&a, 0), ["Ouvrir", "Épingler", "Code", "Favoris"]);
        a.activer(0, 1, true);
        assert!(demande(&mut a).is_empty(), "déjà lu");
        a.activer(1, 2, true);
        assert!(matches!(demande(&mut a)[..], [Demande::Choisir { id: i, commande: 4 }] if i == id));
    }
    #[test]
    fn menu_ferme_avec_le_reste() {
        let b = a_moi("menu-ferme");
        let (mut a, r) = appli(&b.0);
        for quoi in 0..4 {
            a.ouvrir_menu((100, 100), ECRAN, false, false);
            assert!(a.menu.is_some());
            match quoi {
                0 => a.aller(Lieu::Dossier(b.0.join("sous"))),
                1 => a.historique(true),
                2 => a.ouvrir_onglet(Lieu::Accueil, true),
                _ => a.choisir_onglet(0),
            }
            assert!(a.menu.is_none(), "cas {quoi}");
            attendre(&mut a, &r);
        }
    }
    #[test]
    fn cree_par_windows() {
        use crate::lien::Reponse;
        let b = a_moi("menu-neuf");
        let (mut a, _r) = appli(&b.0);
        let c = a.clique();
        let p = b.fichier("Nouveau.txt", b"");
        let id = a.attendre_menu(c);
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Menu { id, verbe: format!("neuf:{}", p.display()) })));
        assert!(a.peut_annuler());
        a.demandes.clear();
        a.defaire(false);
        assert!(matches!(&a.demandes[..], [Demande::Operation { op: Op::Annuler { v, .. }, .. }] if *v == [crate::operations::Trace::Cree(p)]));
    }
    #[test]
    fn menu_et_choix() {
        use crate::lien::Reponse;
        let b = a_moi("menu-choix");
        let (mut a, r) = appli(&b.0);
        // Clic droit sur « sous », puis un autre choix avant que le menu réponde.
        a.clavier(VK_HOME, RIEN);
        a.clavier(VK_DOWN, RIEN);
        assert_eq!(choisis(&a), ["sous"]);
        let ouvrir = |a: &mut Appli| {
            a.apres.clear();
            a.menu_de_windows(0, 0, false, "");
            a.apres.iter().find_map(|x| if let Apres::Aide(Demande::Menu { id, .. }) = x { Some(*id) } else { None }).unwrap()
        };
        let id = ouvrir(&mut a);
        a.clavier(VK_END, RIEN);
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Menu { id, verbe: "paste".into() })));
        assert!(a.apres.iter().any(|x| matches!(x, Apres::Coller(d) if *d == b.0.join("sous"))), "collé dans le dossier du menu");
        a.clavier(VIRTUAL_KEY(b'V' as u16), CTRL);
        assert!(a.apres.iter().any(|x| matches!(x, Apres::Coller(d) if *d == b.0)), "au clavier, dans le dossier montré");
        let id = ouvrir(&mut a);
        a.clavier(VK_HOME, RIEN);
        a.recevoir(Nouvelle::Aide(0, Some(Reponse::Menu { id, verbe: "delete".into() })));
        assert!(matches!(&a.demandes[..], [Demande::Operation { op: Op::Jeter { v, .. }, .. }] if *v == [b.0.join("c.txt")]), "celui du menu, pas celui d'après");
        // Pendant ce temps la personne a choisi « a.txt » : il le reste.
        a.demandes.clear();
        a.operer(Op::Copier { v: vec![b.0.join("sous\\deux.txt")], vers: b.0.clone() });
        a.choisir(2, RIEN);
        let avant = choisis(&a);
        aider(&mut a);
        a.onglet_mut().etat = Etat::Lecture(Instant::now());
        attendre(&mut a, &r);
        assert_eq!((avant, a.onglet().ordre.len()), (choisis(&a), 6));
    }
    #[test]
    fn recherche_qui_suit() {
        let b = a_moi("suivre");
        let (mut a, r) = appli(&b.0);
        a.lancer_recherche("deux");
        attendre(&mut a, &r);
        assert_eq!(a.onglet().ordre.len(), 2);
        a.clavier(VK_HOME, RIEN);
        let vu = a.onglet().chemins_choisis();
        // Aller voir ailleurs et revenir : un seul reste choisi, pas tous ceux du même nom.
        a.aller(Lieu::Dossier(b.0.join("sous")));
        attendre(&mut a, &r);
        a.historique(true);
        attendre(&mut a, &r);
        assert_eq!(a.onglet().chemins_choisis(), vu);
        a.operer(Op::Renommer { chemin: vu[0].clone(), nom: "trois.txt".into() });
        aider(&mut a);
        assert_eq!((a.onglet().ordre.len(), choisis(&a)), (2, vec!["trois.txt".to_string()]), "le nouveau nom, tout de suite");
        // Le dossier qui le contient change de nom : le chemin suit.
        let d = vu[0].parent().unwrap().to_path_buf();
        a.operer(Op::Renommer { chemin: d.clone(), nom: "ailleurs".into() });
        aider(&mut a);
        assert_eq!(a.onglet().chemins_choisis(), [b.0.join("ailleurs\\trois.txt")]);
        a.clavier(VK_DELETE, RIEN);
        aider(&mut a);
        if a.question.is_none() {
            assert_eq!((a.onglet().ordre.len(), a.onglet().choix.n), (1, 0), "jeté : il n'est plus dans la liste");
        }
    }
    #[test]
    fn trier_une_liste_partie() {
        let b = bac("tri");
        let (mut a, r) = appli(&b.0);
        a.faire(Geste::Trier(crate::liste::Par::Date));
        a.faire(Geste::Trier(crate::liste::Par::Nom));
        a.faire(Geste::Trier(crate::liste::Par::Nom));
        // Le dossier disparaît avant que le tri revienne.
        let (id, n) = (a.onglet().id, a.onglet().numero());
        a.recevoir(Nouvelle::Souci(id, n, crate::liste::Souci::Introuvable));
        while let Ok(x) = r.recv_timeout(Duration::from_millis(300)) {
            a.recevoir(x);
        }
        assert!(a.onglet().ordre.is_empty());
        a.mesurer();
        a.clavier(VK_DOWN, RIEN);
        // Trié pendant la lecture : c'est le dernier ordre voulu qui reste.
        a.faire(Geste::Relire);
        a.faire(Geste::Trier(crate::liste::Par::Nom));
        a.onglet_mut().etat = Etat::Lecture(Instant::now());
        attendre(&mut a, &r);
        while let Ok(x) = r.recv_timeout(Duration::from_millis(300)) {
            a.recevoir(x);
        }
        let noms: Vec<_> = a.onglet().ordre.iter().map(|i| a.onglet().liste.nom(*i).into_owned()).collect();
        assert_eq!(noms, ["sous", "a.txt", "b.txt", "banane.txt", "c.txt"]);
    }
    #[test]
    fn echap_oublie_ce_qui_est_coupe() {
        let b = bac("coupes");
        let (mut a, _r) = appli(&b.0);
        a.coupes = ([b.0.join("a.txt")].into(), 7);
        a.clavier(VK_ESCAPE, RIEN);
        assert!(a.coupes.0.is_empty() && a.apres.iter().any(|x| matches!(x, Apres::OublierCoupe(7))));
    }
    #[test]
    fn un_disque_qui_ne_previent_pas_n_est_pas_relu_sans_fin() {
        let b = bac("muet");
        let (mut a, r) = appli(&b.0);
        let id = a.onglet().id;
        a.recevoir(Nouvelle::Change(id, false));
        a.relire();
        let n = a.onglet().numero();
        while let Ok(x) = r.recv_timeout(Duration::from_millis(400)) {
            assert!(!matches!(x, Nouvelle::Change(..)), "la surveillance est repartie toute seule");
            a.recevoir(x);
        }
        assert_eq!(a.onglet().numero(), n, "une seule relecture");
        // F5 la redemande : un nouveau fichier est vu.
        a.faire(Geste::Relire);
        std::thread::sleep(Duration::from_millis(300));
        b.fichier("neuf.txt", b"x");
        let fin = Instant::now() + Duration::from_secs(5);
        while !matches!(r.recv_timeout(Duration::from_millis(500)), Ok(Nouvelle::Change(_, true))) {
            assert!(Instant::now() < fin);
        }
        // Un disque qu'on retire : plus rien n'est tenu, le dossier peut disparaître.
        a.lacher_les_disques();
        std::fs::remove_dir_all(&b.0).unwrap();
    }
    #[test]
    fn textes() {
        let b = Bac::new("textes");
        let l = |n: &str, o: &[u8]| debut_de_texte(&b.fichier(n, o));
        assert_eq!(l("a", "été\tà\r\nfin".as_bytes()).as_deref(), Some("été    à\nfin"));
        assert_eq!(l("b", b"\xe9t\xe9").as_deref(), Some("été"));
        assert_eq!(l("c", b"\xff\xfea\0b\0").as_deref(), Some("ab"));
        assert_eq!(l("d", b"MZ\0\x01").as_deref(), None);
        let mut long = vec![b'a'; (24 << 10) - 1];
        long.extend("é".as_bytes());
        assert_eq!(l("e", &long).unwrap().len(), (24 << 10) - 1);
    }
    #[test]
    fn la_corbeille_au_clavier() {
        use crate::corbeille::{self, essais::jeter};
        use crate::liste::{Par, Tri};
        let b = bac("corbeille-ui");
        crate::operations::ESSAI.get_or_init(std::env::temp_dir);
        let mot = format!("patapon{}", std::process::id());
        let (un, deux) = (format!("{mot} un.txt"), format!("{mot} deux.txt"));
        let (x, y) = (b.fichier(&un, b"123"), b.fichier(&deux, b"4567"));
        let (rx, ry) = (jeter(&x, 100, 0), jeter(&y, 200, 0));
        let (mut a, r) = appli(&b.0);
        let avant = (a.onglet().vue, a.onglet().tri);
        a.onglet_mut().vue = Vue::Grandes;
        a.champ_valide(QuelChamp::Adresse, None, "shell:RecycleBinFolder");
        attendre(&mut a, &r);
        assert_eq!((a.onglet().lieu.clone(), a.onglet().vue, a.onglet().veilles.len()), (Lieu::Corbeille(String::new()), Vue::Liste, 1));
        assert!(a.corbeille.is_some_and(|c| c.1.n >= 2) || a.onglet().ordre.len() >= 2);
        // Vider : combien, quelle taille, définitif, et « oui » n'est pas choisi d'avance.
        a.demandes.clear();
        a.clavier(VK_DELETE, Avec { ctrl: true, maj: true, alt: false });
        let q = a.question.as_ref().unwrap();
        assert!(q.danger && !q.sur_oui && q.texte.contains("éléments (") && q.texte.contains("définitif"), "{}", q.texte);
        assert!(matches!(&q.suite, Suite::Operer(Op::Vider { v }, Sens3::Fait) if v.contains(&rx) && v.contains(&ry) && v.len() == a.onglet().ordre.len()));
        a.clavier(VK_RETURN, RIEN);
        assert!(a.question.is_some(), "une touche déjà partie ne répond pas");
        a.question.as_mut().unwrap().depuis -= Duration::from_secs(1);
        a.clavier(VK_RETURN, RIEN);
        assert!(a.question.is_none() && a.demandes.is_empty(), "Entrée tout seul n'efface rien");
        // Chercher dedans.
        a.lancer_recherche(&mot);
        attendre(&mut a, &r);
        let noms = |a: &Appli| a.onglet().ordre.iter().map(|i| a.onglet().liste.nom(*i).into_owned()).collect::<Vec<_>>();
        assert_eq!(noms(&a), [deux.clone(), un], "le dernier jeté d'abord");
        a.clavier(VK_DELETE, Avec { ctrl: true, maj: true, alt: false });
        assert!(a.question.is_none(), "on n'en voit qu'une partie : pas de Vider");
        // Suppr et Maj + Suppr demandent la même chose.
        a.clavier(VK_HOME, RIEN);
        for m in [RIEN, MAJ] {
            a.clavier(VK_DELETE, m);
            let q = a.question.take().unwrap();
            assert!(q.danger && !q.sur_oui && q.texte.contains(&deux) && q.texte.contains("4 octets") && matches!(&q.suite, Suite::Operer(Op::Vider { v }, _) if *v == [ry.clone()]), "{}", q.texte);
        }
        // Entrée propose de reprendre ; oui est choisi d'avance, puisque rien ne se perd.
        a.clavier(VIRTUAL_KEY(b'A' as u16), CTRL);
        a.clavier(VK_RETURN, RIEN);
        assert!(a.question.as_ref().is_some_and(|q| q.sur_oui && !q.danger) && a.demandes.is_empty());
        a.faire(Geste::Reponse(true));
        assert!(matches!(&a.demandes[..], [Demande::Operation { op: Op::Restaurer { v, cote: false }, .. }] if v.len() == 2));
        // Rien ne se copie, ne se coupe, ne se renomme, ni ne se crée ici.
        a.demandes.clear();
        for (k, m) in [(b'C' as u16, CTRL), (b'X' as u16, CTRL), (b'V' as u16, CTRL), (VK_F2.0, RIEN), (b'N' as u16, Avec { ctrl: true, maj: true, alt: false }), (VK_RETURN.0, ALT)] {
            a.clavier(VIRTUAL_KEY(k), m);
            assert!(a.demandes.is_empty() && a.champ.is_none() && a.question.is_none(), "{k}");
        }
        // Le tri d'ici ne change pas celui des dossiers.
        a.trier(Par::Ou);
        assert_eq!((a.onglet().tri, a.reglages.tri), (Tri { par: Par::Ou, inverse: false }, avant.1));
        // Échap ou Haut : toute la Corbeille, puis « Ce PC ».
        a.monter();
        attendre(&mut a, &r);
        assert_eq!(a.onglet().lieu, Lieu::Corbeille(String::new()));
        a.monter();
        assert_eq!(a.onglet().lieu, Lieu::Accueil);
        assert_eq!((a.onglet().vue, a.onglet().tri), avant, "les dossiers retrouvent leur vue");
        // Fermée, elle n'est plus surveillée, même dans un onglet de derrière.
        a.ouvrir_onglet(Lieu::Corbeille(String::new()), true);
        attendre(&mut a, &r);
        assert!(!a.onglet().veilles.is_empty());
        a.clavier(VK_TAB, CTRL);
        assert!(a.onglets.iter().all(|o| !o.lieu.corbeille() || o.veilles.is_empty() && o.liste.v.is_empty()));
        corbeille::effacer(&[rx, ry]);
    }
}
