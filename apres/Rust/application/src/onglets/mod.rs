//! La charpente des onglets. Un onglet dit ce qu'il contient (`page`) et ce que fait chaque bouton (`agir`) ; il ne dessine rien lui-même.
//!
//! - Un travail long part à part avec `Ctx::faire` ; son résultat revient dans `recevoir`.
//! - Ce qui demande l'autorisation de Windows part avec `Ctx::admin` ; la fonction appelée est dans la liste `ADMIN` de l'onglet.
//! - Tout ce qui change le PC passe par `crate::donnees::effet` ou `crate::pc`, qui ne font rien pendant un essai.
//! - Un texte affiché passe par `t` ou `tf` ; s'il n'existait pas dans la 1.11.3, sa traduction va dans la liste `TEXTES` de l'onglet.
use crate::app::{Action, Messager, Nouvelle};
use crate::choix::{Fiche, Pied};
use crate::donnees::{Dossier, Value};
use crate::elements::*;
use crate::etat::{Champ, Etat, Page};
use crate::fond::Vignette;
use crate::langue::{t, tf};
use crate::pages::{colonne, explication, grand_titre, titre, volets, DEDANS, ENTRE, MARGE, TETE};
use crate::pc::Rendu;
use crate::recherche::{garde, mots_cherches};
use smooth_compose::painter::Align;
use smooth_shapes::color::Color;
use smooth_shapes::{rect, Rect};
use std::any::Any;
use std::rc::Rc;

macro_rules! onglets {
    ($($page:ident $module:ident),* $(,)?) => {
        $(pub mod $module;)*
        /// Un de chaque, dans cet ordre.
        pub fn tous() -> Vec<(Page, Box<dyn Onglet>)> {
            vec![$((Page::$page, Box::new($module::Ici::default()) as Box<dyn Onglet>)),*]
        }
        /// Les textes que la 1.11.3 n'avait pas, onglet par onglet.
        pub const TEXTES: &[&[(&str, &str)]] = &[$($module::TEXTES),*];
        /// Ce qui se fait avec l'autorisation de Windows, onglet par onglet.
        pub const ADMIN: &[&[(&str, crate::admin::Travail)]] = &[$($module::ADMIN),*];
    };
}
onglets! {
    Profils profils,
    BarreTaches barre,
    Alimentation alimentation,
    Reglages reglages,
    Confidentialite confidentialite,
    Applis applis,
    Outils outils,
    NosProgrammes nos,
    Maj maj,
    Peripheriques peripheriques,
    CarteGraphique carte,
    Fps fps,
    Nettoyage nettoyage,
    Fichiers fichiers,
    Evenements evenements,
    Conseils conseils,
    OptiMonor optimonor,
}

/// Le résultat d'un travail à part.
pub type Resultat = Box<dyn Any + Send>;

/// La fenêtre est réduite : rien à montrer, donc rien à mesurer ni à garder.
pub(crate) fn reduite() -> bool {
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, TRUE};
    use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsIconic};
    unsafe extern "system" fn une(f: HWND, v: LPARAM) -> BOOL {
        unsafe {
            if IsIconic(f).as_bool() {
                *(v.0 as *mut bool) = true;
            }
        }
        TRUE
    }
    let mut oui = false;
    let _ = unsafe { EnumThreadWindows(windows::Win32::System::Threading::GetCurrentThreadId(), Some(une), LPARAM(&mut oui as *mut _ as isize)) };
    oui
}

#[allow(unused_variables)]
pub trait Onglet {
    /// Au lancement d'Opti Monor, une seule fois. Seulement pour ce qui sert ailleurs que dans l'onglet (l'accueil, un jeu qui démarre) : la fenêtre s'ouvre pendant ce temps.
    fn demarrer(&mut self, c: &mut Ctx) {}
    /// La page vient d'être montrée, ou la fenêtre revient devant : relire ce qui a pu changer.
    fn ouvrir(&mut self, c: &mut Ctx) {}
    /// Ce que montre la page. Appelée à chaque dessin : ne rien lire ici, montrer ce qui est déjà lu.
    fn page(&self, e: &Etat) -> Contenu;
    /// Un bouton, un interrupteur ou un menu : `Action::Faire(page, quoi, v)`. Pendant un changement, seuls les `quoi` qui commencent par « voir » répondent : ils ne touchent à rien.
    /// Aussi : « entree » (la touche Entrée dans un champ) et « tape » (son texte vient de changer), avec le nom du champ dans `v`.
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {}
    /// Un travail à part est fini.
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {}
    /// Tant que c'est vrai, `seconde` est appelée toutes les secondes, même si l'onglet n'est pas montré.
    fn vivant(&self) -> bool {
        false
    }
    fn seconde(&mut self, c: &mut Ctx) {}
    /// Le bandeau du bas, pour ce qui attend dans cet onglet seulement.
    fn pied(&self, e: &Etat) -> Option<Pied> {
        None
    }
    /// Tout ce que la recherche peut trouver ici, même dans une vue qui n'est pas montrée.
    fn index(&self, e: &Etat) -> Vec<Partie> {
        self.page(e).parties
    }
    /// La recherche emmène à cette ligne : montrer la vue où elle est.
    fn montrer(&mut self, titre: &str, c: &mut Ctx) {}
    /// « Retour », ou la touche Effacer : l'onglet revient d'un pas dans ce qu'il montre. Faux : il n'a rien à reprendre, et c'est la page qui change.
    fn reculer(&mut self, c: &mut Ctx) -> bool {
        false
    }
    /// Une question à poser avant de fermer Opti Monor (une mesure ou une installation en cours).
    fn fermer(&mut self, c: &mut Ctx) -> Option<Fiche> {
        None
    }
}

/// Récupère un résultat avec son vrai genre.
pub fn prendre<T: 'static>(r: Resultat) -> Option<T> {
    r.downcast::<T>().ok().map(|x| *x)
}

// ---------------------------------------------------- Ce qu'un onglet peut demander ------

/// Ce que la fenêtre fera quand l'onglet aura rendu la main.
pub enum Suite {
    Dire(String),
    Fiche(Box<Fiche>),
    Question(Box<Fiche>),
    FermerVolet,
    Agir(Action),
    Ouvrir(String, String, String, String),
    Copier(String),
}
pub struct Ctx<'a> {
    pub e: &'a mut Etat,
    page: Page,
    messager: &'a Messager,
    pub(crate) suites: Vec<Suite>,
}
/// Pour prévenir pendant un travail long.
#[derive(Clone)]
pub struct Suivi(Option<(Messager, Page, String)>);
impl Suivi {
    /// Pour un travail que personne ne regarde.
    pub fn muet() -> Suivi {
        Suivi(None)
    }
    /// Arrive dans `recevoir`, sous le nom donné à `faire_suivi`, avec « + » devant.
    pub fn dire<T: Any + Send>(&self, v: T) {
        if let Some((m, p, cle)) = &self.0 {
            m.dire(Nouvelle::Onglet(*p, format!("+{cle}"), Box::new(v)));
        }
    }
}
impl<'a> Ctx<'a> {
    pub(crate) fn nouveau(e: &'a mut Etat, page: Page, messager: &'a Messager) -> Ctx<'a> {
        Ctx { e, page, messager, suites: vec![] }
    }
    /// Un travail à part ; ce qu'il rend arrive dans `recevoir` sous ce nom. S'il s'arrête brusquement, c'est `Arret` qui arrive : `prendre` rend `None`.
    pub fn faire<T: Any + Send>(&mut self, cle: &str, f: impl FnOnce() -> T + Send + 'static) {
        self.faire_suivi(cle, |_| f());
    }
    /// Pareil, en disant où il en est.
    pub fn faire_suivi<T: Any + Send>(&mut self, cle: &str, f: impl FnOnce(&Suivi) -> T + Send + 'static) {
        let (p, cle, m) = (self.page, cle.to_string(), self.messager.clone());
        std::thread::spawn(move || {
            let s = Suivi(Some((m.clone(), p, cle.clone())));
            match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(&s))) {
                Ok(v) => m.dire(Nouvelle::Onglet(p, cle, Box::new(v))),
                // Arrêté brusquement : la fenêtre ne doit pas rester bloquée, ni l'onglet attendre ce résultat.
                Err(_) => {
                    s.dire(crate::app::Libre);
                    m.dire(Nouvelle::Onglet(p, cle, Box::new(crate::app::Arret)));
                }
            }
        });
    }
    /// Fait faire un travail avec l'autorisation de Windows, et bloque les boutons pendant ce temps. Le résultat est un `Rendu<Value>` ; un refus de la personne rend `Err(admin::REFUS)`.
    pub fn admin(&mut self, cle: &str, phrase: &str, nom: &str, arg: Value) {
        let Some(d) = self.e.dossier.clone() else { return };
        self.occuper(&t("Windows te demande l'autorisation..."));
        let (nom, phrase) = (nom.to_string(), phrase.to_string());
        self.faire_suivi(cle, move |s| -> Rendu<Value> {
            let r = crate::admin::demander(&nom, arg, &d, &mut |x| match x {
                None => s.dire(crate::app::Phrase(phrase.clone())),
                Some(v) => s.dire(v),
            });
            s.dire(crate::app::Libre);
            r
        });
    }
    /// Un changement est en cours : plus aucun bouton ne touche au PC tant que `liberer` n'est pas appelé.
    pub fn occuper(&mut self, phrase: &str) {
        (self.e.occupe, self.e.phrase_occupe) = (true, phrase.into());
    }
    pub fn liberer(&mut self) {
        (self.e.occupe, self.e.phrase_occupe) = (false, String::new());
    }
    /// Une phrase dans la bulle du bas.
    pub fn dire(&mut self, s: impl Into<String>) {
        self.suites.push(Suite::Dire(s.into()));
    }
    /// Une petite fenêtre au milieu. Si une fiche est déjà ouverte, elle la remplace.
    pub fn fiche(&mut self, f: Fiche) {
        self.suites.push(Suite::Fiche(Box::new(f)));
    }
    /// Une question préparée pendant que la personne faisait autre chose. Elle ne prend jamais la place d'une fiche déjà ouverte : c'est alors dit. Un menu ouvert : elle attend qu'il se referme. Sur un autre onglet : elle est oubliée.
    pub fn question(&mut self, f: Fiche) {
        self.suites.push(Suite::Question(Box::new(f)));
    }
    pub fn fermer_fiche(&mut self) {
        self.suites.push(Suite::FermerVolet);
    }
    /// N'importe quelle action, comme un clic : aller à une page, demander quelque chose à un autre onglet...
    pub fn agir(&mut self, a: Action) {
        self.suites.push(Suite::Agir(a));
    }
    pub fn aller(&mut self, p: Page) {
        self.agir(Action::Aller(p));
    }
    /// Ouvre un programme, un fichier, une page de Windows (`ms-settings:`) ou un site (`https://`). `phrase` : ce qui est dit si ça marche.
    pub fn ouvrir(&mut self, quoi: &str, cible: &str, arguments: &str, phrase: &str) {
        self.suites.push(Suite::Ouvrir(quoi.into(), cible.into(), arguments.into(), phrase.into()));
    }
    /// Un site, dans le navigateur. Seulement en https.
    pub fn page_web(&mut self, adresse: &str) {
        if adresse.starts_with("https://") {
            self.ouvrir(&t("la page"), adresse, "", "");
        }
    }
    pub fn copier(&mut self, texte: &str) {
        self.suites.push(Suite::Copier(texte.into()));
    }
    /// Pareil, tout de suite. Rend faux si une autre appli tient le presse-papiers.
    pub fn copier_maintenant(&self, texte: &str) -> bool {
        crate::fenetre::copier(self.messager.fenetre(), texte)
    }
    /// Tout le texte du presse-papiers.
    pub fn papier(&self) -> String {
        crate::fenetre::papier(self.messager.fenetre())
    }
    /// La fenêtre de Windows où choisir un fichier. Le chemin choisi, ou rien, arrive dans `recevoir`.
    pub fn choisir_fichier(&mut self, cle: &str, titre: &str, genre: &str, motif: &str) {
        let (f, titre, genre, motif) = (self.messager.fenetre().0 as isize, titre.to_string(), genre.to_string(), motif.to_string());
        self.faire(cle, move || crate::systeme::choisir_fichier(f, &titre, &genre, &motif));
    }
    /// Pareil, pour un dossier.
    pub fn choisir_dossier(&mut self, cle: &str, titre: &str) {
        let (f, titre) = (self.messager.fenetre().0 as isize, titre.to_string());
        self.faire(cle, move || crate::systeme::choisir_dossier(f, &titre));
    }
    pub fn dossier(&self) -> Option<Dossier> {
        self.e.dossier.clone()
    }
}

// ------------------------------------------------------------- Ce que contient une page ------

/// La couleur d'un texte, par ce qu'elle veut dire.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Ton {
    #[default]
    Discret,
    Texte,
    Accent,
    /// Orange : à regarder.
    Alerte,
    /// Vert : tout va bien.
    Bien,
    /// Rouge : un vrai problème.
    Grave,
}
impl Ton {
    pub fn couleur(self, t: &crate::couleurs::Theme) -> Color {
        match self {
            Ton::Discret => t.discret,
            Ton::Texte => t.texte,
            Ton::Accent => t.accent,
            Ton::Alerte => t.alerte,
            Ton::Bien => t.charge,
            Ton::Grave => t.critique,
        }
    }
}

/// Un bouton.
#[derive(Clone, Debug, PartialEq)]
pub struct B {
    pub texte: String,
    /// De la couleur du mode : le choix conseillé, un seul par endroit.
    pub plein: bool,
    pub actif: bool,
    pub icone: Option<char>,
    /// Ce qu'en dit un lecteur d'écran, quand le texte seul ne suffit pas (« Ouvrir Steam »).
    pub nom: String,
    /// Ce qui s'affiche quand la souris s'arrête dessus.
    pub aide: String,
    pub action: Action,
}
impl B {
    pub fn simple(texte: String, action: Action) -> B {
        B { nom: texte.clone(), texte, plein: false, actif: true, icone: None, aide: String::new(), action }
    }
    pub fn plein(texte: String, action: Action) -> B {
        B { plein: true, ..B::simple(texte, action) }
    }
    pub fn si(self, actif: bool) -> B {
        B { actif, ..self }
    }
    pub fn icone(self, c: char) -> B {
        B { icone: Some(c), ..self }
    }
    pub fn nom(self, nom: String) -> B {
        B { nom, ..self }
    }
    pub fn aide(self, aide: String) -> B {
        B { aide, ..self }
    }
    fn large(&self, p: &Toile) -> f32 {
        // Une icône seule : un carré.
        if self.texte.is_empty() {
            return 36.0;
        }
        p.large(&self.texte, 14.0, if self.plein { GRAS } else { NORMAL }).ceil() + if self.icone.is_some() { 24.0 } else { 0.0 } + if self.plein { 36.0 } else { 30.0 }
    }
    /// Directement sur le fond : un petit verre dessous, sinon le texte se perd sur les couleurs vives.
    fn poser(&self, p: &mut Toile, r: Rect) {
        if !self.plein {
            p.d.panneaux.push(Panneau { r, rayon: COIN, genre: Genre::Carte });
        }
        self.dessiner(p, r);
    }
    fn dessiner(&self, p: &mut Toile, r: Rect) {
        let avant = p.force;
        p.force = if self.actif { avant } else { 0.45 };
        p.bouton(r, &self.texte, self.icone, if self.plein { Bouton::Plein(p.t.vif) } else { Bouton::Simple }, 14.0, self.action.clone());
        if let Some(z) = p.d.zones.last_mut() {
            z.nom = self.nom.clone();
            z.aide = self.aide.clone();
        }
        p.force = avant;
    }
}

/// Une possibilité d'un menu ou d'une piste.
#[derive(Clone, Debug, PartialEq)]
pub struct Choix {
    pub texte: String,
    pub choisi: bool,
    pub action: Action,
}
impl Choix {
    pub fn nouveau(texte: String, choisi: bool, action: Action) -> Choix {
        Choix { texte, choisi, action }
    }
}

/// Un curseur : les valeurs vont de `mini` à `maxi`, de `pas` en `pas`. L'onglet reçoit `{ "valeur": n, "fin": oui }` ; `fin` est vrai quand la main lâche.
#[derive(Clone, Debug, PartialEq)]
pub struct Glissiere {
    pub page: Page,
    pub cle: String,
    pub valeur: i64,
    pub mini: i64,
    pub maxi: i64,
    pub pas: i64,
}
impl Glissiere {
    pub fn a(&self, part: f32) -> i64 {
        let pas = self.pas.max(1);
        (self.mini + ((part.clamp(0.0, 1.0) * (self.maxi - self.mini) as f32) / pas as f32).round() as i64 * pas).clamp(self.mini, self.maxi)
    }
    pub fn part(&self) -> f32 {
        (self.valeur - self.mini) as f32 / (self.maxi - self.mini).max(1) as f32
    }
}

/// Ce qu'il y a à droite d'une ligne, de gauche à droite.
#[derive(Clone, Debug, PartialEq)]
pub enum Droite {
    /// `None` : ni l'un ni l'autre (« Activé en partie »).
    Bascule(Option<bool>, String, Action),
    Bouton(B),
    Etat(String, Ton),
    /// Le nom du menu, ses choix, sa largeur, et s'il répond. Le choix en cours est affiché.
    Menu(String, Vec<Choix>, f32, bool),
    /// Son nom, la glissière, et la valeur écrite à côté.
    Curseur(String, Glissiere, String),
    /// Avant → après.
    Change(String, String),
    /// Une jauge, de 0 à 1.
    Jauge(f32, Ton),
    /// Pareil, avec une valeur écrite après : d'une ligne à l'autre, tout reste aligné.
    Part(f32, Ton, String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Icone {
    #[default]
    Rien,
    /// Un signe de la police d'icônes de Windows.
    Signe(char, Ton),
    Image(Vignette),
}

/// Une ligne d'une carte.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ligne {
    pub titre: String,
    pub detail: String,
    pub ton: Ton,
    /// Une deuxième phrase sous la première, d'une autre couleur.
    pub note: String,
    pub ton_note: Ton,
    pub icone: Icone,
    /// Un point devant : un choix pas encore appliqué.
    pub marque: bool,
    pub droite: Vec<Droite>,
    /// Le contraire : ce qui est à droite est pâle et ne répond pas.
    pub inactif: bool,
    /// Un texte souligné sous le reste.
    pub lien: Option<(String, Action)>,
    /// D'autres mots pour la trouver.
    pub mots: String,
    /// Toute la ligne se clique.
    pub action: Option<Action>,
    /// Pas comptée dans le petit onglet d'une feuille.
    pub hors_compte: bool,
}
impl Ligne {
    pub fn nouvelle(titre: impl Into<String>, detail: impl Into<String>) -> Ligne {
        Ligne { titre: titre.into(), detail: detail.into(), ..Default::default() }
    }
    pub fn droite(mut self, d: Droite) -> Ligne {
        self.droite.push(d);
        self
    }
    pub fn bouton(self, b: B) -> Ligne {
        self.droite(Droite::Bouton(b))
    }
    /// Un interrupteur du même nom que la ligne.
    pub fn bascule(self, oui: bool, a: Action) -> Ligne {
        let n = self.titre.clone();
        self.droite(Droite::Bascule(Some(oui), n, a))
    }
    pub fn ton(self, ton: Ton) -> Ligne {
        Ligne { ton, ..self }
    }
    pub fn note(self, note: impl Into<String>, ton_note: Ton) -> Ligne {
        Ligne { note: note.into(), ton_note, ..self }
    }
    pub fn signe(self, c: char, ton: Ton) -> Ligne {
        Ligne { icone: Icone::Signe(c, ton), ..self }
    }
    pub fn image(self, v: Option<Vignette>) -> Ligne {
        Ligne { icone: v.map_or(Icone::Rien, Icone::Image), ..self }
    }
    pub fn si(self, actif: bool) -> Ligne {
        Ligne { inactif: !actif, ..self }
    }
    pub fn marque(self, marque: bool) -> Ligne {
        Ligne { marque, ..self }
    }
    pub fn lien(self, texte: String, a: Action) -> Ligne {
        Ligne { lien: Some((texte, a)), ..self }
    }
    pub fn mots(self, mots: impl Into<String>) -> Ligne {
        Ligne { mots: mots.into(), ..self }
    }
}

/// Un dessin à soi : reçoit la toile, la gauche, le haut et la largeur ; rend le bas.
type Dessinateur = Rc<dyn Fn(&mut Toile, f32, f32, f32) -> f32>;
#[derive(Clone)]
pub struct Libre(pub Dessinateur);
impl PartialEq for Libre {
    fn eq(&self, a: &Libre) -> bool {
        Rc::ptr_eq(&self.0, &a.0)
    }
}
impl std::fmt::Debug for Libre {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Libre")
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Bloc {
    /// Une carte de lignes.
    Lignes(Vec<Ligne>),
    Texte(String, Ton),
    /// Une valeur parmi d'autres, sur une piste. Le nom sert aux lecteurs d'écran.
    Piste(String, Vec<Choix>),
    Boutons(Vec<B>),
    /// Un champ à remplir : son nom (`Etat::champ`), ce qui y est écrit quand il est vide, sa largeur, et des boutons à côté.
    Champ(&'static str, String, f32, Vec<B>),
    /// Le nom d'un groupe de lignes, dans une fiche.
    Groupe(String),
    Libre(Libre),
}
impl Bloc {
    /// Un dessin à soi.
    pub fn dessin(f: impl Fn(&mut Toile, f32, f32, f32) -> f32 + 'static) -> Bloc {
        Bloc::Libre(Libre(Rc::new(f)))
    }
}

/// Une partie de page : un titre, puis ce qu'elle contient.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Partie {
    pub titre: String,
    pub texte: String,
    /// À droite du titre.
    pub tete: Vec<B>,
    pub blocs: Vec<Bloc>,
}
impl Partie {
    pub fn nouvelle(titre: impl Into<String>, blocs: Vec<Bloc>) -> Partie {
        Partie { titre: titre.into(), blocs, ..Default::default() }
    }
    pub fn lignes(titre: impl Into<String>, lignes: Vec<Ligne>) -> Partie {
        Partie::nouvelle(titre, vec![Bloc::Lignes(lignes)])
    }
    pub fn texte(self, texte: impl Into<String>) -> Partie {
        Partie { texte: texte.into(), ..self }
    }
    pub fn tete(self, tete: Vec<B>) -> Partie {
        Partie { tete, ..self }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Contenu {
    /// L'explication sous le titre.
    pub intro: String,
    /// Une phrase en orange dessous : ce qui n'a pas pu être lu.
    pub alerte: String,
    /// À droite du titre de la page.
    pub tete: Vec<B>,
    /// Montre « Rechercher ici ».
    pub filtre: bool,
    pub parties: Vec<Partie>,
}

// --------------------------------------------------------------- Le dessin ------

pub fn dessiner(e: &Etat, p: &mut Toile, large: f32, page: Page, c: &Contenu) {
    let (x, l) = colonne(large);
    let nom = page.nom();
    let place = p.large(&nom, 30.0, TITRE) + 24.0;
    let mut droite = x + l;
    // Trop de boutons pour cette largeur : ils passent sous le titre.
    let larges: f32 = c.tete.iter().map(|b| b.large(p) + 8.0).sum();
    let dessous = larges > l - place;
    if !dessous {
        for b in c.tete.iter().rev() {
            let lb = b.large(p);
            droite -= lb;
            b.poser(p, rect(droite, TETE, lb, 38.0));
            droite -= 8.0;
        }
    }
    let reste = droite - x - place;
    if c.filtre && reste >= 130.0 {
        let lc = reste.min(220.0);
        droite -= lc;
        p.champ(rect(droite, TETE, lc, 38.0), &e.filtre, &t("Rechercher ici"), e.curseur_de(Champ::Filtre), Action::Saisir(Champ::Filtre));
    }
    let mut y = grand_titre(p, &nom, x, (droite - x).max(80.0));
    if !c.intro.is_empty() {
        y = explication(p, &c.intro, x, y, l);
    }
    if dessous {
        y = boutons(p, &c.tete, x, y + 12.0, l, true);
    }
    if c.filtre && reste < 130.0 {
        p.champ(rect(x, y + 12.0, l.min(300.0), 38.0), &e.filtre, &t("Rechercher ici"), e.curseur_de(Champ::Filtre), Action::Saisir(Champ::Filtre));
        y += 50.0;
    }
    if !c.alerte.is_empty() {
        let k = p.t.alerte;
        y += 10.0 + p.note(&c.alerte, x + 1.0, y + 10.0, l.min(780.0), 14.0, NORMAL, k);
    }
    let mots = mots_cherches(&e.filtre);
    let mots: &[String] = if c.filtre { &mots } else { &[] };
    let mut rien = !mots.is_empty();
    for (n, partie) in c.parties.iter().enumerate() {
        // Avec un filtre, seules les lignes trouvées restent ; les pistes restent toujours, pour changer de vue.
        let mut blocs: Vec<Bloc> = vec![];
        for b in &partie.blocs {
            match b {
                Bloc::Lignes(v) if !mots.is_empty() => {
                    let v: Vec<Ligne> = v.iter().filter(|i| garde(&[&i.titre, &i.detail, &i.note, &i.mots, &partie.titre], mots)).cloned().collect();
                    if !v.is_empty() {
                        rien = false;
                        blocs.push(Bloc::Lignes(v));
                    }
                }
                Bloc::Lignes(v) if v.is_empty() => {}
                Bloc::Piste(..) => blocs.push(b.clone()),
                _ if mots.is_empty() => blocs.push(b.clone()),
                _ => {}
            }
        }
        if blocs.is_empty() && (!mots.is_empty() || (partie.texte.is_empty() && partie.tete.is_empty())) {
            continue;
        }
        if partie.titre.is_empty() {
            y += if n == 0 { 22.0 } else { 14.0 };
        } else {
            let haut = y + if n == 0 { 24.0 } else { ENTRE };
            y = titre(p, &partie.titre, x, haut);
            let mut bx = x + l;
            for b in partie.tete.iter().rev() {
                let lb = b.large(p);
                bx -= lb;
                b.poser(p, rect(bx, haut - 4.0, lb, 32.0));
                bx -= 8.0;
            }
            if !partie.texte.is_empty() {
                let k = p.t.sur_fond();
                y += 4.0 + p.note(&partie.texte, x + 2.0, y + 4.0, l.min(780.0), 14.0, NORMAL, k);
            }
            y += 12.0;
        }
        y = poser(e, p, &blocs, x, y, l, true);
    }
    if rien {
        let c = *p.t;
        y += 22.0;
        p.texte(&tf("Rien ici pour « %1 ».", &[&e.filtre.trim()]), rect(x + 2.0, y, l, 24.0), style(14.0, NORMAL, c.discret));
        let nom = t("Chercher partout");
        let lb = p.large(&nom, 14.0, NORMAL).ceil() + 30.0;
        p.bouton(rect(x, y + 34.0, lb, 34.0), &nom, None, Bouton::Simple, 14.0, Action::ChercherPartout);
        y += 72.0;
    }
    p.d.taille = (large, y + MARGE);
}

/// `nu` : ils sont posés sur le fond, pas sur du verre.
fn boutons(p: &mut Toile, v: &[B], x: f32, y: f32, l: f32, nu: bool) -> f32 {
    let (mut bx, mut y) = (x, y);
    for b in v {
        let lb = b.large(p).min(l);
        if bx > x && bx + lb > x + l {
            (bx, y) = (x, y + 44.0);
        }
        if nu {
            b.poser(p, rect(bx, y, lb, 36.0));
        } else {
            b.dessiner(p, rect(bx, y, lb, 36.0));
        }
        bx += lb + 8.0;
    }
    y + 36.0
}

/// Dessine des blocs l'un sous l'autre ; rend le bas. `cartes` : les lignes sont sur du verre ; sinon elles sont déjà dans une petite fenêtre.
pub fn poser(e: &Etat, p: &mut Toile, blocs: &[Bloc], x: f32, y: f32, l: f32, cartes: bool) -> f32 {
    let mut y = y;
    for (n, b) in blocs.iter().enumerate() {
        if n > 0 {
            y += match (&blocs[n - 1], b) {
                (Bloc::Groupe(_), _) => 2.0,
                (_, Bloc::Groupe(_)) => 14.0,
                _ if cartes => 14.0,
                _ => 10.0,
            };
        }
        y = match b {
            Bloc::Lignes(v) => {
                let n = p.d.panneaux.len();
                let marge = if cartes { DEDANS } else { 0.0 };
                let bas = lignes(p, v, x + marge, y, l - 2.0 * marge);
                if cartes {
                    p.d.panneaux.insert(n, Panneau { r: rect(x, y, l, bas - y), rayon: crate::pages::ARRONDI, genre: Genre::Carte });
                }
                bas
            }
            Bloc::Texte(s, ton) => {
                let c = if cartes && *ton == Ton::Discret { p.t.sur_fond() } else { ton.couleur(p.t) };
                if cartes { y + p.note(s, x + 2.0, y, l.min(780.0), 14.0, NORMAL, c) } else { y + p.para(s, x, y, l, 14.0, NORMAL, c, Align::Left) }
            }
            Bloc::Piste(nom, v) => {
                let v = v.iter().map(|c| Segment::nouveau(c.texte.clone(), if nom.is_empty() { c.texte.clone() } else { tf("%1 : %2", &[nom, &c.texte]) }, c.choisi, c.action.clone())).collect();
                p.segments(x, y, l, 0.0, v)
            }
            Bloc::Boutons(v) => boutons(p, v, x, y, l, cartes),
            Bloc::Champ(nom, vide, large, v) => {
                let lb: f32 = v.iter().map(|b| b.large(p) + 8.0).sum();
                let lc = large.min(l - lb).max(120.0);
                p.champ(rect(x, y, lc, 36.0), e.champ(nom), vide, e.curseur_de(Champ::Libre(nom)), Action::Saisir(Champ::Libre(nom)));
                boutons(p, v, x + lc + 8.0, y, (l - lc - 8.0).max(60.0), cartes);
                y + 36.0
            }
            Bloc::Groupe(s) => {
                // Sur la page, il est posé sur le fond : il lui faut plus de contraste.
                let c = if cartes { p.t.texte } else { p.t.discret };
                if cartes { y + p.note(s, x, y, l, 13.0, GRAS, c) } else { y + p.para(s, x, y, l, 13.0, GRAS, c, Align::Left) }
            }
            Bloc::Libre(f) => (f.0)(p, x, y, l),
        };
    }
    y
}

fn large_droite(p: &Toile, d: &Droite) -> f32 {
    match d {
        Droite::Bascule(..) => 46.0,
        Droite::Bouton(b) => b.large(p),
        Droite::Etat(s, _) => p.large(s, 14.0, NORMAL).ceil() + 1.0,
        Droite::Menu(_, _, l, _) => *l,
        Droite::Curseur(..) => 236.0,
        Droite::Change(a, b) => p.large(&format!("{a} → "), 14.0, NORMAL).ceil() + p.large(b, 14.0, GRAS).ceil() + 2.0,
        Droite::Jauge(..) => 160.0,
        Droite::Part(..) => 236.0,
    }
}
fn jauge(p: &mut Toile, x: f32, milieu: f32, l: f32, part: f32, c: Color) {
    let creux = p.t.creux;
    p.boite(rect(x, milieu - 3.0, l, 6.0), 3.0, creux);
    p.boite(rect(x, milieu - 3.0, (l * part.clamp(0.0, 1.0)).max(6.0), 6.0), 3.0, c);
}
fn lignes(p: &mut Toile, v: &[Ligne], x: f32, y: f32, l: f32) -> f32 {
    let c = *p.t;
    let mut y = y;
    // Une seule colonne d'icônes : les textes restent alignés.
    let avant = if v.iter().any(|i| i.icone != Icone::Rien) { 42.0 } else { 0.0 };
    for (n, i) in v.iter().enumerate() {
        let larges: Vec<f32> = i.droite.iter().map(|d| large_droite(p, d)).collect();
        let droite = larges.iter().sum::<f32>() + 10.0 * larges.len() as f32 + if larges.is_empty() { 0.0 } else { 14.0 };
        // Trop serré : ce qui était à droite passe sous le texte.
        let dessous = droite > 90.0 && l - avant - droite < (l * 0.38).min(230.0);
        let force = p.force;
        let place = if dessous { l - avant } else { l - avant - droite };
        if n > 0 {
            p.boite(rect(x, y, l, 1.0), 0.0, c.trait_);
        }
        let tx = x + avant;
        let mut h = 14.0;
        h += p.para(&i.titre, tx, y + h, place, 14.0, GRAS, c.texte, Align::Left);
        for (s, ton) in [(&i.detail, i.ton), (&i.note, i.ton_note)] {
            if !s.is_empty() {
                h += 2.0 + p.para(s, tx, y + h + 2.0, place, 13.0, NORMAL, ton.couleur(&c), Align::Left);
            }
        }
        if let Some((s, a)) = &i.lien {
            p.lien(s, tx, y + h + 1.0, 24.0, a.clone());
            h += 23.0;
        }
        let mut milieu = y + (h + 15.0) / 2.0;
        if dessous {
            milieu = y + h + 10.0 + 17.0;
            h += 10.0 + 34.0;
        }
        h = (h + 15.0).round();
        if !dessous {
            milieu = y + h / 2.0;
        }
        let cy = if dessous { y + 26.0 } else { milieu };
        match &i.icone {
            Icone::Rien => {}
            Icone::Signe(g, ton) => p.icone(*g, rect(x, cy - 14.0, 26.0, 28.0), 19.0, ton.couleur(&c)),
            Icone::Image(v) => p.image(v.clone(), rect(x, cy - 14.0, 28.0, 28.0), 6.0),
        }
        if i.marque {
            p.boite(rect(x - 14.0, y + 20.0, 7.0, 7.0), 3.5, c.accent);
        }
        if let Some(a) = &i.action {
            p.zone(rect(x - 12.0, y + 3.0, l + 24.0, h - 6.0), 12.0, Role::Lien, &i.titre, a.clone());
        }
        if i.inactif {
            p.force = 0.45;
        }
        let mut dx = if dessous { tx } else { x + l - droite + 14.0 + 10.0 };
        for (d, ld) in i.droite.iter().zip(larges) {
            let ld = ld.min(l - avant);
            match d {
                Droite::Bascule(oui, nom, a) => {
                    p.bascule(rect(dx, milieu - 13.0, 46.0, 26.0), *oui == Some(true), nom, c.vif, a.clone());
                    if let Some(b) = p.d.bascules.last_mut() {
                        b.partiel = oui.is_none();
                    }
                }
                Droite::Bouton(b) => b.dessiner(p, rect(dx, milieu - 17.0, ld, 34.0)),
                Droite::Etat(s, ton) => p.texte(s, rect(dx, milieu - 12.0, ld, 24.0), style(14.0, NORMAL, ton.couleur(&c))),
                Droite::Menu(nom, v, _, actif) => {
                    let avant = p.force;
                    p.force = if *actif { avant } else { 0.45 };
                    let ici = v.iter().find(|c| c.choisi).or(v.first()).map(|c| c.texte.clone()).unwrap_or_default();
                    p.combo(rect(dx, milieu - 17.0, ld, 34.0), &ici, &tf("%1 : %2", &[nom, &ici]), Action::Menu(v.clone()));
                    p.force = avant;
                }
                Droite::Curseur(nom, g, valeur) => {
                    volets::curseur(p, rect(dx, milieu - 12.0, 170.0, 24.0), g.part(), nom, Action::Curseur(g.clone()));
                    p.droite(valeur, rect(dx + 170.0, milieu - 12.0, 66.0, 24.0), 13.0, NORMAL, c.discret);
                }
                Droite::Change(a, b) => {
                    let a = format!("{a} → ");
                    let la = p.large(&a, 14.0, NORMAL).ceil() + 1.0;
                    p.texte(&a, rect(dx, milieu - 12.0, la, 24.0), style(14.0, NORMAL, c.discret));
                    p.texte(b, rect(dx + la, milieu - 12.0, ld - la, 24.0), style(14.0, GRAS, c.accent));
                }
                Droite::Jauge(part, ton) => jauge(p, dx, milieu, ld, *part, ton.couleur(&c)),
                Droite::Part(part, ton, valeur) => {
                    jauge(p, dx, milieu, ld - 86.0, *part, ton.couleur(&c));
                    p.droite(valeur, rect(dx + ld - 80.0, milieu - 12.0, 80.0, 24.0), 14.0, NORMAL, c.texte);
                }
            }
            dx += ld + 10.0;
        }
        p.force = force;
        y += h;
    }
    y
}
