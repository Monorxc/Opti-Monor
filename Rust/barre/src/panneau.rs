//! Le panneau au-dessus d'un îlot : son détail au clic, et « Personnaliser la barre ».
use crate::avis::Clic;
use crate::barre::{en_rect, icone_batterie, pour_cent, Barre, Cible, COULEURS};
use crate::dessin::Ton;
use crate::donnees::*;
use crate::fenetres;
use crate::langue::{anglais, t, tf, virgule};
use crate::maintenant;
use crate::clavier::windows_et;
use crate::musique::Ordre;
use crate::repli::FACONS;
use crate::reglages::{Champ, Cote, Genre, CHAMPS, TAILLES};
use crate::son::{Demande, Son, Table};
use crate::surface::{Plaquette, MARGE};
use crate::{interface, remplacer, T_FINIR, T_REGLAGE};
use crate::widgets::Widget;
use smooth_compose::*;
use smooth_shapes::color::{rgb, Palette};
use smooth_shapes::{rect, Rect};
use std::rc::Rc;
use crate::dispositions::{Geste, Modeles, AMBIANCES, PRETES};
use windows::core::*;
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_A};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Detail {
    Ilot(Genre),
    Reglages,
    /// Les icônes que Windows range derrière sa flèche.
    Caches,
    /// Ce qui n'a pas la place sur la barre.
    Reste,
    /// Le volume, la sortie audio et chaque programme.
    Son,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Avis(usize),
    /// Derrière « … » : une icône près de l'heure, un programme, un élément.
    Icone(usize),
    Programme(usize),
    Element(Genre),
    Teinter(Genre),
    Musique(Ordre),
    OuvrirOpti,
    Personnaliser,
    Onglet(usize),
    Regler(Champ, i32),
    /// Ce que devient la barre quand une fenêtre passe dessous (`repli::FACONS`).
    Facon(usize),
    Glisser(Champ),
    Montrer(Genre),
    /// Une taille prête.
    Taille(usize),
    /// Où vont le logo de Windows et les programmes : au centre, logo au début, à gauche, à droite.
    Disposer(usize),
    /// Montrer la batterie de cet appareil, ou plus.
    Batterie(usize),
    Disposition(Geste),
    Dossiers(bool),
    Depart(crate::depart_panneau::Geste),
    Annuler,
    Refaire,
    Fermer,
    /// Un élément se prend et se glisse ; sans bouger, un clic le montre ou le retire.
    Prendre(Genre),
    Deplacer(Genre, bool),
    Profil(usize),
    Remettre,
    /// Remplacer la barre de Windows ? Rien : non ; sinon, en gardant son bureau ou pas.
    Repondre(Option<bool>),
    /// La réglette du volume, ou celle d'un programme.
    GlisserSon(Option<usize>),
    CouperSon(Option<usize>),
    Sortie(usize),
    /// Le détail du son, depuis la pilule.
    OuvrirSon,
    /// Garder l'écran allumé, ou plus.
    Eveil,
    /// Un élément de la pilule, ouverte ou fermée, se prend et se glisse ; sans bouger, un clic l'ajoute ou le retire.
    Tenir(bool, Widget),
    /// Sa tuile, simple ou large.
    Elargir(Widget),
    ModifierPilule,
    PasserEnJeu(bool),
    OuvrirCalendrier,
    OuvrirBatteries,
    /// Le mois d'avant ou d'après ; zéro : celui d'aujourd'hui.
    Mois(i32),
    Notifications,
    /// Ouvre autre chose, et se ferme.
    Aller(&'static str),
}

pub struct Panneau {
    pub p: Plaquette,
    pub ouvert: Option<Detail>,
    pub onglet: usize,
    /// Boutons, en unités de la plaque.
    pub zones: Vec<(Rect, Action)>,
    pub survol: Option<usize>,
    appui: Option<usize>,
    tenu: Option<(Action, Rect)>,
    /// Le prochain essai de la réglette est déjà compté, et ce qu'a duré le dernier, en millisecondes.
    essai_compte: bool,
    rythme: u32,
    /// Ouverte avec le panneau du son, et ce qu'il en montre.
    table: Option<Table>,
    pub son: Son,
    /// Un autre programme a déjà pris Ctrl + Alt + Maj + B : le panneau le dit.
    pub raccourci_pris: bool,
    /// Le panneau explique ce qui va changer, et attend la réponse.
    pub demande: bool,
    /// La pilule s'est ouverte sous la souris : elle se referme quand la souris s'en va.
    pub au_survol: bool,
    /// Le programme qui était devant quand il s'est ouvert.
    pub devant: isize,
    /// Un élément de la pilule que la souris tient.
    pub widget: Option<crate::pilule::Tenu>,
    /// Le calendrier : de combien de mois on s'est éloigné.
    pub mois: i32,
    pub modeles: Modeles,
    /// Un autre programme que l'Explorateur peut ouvrir les dossiers.
    pub dossiers: bool,
}
impl Panneau {
    pub fn nouveau(gfx: &Rc<Gfx>) -> Result<Panneau> {
        Ok(Panneau { p: Plaquette::nouvelle(gfx, w!("Barre Opti Monor - détail"), false)?, ouvert: None, onglet: 0, zones: vec![], survol: None, appui: None, tenu: None, essai_compte: false, rythme: 0, table: None, son: Son::default(), raccourci_pris: false, demande: false, au_survol: false, devant: 0, widget: None, mois: 0, modeles: Modeles::default(), dossiers: false })
    }
}

impl Panneau {
    /// Une réglette est tenue.
    pub fn tient_quelque_chose(&self) -> bool {
        self.tenu.is_some() || self.widget.is_some()
    }
    pub fn tient(&self, a: Action) -> bool {
        self.tenu.is_some_and(|t| t.0 == a)
    }
}

/// Place de la fenêtre du panneau : le plus grand qu'il puisse être.
pub const FENETRE: (f32, f32) = (460.0, 660.0);
/// « Modifier la barre » : sa largeur, ses marges, et où commencent ses lignes.
pub const REGLAGES: f32 = 440.0;
pub const COTE: f32 = 18.0;
pub const DEBUT: f32 = 58.0;
/// Le premier est l'essentiel, sans bande d'onglets ; les autres, « Plus de réglages ».
pub const ONGLETS: [&str; 9] = ["Modifier la barre", "Éléments", "Programmes", "Contenu", "Pilule", "Allure", "Couleurs", "Écrans", "Modèles"];
#[cfg(feature = "scenario")]
pub const ALLURE: usize = 5;
pub const PILULE: usize = 4;
/// Le verre, ses couleurs, et les ambiances prêtes.
pub const COLORIS: usize = 6;
/// L'onglet « Écrans ».
pub const ECRANS: usize = 7;
/// Les dispositions prêtes, et les siennes.
pub const MODELES: usize = 8;
/// Les éléments à glisser : une grille.
const GRILLE: (usize, f32) = (3, 33.0);
const RANG: f32 = 32.0;
/// Le tour des couleurs, en sept arrêts.
const ARC: [u8; 7] = [0, 1, 2, 3, 4, 5, 6];
/// Côté d'une case dans le panneau des icônes rangées, et combien par ligne.
const CASE: f32 = 40.0;
const PAR_LIGNE: usize = 5;
/// Le panneau de « … » : sa largeur, ses icônes par ligne, la hauteur d'un élément.
const RESTE_PAR_LIGNE: usize = 8;
const RESTE: f32 = 24.0 + RESTE_PAR_LIGNE as f32 * CASE;
const RANG_RESTE: f32 = 38.0;
/// Autant de programmes qu'il en tient dans le panneau du son ; le mélangeur de Windows montre le reste.
const VOIX_MONTREES: usize = 6;
/// Les façons de montrer une batterie.
pub const PILES: [(&str, i32); 3] = [("Dans l'anneau", 0), ("Sur l'icône", 1), ("Sans chiffre", 2)];
/// À la place du numéro d'un programme : le micro.
pub const MICRO: usize = usize::MAX;
pub const RAPIDES: &str = "réglages rapides";

/// Un petit écran avec sa barre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Croquis {
    /// La barre par-dessus la fenêtre agrandie, la fenêtre arrêtée à la barre, la fenêtre devant la barre.
    Flotte,
    Arretee,
    /// Repliée en un trait, partie le temps de la fenêtre, partie tout le temps.
    Repliee,
    Effacee,
    Cachee,
    Derriere,
    /// Où sont le logo de Windows et les programmes, de 0 (gauche) à 1 (droite).
    Places(f32, f32),
    /// Une disposition prête.
    Prete(usize),
    /// Des couleurs prêtes.
    Ambiance(usize),
}
/// Une ligne de « Personnaliser ».
#[derive(Clone, Debug, PartialEq)]
pub enum Ligne {
    Titre(&'static str),
    Note(&'static str),
    Ilot(Genre),
    Bascule(&'static str, Champ),
    Choix(&'static str, Champ, Vec<(&'static str, i32)>),
    Reglette(&'static str, Champ, &'static str),
    Couleurs,
    Profils,
    /// Des choix qu'un petit dessin explique mieux qu'un mot.
    Croquis(&'static str, Vec<(Croquis, &'static str, Action)>),
    /// Les appareils dont la batterie est montrée.
    Appareils,
    Tailles,
    /// Tous les éléments, à prendre.
    Elements,
    /// Ce que montre la pilule, ouverte ou fermée, et la hauteur qu'il faut.
    Pilule(bool, f32),
    /// Une des siennes : son nom, et de quoi la renommer, l'exporter ou la retirer.
    Mienne(usize),
    /// Garder celle-ci, en importer une.
    Garder,
    /// Les dossiers s'ouvrent dans celui d'Opti Monor. Montré seulement s'il est là.
    Dossiers,
    /// Vers les autres onglets.
    Plus,
    /// Annuler, tout remettre, fermer.
    Pied,
    Reponses,
    /// Ouvrir Windows sans l'Explorateur (voir `depart_panneau`).
    Depart,
    DepartReponses,
}
impl Ligne {
    pub fn haut(&self) -> f32 {
        match self {
            Ligne::Titre(_) => 25.0,
            Ligne::Note(m) => match t(m).chars().count() {
                0..=66 => 26.0,
                67..=135 => 40.0,
                _ => 54.0,
            },
            Ligne::Elements => Genre::TOUS.len().div_ceil(GRILLE.0) as f32 * GRILLE.1 + 8.0,
            Ligne::Pilule(_, h) => *h,
            Ligne::Ilot(_) => 25.0,
            Ligne::Croquis(..) => 92.0,
            Ligne::Plus => 40.0,
            Ligne::Garder => 40.0,
            Ligne::Pied | Ligne::Reponses | Ligne::DepartReponses => 46.0,
            _ => RANG,
        }
    }
}

impl Barre {
    pub fn lignes(&self, onglet: usize) -> Vec<Ligne> {
        let mut v = self.lignes_de(onglet);
        if !self.panneau.demande && !matches!(v.last(), Some(Ligne::DepartReponses)) {
            v.push(Ligne::Pied);
        }
        v
    }
    fn lignes_de(&self, onglet: usize) -> Vec<Ligne> {
        use Ligne::*;
        match onglet {
            0 => {
                let mut v = vec![
                    Note("Glisse un élément sur la barre pour le déplacer, ou hors d'elle pour le retirer. Ici, un clic le retire ou le remet."),
                    Elements,
                    Tailles,
                    Reglette("Hauteur", Champ::Hauteur, "px"),
                    Reglette("Icônes", Champ::Cote, "px"),
                    Ligne::Croquis("Logo Windows et programmes", vec![(self::Croquis::Places(0.36, 0.52), "Au centre", Action::Disposer(0)), (self::Croquis::Places(0.0, 0.42), "Logo au début", Action::Disposer(1)), (self::Croquis::Places(0.0, 0.16), "À gauche", Action::Disposer(2)), (self::Croquis::Places(0.52, 0.68), "À droite", Action::Disposer(3))]),
                    Choix("Batteries", Champ::Piles, PILES.to_vec()),
                ];
                if crate::barre::ecrans().len() > 1 && self.reglages.oui(Champ::Tous) {
                    v.push(Bascule("Les mêmes réglages sur chaque écran", Champ::Pareil));
                }
                v.push(Plus);
                v
            }
            1 => {
                let mut v = vec![];
                for (c, t) in [(Cote::Gauche, "À gauche"), (Cote::Milieu, "Au milieu"), (Cote::Droite, "À droite")] {
                    v.push(Titre(t));
                    v.extend(self.reglages.ilots.iter().filter(|p| p.cote == c).map(|p| Ilot(p.genre)));
                }
                v
            }
            2 => {
                let mut v = vec![
                    Choix("Titres des fenêtres", Champ::Noms, vec![("Non", 0), ("Devant", 1), ("Toujours", 2)]),
                    Reglette("Longueur des titres", Champ::Large, "px"),
                    Bascule("Aperçu des fenêtres au survol", Champ::Apercus),
                    Reglette("Taille des aperçus", Champ::Vue, "%"),
                    Bascule("Fenêtre en vraie grandeur au survol", Champ::Grandeur),
                    Reglette("Attente avant l'aperçu", Champ::Delai, "ms"),
                    Bascule("Programmes épinglés", Champ::Epingles),
                    Choix("Rechercher ouvre", Champ::Recherche, vec![("La barre", 0), ("Windows", 1)]),
                    Choix("Sur le Web avec", Champ::Web, vec![("Google", 0), ("Duck", 1), ("Brave", 2), ("Bing", 3)]),
                    Bascule("Alt + Espace ouvre la recherche", Champ::Raccourci),
                    Bascule("Alt + Tab de la barre, sans l'Explorateur", Champ::AltTab),
                    Bascule("Montrer les fenêtres de tous les bureaux", Champ::ToutBureau),
                ];
                if self.panneau.dossiers {
                    v.extend([Dossiers, Note("Dossiers, l'explorateur de fichiers d'Opti Monor, pour ce que la barre ouvre. Windows + E aussi, quand elle remplace celle de Windows.")]);
                }
                v
            }
            3 => vec![
                Bascule("Processeur", Champ::Processeur),
                Bascule("Carte graphique", Champ::Graphique),
                Bascule("Mémoire", Champ::Memoire),
                Bascule("Fréquence de l'écran", Champ::Hertz),
                Appareils,
                Choix("Mesures", Champ::Mesures, vec![("Chiffres", 0), ("Anneaux", 1), ("Complet", 2)]),
                Choix("Musique", Champ::Morceau, vec![("Pochette", 0), ("Titre", 1), ("Tout", 2)]),
                Bascule("Écrire « Jeu » ou « Bureautique »", Champ::Etat),
                Choix("Date", Champ::Jourdate, vec![("Non", 0), ("Mer. 30 déc.", 1), ("30/12/2026", 2)]),
                Bascule("Secondes", Champ::Secondes),
                Bascule(if self.reglages.pose(Genre::Musique).montre { "Heure, date et musique sur une ligne" } else { "Heure et date sur une ligne" }, Champ::Ligne),
                Bascule("Notifications à côté de l'heure", Champ::Cloche),
                Choix("Clic du milieu", Champ::Milieu, vec![("Rien", 0), ("Bureau", 1), ("Muet", 2), ("Tâches", 3)]),
            ],
            4 => vec![
                Titre("Fermée : glisse pour ranger, clique pour retirer ou ajouter"),
                Ligne::Pilule(false, self.reglages.pilule.haut(false)),
                Titre("Ouverte : pareil, et le petit bouton rend une tuile large"),
                Ligne::Pilule(true, self.reglages.pilule.haut(true)),
                Bascule("Ne pas montrer ailleurs ce que montre la pilule", Champ::PSeul),
                Bascule("La pilule et l'heure s'ouvrent sous la souris", Champ::PSurvol),
            ],
            MODELES => {
                let m = &self.panneau.modeles;
                let mut v = vec![
                    Ligne::Croquis("En un clic", (0..3).map(|n| (self::Croquis::Prete(n), PRETES[n].0, Action::Disposition(Geste::Prete(n)))).collect()),
                    Ligne::Croquis("Ou encore", (3..PRETES.len()).map(|n| (self::Croquis::Prete(n), PRETES[n].0, Action::Disposition(Geste::Prete(n)))).collect()),
                    Note("Ta taille et tes couleurs restent. La flèche en bas à gauche remet la barre comme avant."),
                    Titre("Les tiennes"),
                ];
                if m.miennes.liste.is_empty() {
                    v.push(Note("Garde la barre comme elle est maintenant, pour la retrouver plus tard ou sur un autre PC."));
                }
                v.extend((0..m.miennes.liste.len()).map(Mienne));
                v.extend(m.ennui.map(Note));
                if m.miennes.liste.len() < crate::dispositions::AU_PLUS { v.push(Garder) } else { v.push(Note(crate::dispositions::PLEIN)) }
                v
            }
            COLORIS => {
                let ambiances = |de: std::ops::Range<usize>| de.map(|n| (self::Croquis::Ambiance(n), AMBIANCES[n].0, Action::Disposition(Geste::Ambiance(n)))).collect();
                let mut v = vec![Ligne::Croquis("Ambiances", ambiances(0..4)), Ligne::Croquis("Ou encore", ambiances(4..8)), Bascule("Effet de transparence", Champ::Transparence)];
                if self.reglages.oui(Champ::Transparence) {
                    v.push(Reglette("Opacité", Champ::Verre, "%"));
                }
                v.push(Choix("Thème", Champ::Theme, vec![("Fond d'écran", 0), ("Clair", 1), ("Sombre", 2), ("Le mien", 3)]));
                if self.reglages.de(Champ::Theme) == 3 {
                    v.extend([Reglette("Couleur du fond", Champ::Teinte, ""), Reglette("Intensité", Champ::Vivacite, "%"), Reglette("Clarté", Champ::Clarte, "%")]);
                }
                v.push(Couleurs);
                if self.reglages.de(Champ::Couleur) == 9 {
                    v.push(Reglette("Ma couleur", Champ::Vive, ""));
                }
                v
            }
            ECRANS if self.panneau.demande => vec![
                Titre("Avant de remplacer la barre de Windows"),
                Note("L'Explorateur de Windows se ferme et rend sa mémoire. Tes programmes ouverts et tes fichiers ne bougent pas."),
                Titre("Ce qui change"),
                Note("Les Paramètres et les applications du Store s'ouvrent sans l'Explorateur. La première prend deux secondes environ."),
                Note("Avec Wallpaper Engine, ou s'il te manque quelque chose, garde le bureau de Windows : sa mémoire n'est alors pas rendue."),
                Titre("Pour revenir"),
                Note(if self.panneau.raccourci_pris { "Le même interrupteur. Ctrl + Alt + Maj + B est déjà pris par un autre programme. Aucun réglage de Windows n'est changé." } else { "Ctrl + Alt + Maj + B à tout moment, ou le même interrupteur. Aucun réglage de Windows n'est changé." }),
                Reponses,
            ],
            ECRANS if crate::depart_panneau::demande() => crate::depart_panneau::explication(),
            ECRANS => {
                let mut v = vec![Bascule("Remplacer la barre de Windows", Champ::Remplacer)];
                v.push(Note(if self.panneau.raccourci_pris { "Celle de Windows revient dès que celle-ci se ferme. Ctrl + Alt + Maj + B est déjà pris par un autre programme." } else { "Celle de Windows revient dès que celle-ci se ferme. Ctrl + Alt + Maj + B la rend à tout moment." }));
                if interface::perdu() && !self.reglages.oui(Champ::Remplacer) {
                    v.extend(interface::mot().map(Note));
                } else if interface::renonce() && !self.reglages.oui(Champ::Remplacer) {
                    v.push(Note("L'Explorateur s'est arrêté deux fois de suite : la barre de Windows est revenue. Tu peux réessayer, ou garder le bureau de Windows."));
                }
                if !self.reglages.oui(Champ::Remplacer) {
                    v.extend(remplacer::mot().map(Note));
                }
                if self.reglages.oui(Champ::Remplacer) {
                    v.push(Bascule("Garder le bureau de Windows", Champ::Explorateur));
                    v.push(Note(interface::mot().filter(|_| remplacer::actif() || interface::perdu()).or(remplacer::mot()).unwrap_or(if self.reglages.oui(Champ::Explorateur) {
                        "La barre de Windows est seulement cachée : l'Explorateur garde sa mémoire."
                    } else {
                        "L'Explorateur est fermé et sa mémoire rendue. Les Paramètres et les applications du Store s'ouvrent sans lui."
                    })));
                    if !self.reglages.oui(Champ::Explorateur) {
                        v.push(Bascule("Son des notifications", Champ::Tinte));
                        crate::depart_panneau::lignes(&mut v);
                    }
                }
                v.push(Note(if interface::tenue() { "Si plus rien ne répond : Ctrl + Maj + Échap, Exécuter une nouvelle tâche, puis explorer.exe." } else { "Si plus rien ne répond : Ctrl + Maj + Échap, puis Explorateur Windows et Redémarrer." }));
                let ecrans = crate::barre::ecrans().len();
                if ecrans > 1 {
                    v.push(Bascule("Une barre sur chaque écran", Champ::Tous));
                    v.push(if self.reglages.oui(Champ::Tous) {
                        Bascule("Chaque écran montre ses fenêtres", Champ::Siennes)
                    } else {
                        Choix("Écran", Champ::Ecran, [("1er", 0), ("2e", 1), ("3e", 2), ("4e", 3)].into_iter().take(ecrans).collect())
                    });
                    if self.reglages.oui(Champ::Remplacer) && !self.reglages.oui(Champ::Tous) {
                        v.push(Note(if self.reglages.oui(Champ::Explorateur) { "Les autres écrans gardent la barre de Windows." } else { "Sans l'Explorateur, les autres écrans n'ont pas de barre." }));
                    }
                }
                let facons = |de: std::ops::Range<usize>| de.map(|n| (FACONS[n].0, FACONS[n].1, Action::Facon(n))).collect();
                v.push(Ligne::Croquis("Quand une fenêtre va jusqu'en bas", facons(0..3)));
                v.push(Ligne::Croquis("Ou encore", facons(3..6)));
                match (self.facon(), self.reglages.de(Champ::Fenetres)) {
                    (crate::repli::SE_REPLIE, _) => v.push(Note("Il ne reste qu'un petit trait. Elle s'ouvre quand la souris va au bord, avec la touche Windows, ou si un programme t'appelle.")),
                    (crate::repli::RESTE, 0) => v.push(Note("Elle peut couvrir le bas d'une fenêtre. « Se replie » : il ne reste qu'un petit trait.")),
                    _ => {}
                }
                v.push(Choix("Animations", Champ::Animations, vec![("Comme Windows", 0), ("Toujours", 1), ("Jamais", 2)]));
                if self.reglages.de(Champ::Animations) == 0 && self.mouvement.reduced {
                    v.push(Note("Les animations sont coupées dans Windows. « Toujours » les montre quand même ici."));
                }
                v
            }
            _ => {
                let mut v = vec![Choix("Forme", Champ::Colle, vec![("Îlots", 0), ("Collée au bord", 1)]), Choix("Bord de l'écran", Champ::Haut, vec![("En bas", 0), ("En haut", 1)]), Tailles, Reglette("Hauteur", Champ::Hauteur, "px")];
                if !self.profils.is_empty() {
                    v.push(Profils);
                }
                v.extend([Reglette("Icônes", Champ::Cote, "px"), Reglette("Écart entre les programmes", Champ::Serre, "px"), Reglette("Écart des petites icônes", Champ::Petites, "%")]);
                // Collée au bord, il n'y a plus d'îlots à arrondir ni à écarter.
                if !self.collee() {
                    v.extend([Reglette("Arrondi", Champ::Rond, "%"), Reglette("Écart entre les îlots", Champ::Jour, "px")]);
                }
                v.push(Choix("Position", Champ::Centre, vec![("Étalée", 0), ("À gauche", 2), ("Au centre", 1), ("À droite", 3)]));
                if !self.collee() {
                    v.push(Bascule("Réunir les îlots", Champ::Reunis));
                }
                v
            }
        }
    }
    fn dim_detail(&self, d: Detail) -> (f32, f32) {
        let (l, h) = match d {
            // Pendant qu'un élément de la pilule se glisse, le panneau ne change pas de taille sous la souris.
            Detail::Reglages => (REGLAGES, self.panneau.widget.as_ref().map_or_else(|| DEBUT + self.lignes(self.panneau.onglet).iter().map(Ligne::haut).sum::<f32>() + 20.0, |u| u.haut)),
            Detail::Caches => {
                let n = self.caches.len().max(1);
                (24.0 + n.min(PAR_LIGNE) as f32 * CASE, 24.0 + n.div_ceil(PAR_LIGNE) as f32 * CASE)
            }
            Detail::Reste => (RESTE, self.places_du_reste().1),
            Detail::Son => (340.0, self.haut_son()),
            Detail::Ilot(Genre::Pilule) => self.dim_pilule(),
            Detail::Ilot(Genre::Mode) => (300.0, if self.opti.is_some() { 218.0 } else { 134.0 }),
            Detail::Ilot(Genre::Musique) => (320.0, 176.0),
            Detail::Ilot(Genre::Systeme) => (320.0, 226.0 + 26.0 * self.suivi.mesures.lock().map_or(1, |m| m.ecrans.len()) as f32),
            Detail::Ilot(Genre::Batteries) => (320.0, 62.0 + 46.0 * self.batteries.len().max(1) as f32),
            // Six semaines, toujours : changer de mois ne fait pas bouger le panneau.
            Detail::Ilot(_) => (320.0, 410.0),
        };
        (l, h.min(FENETRE.1))
    }

    pub fn ouvrir(&mut self, d: Detail) -> Result<()> {
        if self.panneau.ouvert == Some(d) {
            // Un clic sur la pilule déjà ouverte par la souris la garde ouverte.
            if std::mem::take(&mut self.panneau.au_survol) {
                return Ok(());
            }
            return self.fermer_panneau();
        }
        (self.panneau.au_survol, self.panneau.devant, self.panneau.mois, self.panneau.widget) = (false, 0, 0, None);
        self.revenir_au_bord(false)?;
        self.panneau.ouvert = Some(d);
        self.changer_d_edition(d == Detail::Reglages);
        self.panneau.survol = None;
        if d == Detail::Reglages {
            self.lire_les_dispositions();
            self.panneau.dossiers = self.reglages.dossiers.is_some() || crate::dossier::le_notre().is_some();
        }
        if matches!(d, Detail::Son | Detail::Ilot(Genre::Pilule)) {
            let t = Table::ouvrir(self.s.f.0 as isize, crate::M_SON);
            (self.panneau.son, self.panneau.table) = (t.lire(), Some(t));
        } else {
            self.panneau.table = None;
        }
        self.dire_vue();
        self.replacer_panneau()
    }
    /// Le met au-dessus de ce qui l'a ouvert, à la bonne taille.
    pub fn replacer_panneau(&mut self) -> Result<()> {
        crate::etape("le panneau");
        let Some(d) = self.panneau.ouvert else { return Ok(()) };
        let Some(style) = self.style.clone_leger() else { return Ok(()) };
        let k = self.k;
        let ancre = match d {
            Detail::Reste if self.ilot(Genre::Reste).place.w > 0.0 => self.place_de(Cible::Reste),
            Detail::Ilot(g) if self.a_sa_place(g) => self.place_de(Cible::Ilot(g)),
            Detail::Caches if self.a_sa_place(Genre::Avis) && !self.caches.is_empty() => self.place_de(Cible::Caches),
            Detail::Son if self.a_sa_place(Genre::Son) => self.place_de(Cible::Son),
            Detail::Son if self.a_sa_place(Genre::Pilule) => self.place_de(Cible::Ilot(Genre::Pilule)),
            // Ouverts depuis la pilule, sans avoir leur propre élément sur la barre.
            Detail::Ilot(Genre::Heure | Genre::Batteries) if self.a_sa_place(Genre::Pilule) => self.place_de(Cible::Ilot(Genre::Pilule)),
            Detail::Caches | Detail::Reste | Detail::Son => return self.fermer_panneau(),
            Detail::Ilot(_) => return self.fermer_panneau(),
            // « Personnaliser » se met au bout de la barre, pour qu'on voie les îlots changer.
            Detail::Reglages => {
                let e = en_rect(self.ecran);
                rect(e.right() - 60.0 * k, self.place_barre().y, 40.0 * k, self.place_barre().h)
            }
        };
        let (l, h) = self.dim_detail(d);
        let haut = self.reglages.oui(Champ::Haut);
        let jour = 8.0 * k;
        let (fl, fh) = ((FENETRE.0 + 2.0 * MARGE) * k, (FENETRE.1 + 2.0 * MARGE) * k);
        let e = en_rect(self.ecran);
        let bord = (MARGE - 10.0) * k;
        let x = entre(ancre.cx() - fl / 2.0, e.x - bord, e.right() - fl + bord).round();
        let y = if haut { ancre.bottom() + jour - MARGE * k } else { ancre.y - jour - fh + MARGE * k }.round();
        self.panneau.p.poser(rect(x, y, fl.round(), fh.round()), &self.gfx, &self.decor, &style, &self.palette)?;
        // Dans sa fenêtre, au plus près de son îlot.
        let (pl, ph) = ((l * k).round(), (h * k).round());
        let px = entre(ancre.cx() - x - pl / 2.0, MARGE * k, fl - MARGE * k - pl).round();
        let py = if haut { MARGE * k } else { fh - MARGE * k - ph }.round();
        let but = rect(px, py, pl, ph);
        let large = ancre.w.min(but.w);
        let cx = entre(ancre.cx() - x, but.x + large / 2.0, but.right() - large / 2.0);
        let depuis = rect(cx - large / 2.0, if haut { but.y } else { but.bottom() - ancre.h }, large, ancre.h);
        self.peindre_panneau()?;
        self.panneau.p.aller(depuis, Shape { rect: but, radius: 20.0 * k }, (0.5, if haut { 0.0 } else { 1.0 }), &self.mouvement)?;
        self.eclairer()
    }
    /// Où est la barre à l'écran.
    pub fn place_barre(&self) -> Rect {
        let i = self.ilots.iter().find(|i| i.place.w > 0.0).map(|i| i.place).unwrap_or(rect(0.0, (MARGE * self.k).round(), 1.0, self.taille.barre * self.k));
        rect(self.coin.0 as f32, self.coin.1 as f32 + i.y, self.dim.0, i.h)
    }
    pub fn fermer_panneau(&mut self) -> Result<()> {
        if self.panneau.ouvert.take().is_some() {
            crate::depart_panneau::agir(crate::depart_panneau::Geste::Annuler);
            self.finir_le_nom(true);
            (self.panneau.tenu, self.panneau.table, self.panneau.demande, self.panneau.au_survol, self.panneau.widget) = (None, None, false, false, None);
            self.changer_d_edition(false);
            self.dire_vue();
            self.panneau.p.fermer(&self.mouvement)?;
            self.compter(T_FINIR, 100);
        }
        Ok(())
    }
    pub fn repeindre_panneau(&mut self) -> Result<()> {
        // Pendant qu'on fait glisser une réglette, elle se repeint déjà toute seule.
        if let Some(d) = self.panneau.ouvert.filter(|_| !self.panneau.tient_quelque_chose()) {
            // La musique qui s'arrête retire sa tuile.
            let r = self.panneau.p.verre.target().rect;
            let parti = d == Detail::Reste && self.ilot(Genre::Reste).place.w == 0.0;
            if parti || matches!(d, Detail::Ilot(Genre::Pilule) | Detail::Reste) && (self.dim_detail(d).1 * self.k - r.h).abs() > 2.0 {
                return self.replacer_panneau();
            }
            self.peindre_panneau()?;
        }
        Ok(())
    }

    pub fn souris_panneau(&mut self, dehors: bool) -> Result<()> {
        let (x, y) = self.panneau.p.dedans(self.pointeur(), self.k);
        if let Some((c, r)) = self.panneau.tenu {
            return self.glisser(c, (x - r.x) / r.w);
        }
        if self.panneau.widget.is_some() {
            return self.suivre_widget();
        }
        if dehors {
            self.quitter_pilule();
        }
        let s = if dehors { None } else { self.panneau.zones.iter().position(|z| z.0.contains(x, y)) };
        if s != self.panneau.survol {
            self.panneau.survol = s;
            self.peindre_panneau()?;
        }
        Ok(())
    }
    pub fn appuyer_panneau(&mut self) -> Result<()> {
        self.souris_panneau(false)?;
        self.panneau.appui = self.panneau.survol;
        if let Some((_, Action::Prendre(g))) = self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).copied() {
            self.prendre(g, true);
            return Ok(());
        }
        if let Some((_, Action::Tenir(ouverte, w))) = self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).copied() {
            unsafe { SetCapture(self.panneau.p.s.saisie) };
            self.tenir_widget(ouverte, w);
            return Ok(());
        }
        if let Some((r, a @ (Action::Glisser(_) | Action::GlisserSon(_)))) = self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).copied() {
            unsafe { SetCapture(self.panneau.p.s.saisie) };
            self.panneau.tenu = Some((a, r));
            return self.souris_panneau(false);
        }
        Ok(())
    }
    pub fn relacher_panneau(&mut self) -> Result<()> {
        let appui = self.panneau.appui.take();
        if self.panneau.widget.is_some() {
            let _ = unsafe { ReleaseCapture() };
            return self.lacher_widget();
        }
        if let Some((a, _)) = self.panneau.tenu.take() {
            let _ = unsafe { ReleaseCapture() };
            if let Action::GlisserSon(_) = a {
                return self.peindre_panneau();
            }
            self.arreter(T_REGLAGE);
            self.panneau.essai_compte = false;
            return self.appliquer(true);
        }
        self.souris_panneau(false)?;
        match appui.filter(|a| Some(*a) == self.panneau.survol).and_then(|n| self.panneau.zones.get(n)).copied() {
            Some((_, a)) => self.agir(a),
            None => Ok(()),
        }
    }
    /// Montre où en est la réglette, pendant qu'elle est tenue.
    pub fn essayer_la_reglette(&mut self) -> Result<()> {
        self.arreter(T_REGLAGE);
        self.panneau.essai_compte = false;
        let debut = std::time::Instant::now();
        let r = self.appliquer(false);
        self.panneau.rythme = debut.elapsed().as_millis() as u32;
        r
    }
    /// Plus personne ne tient la réglette, sans qu'un clic l'ait relâchée : elle garde la valeur où elle est.
    pub fn lacher_la_reglette(&mut self) -> Result<()> {
        if self.panneau.tenu.is_some() { self.relacher_panneau() } else { Ok(()) }
    }
    /// Un clic droit : les icônes rangées et les tuiles de la pilule ont leur menu.
    pub fn droit_panneau(&mut self) -> Result<()> {
        self.souris_panneau(false)?;
        if self.panneau.ouvert == Some(Detail::Ilot(Genre::Pilule)) {
            let (x, y) = self.panneau.p.dedans(self.pointeur(), self.k);
            if let Some((w, ..)) = self.tuiles().into_iter().find(|t| t.2.contains(x, y)) {
                // Il attend une réponse : il s'ouvre une fois la barre libre.
                let _ = unsafe { PostMessageW(Some(self.s.f), crate::M_MENU, WPARAM(2 + w as usize), LPARAM(0)) };
            }
            return Ok(());
        }
        match self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).map(|z| z.1) {
            Some(Action::Avis(n)) => self.caches.get(n).into_iter().for_each(|a| self.suivi_avis.cliquer(a, Clic::Droit, self.pointeur())),
            Some(Action::Icone(n)) => self.avis.get(n).into_iter().for_each(|a| self.suivi_avis.cliquer(a, Clic::Droit, self.pointeur())),
            Some(Action::Programme(n)) => {
                let _ = unsafe { PostMessageW(Some(self.s.f), crate::M_MENU, WPARAM(crate::DU_RESTE + n), LPARAM(0)) };
            }
            _ => {}
        }
        Ok(())
    }
    fn glisser(&mut self, a: Action, part: f32) -> Result<()> {
        let c = match a {
            Action::Glisser(c) => c,
            Action::GlisserSon(qui) => return self.mettre_le_son(qui, (part.clamp(0.0, 1.0) * 100.0).round() / 100.0),
            _ => return Ok(()),
        };
        let (mini, maxi) = bornes(c);
        let pas = if c == Champ::Delai { 50.0 } else { 1.0 };
        let v = ((mini as f32 + part.clamp(0.0, 1.0) * (maxi - mini) as f32) / pas).round() * pas;
        if v as i32 != self.reglages.de(c) {
            self.reglages.mettre(c, v as i32);
            self.peindre_panneau()?;
            // Une image à la fois : la suivante attend au moins le temps qu'a pris la dernière, et la souris qui bouge ne la repousse pas.
            if !std::mem::replace(&mut self.panneau.essai_compte, true) {
                self.compter(T_REGLAGE, self.panneau.rythme.clamp(30, 3000));
            }
        }
        Ok(())
    }

    pub fn agir(&mut self, a: Action) -> Result<()> {
        match a {
            Action::Musique(o) => self.musique.ordre(o),
            Action::Avis(n) => {
                if let Some(a) = self.caches.get(n) {
                    self.suivi_avis.cliquer(a, Clic::Gauche, self.pointeur());
                }
                return self.fermer_panneau();
            }
            Action::Icone(n) => return self.agir_sur(Cible::Avis(n)),
            Action::Programme(n) => return self.agir_sur(Cible::Programme(n)),
            Action::Element(g) => return self.agir_sur(Barre::cible_de(g)),
            Action::Teinter(g) => {
                self.reglages.teinter(g, COULEURS.len() as u8);
                return self.appliquer(true);
            }
            Action::OuvrirOpti => {
                if let Some(d) = &self.opti {
                    self.ouvrir_programme(&crate::donnees::application(d).to_string_lossy());
                }
                return self.fermer_panneau();
            }
            Action::Personnaliser => {
                self.panneau.onglet = 0;
                return self.ouvrir(Detail::Reglages);
            }
            Action::Prendre(g) => return self.agir(Action::Montrer(g)),
            Action::Disposition(g) => return self.disposition_choisie(g),
            Action::Dossiers(oui) => {
                self.reglages.dossiers = oui.then(|| crate::dossier::LE_NOTRE.to_string());
                return self.appliquer(true);
            }
            Action::Depart(g) => {
                crate::depart_panneau::agir(g);
                self.panneau.survol = None;
                return self.replacer_panneau();
            }
            Action::Annuler => return self.annuler(),
            Action::Refaire => return self.refaire_le_geste(),
            Action::Fermer => return self.fermer_panneau(),
            Action::Taille(n) => {
                self.reglages.mettre_taille(n);
                return self.appliquer(true);
            }
            Action::Disposer(n) => {
                self.reglages.disposer(n);
                return self.appliquer(true);
            }
            Action::Batterie(n) => {
                if let Some(b) = self.batteries.get(n) {
                    self.reglages.basculer_batterie(&b.nom);
                    return self.appliquer(true);
                }
            }
            Action::Regler(Champ::Pareil, v) => {
                self.reglages.separer_les_barres(v == 0, crate::barre::ecrans().len());
                return self.appliquer(true);
            }
            Action::Onglet(n) => {
                crate::depart_panneau::agir(crate::depart_panneau::Geste::Annuler);
                self.finir_le_nom(true);
                (self.panneau.modeles.a_retirer, self.panneau.modeles.ennui) = (None, None);
                self.panneau.onglet = n;
                self.panneau.demande = false;
                self.panneau.survol = None;
                return self.replacer_panneau();
            }
            Action::Glisser(_) | Action::GlisserSon(_) => {}
            Action::CouperSon(qui) => {
                let d = match qui {
                    None => Demande::Couper,
                    Some(MICRO) => Demande::CouperMicro,
                    Some(n) => match self.panneau.son.voix.get(n) {
                        Some(v) => Demande::CouperVoix(v.cle.clone()),
                        None => return Ok(()),
                    },
                };
                return self.demander_au_son(d);
            }
            Action::Sortie(n) => {
                if let Some(s) = self.panneau.son.sorties.get(n).filter(|s| !s.choisie) {
                    let d = Demande::Sortie(s.id.clone());
                    return self.demander_au_son(d);
                }
            }
            Action::OuvrirSon => return self.ouvrir(Detail::Son),
            Action::Eveil => return self.basculer_eveil(),
            Action::Tenir(ouverte, w) => {
                self.reglages.pilule.basculer(ouverte, w);
                return self.appliquer(true);
            }
            Action::Elargir(w) => {
                self.reglages.pilule.elargir(w);
                return self.appliquer(true);
            }
            Action::ModifierPilule => {
                self.panneau.onglet = PILULE;
                return self.ouvrir(Detail::Reglages);
            }
            Action::PasserEnJeu(jeu) => return self.passer_en_jeu(jeu),
            Action::OuvrirCalendrier => return self.ouvrir(Detail::Ilot(Genre::Heure)),
            Action::OuvrirBatteries => return self.ouvrir(Detail::Ilot(Genre::Batteries)),
            Action::Mois(n) => {
                self.panneau.mois = if n == 0 { 0 } else { (self.panneau.mois + n).clamp(-1200, 1200) };
                return self.peindre_panneau();
            }
            Action::Notifications => {
                self.fermer_panneau()?;
                self.ouvrir_les_notifications();
            }
            Action::Aller(quoi) => {
                self.fermer_panneau()?;
                if quoi == RAPIDES {
                    windows_et(Some(VK_A));
                } else {
                    self.ouvrir_programme(quoi);
                }
            }
            // La place de l'Explorateur ne se prend pas sans avoir dit ce qui change.
            Action::Regler(c, v) if c == Champ::Remplacer && v == 1 || c == Champ::Explorateur && v == 0 && self.reglages.oui(Champ::Remplacer) => {
                self.panneau.demande = true;
                self.panneau.survol = None;
                return self.replacer_panneau();
            }
            Action::Repondre(r) => {
                self.panneau.demande = false;
                self.panneau.survol = None;
                let Some(garder) = r else { return self.replacer_panneau() };
                self.reglages.mettre(Champ::Explorateur, garder as i32);
                self.reglages.mettre(Champ::Remplacer, 1);
                self.appliquer(true)?;
                return self.replacer_panneau();
            }
            Action::Facon(n) => {
                self.reglages.mettre(Champ::Cacher, FACONS[n].2);
                self.reglages.mettre(Champ::Fenetres, FACONS[n].3);
                return self.appliquer(true);
            }
            Action::Regler(c, v) => {
                self.reglages.mettre(c, v);
                return self.appliquer(true);
            }
            Action::Montrer(g) => {
                let oui = self.reglages.pose(g).montre;
                // Il en faut un pour rouvrir le menu.
                if !oui || Genre::TOUS.iter().filter(|g| self.reglages.pose(**g).montre).count() > 1 {
                    self.reglages.montrer(g, !oui);
                }
                self.appliquer(true)?;
                return self.lire_avis();
            }
            Action::Deplacer(g, droite) => {
                self.reglages.deplacer(g, droite);
                return self.appliquer(true);
            }
            Action::Profil(n) => {
                self.reglages.profil = n.checked_sub(1).and_then(|n| self.profils.get(n)).map(|p| p.nom.clone());
                self.reglages.mettre(Champ::Hauteur, 0);
                self.reglages.mettre(Champ::Cote, 0);
                return self.appliquer(true);
            }
            Action::Remettre => {
                self.reglages.remettre();
                return self.appliquer(true);
            }
        }
        Ok(())
    }

    pub fn peindre_panneau(&mut self) -> Result<()> {
        let Some(d) = self.panneau.ouvert else { return Ok(()) };
        let (l, h) = self.dim_detail(d);
        let mut zones = vec![];
        let images: Vec<(String, Option<Rc<Bitmap>>)> = if d == Detail::Son { self.panneau.son.voix.iter().map(|v| (self.c.nom(&v.cle, &v.chemin), if v.chemin.is_empty() { None } else { self.c.icone(&v.cle, &v.chemin).flatten() })).collect() } else { vec![] };
        let programmes: Vec<Option<Rc<Bitmap>>> = if d == Detail::Reste { self.entrees.iter().skip(self.cases.len()).map(|e| self.c.icone(&e.cle, &e.chemin).flatten()).collect() } else { vec![] };
        self.panneau.p.calque.paint(l, h, self.k, |p| match d {
            Detail::Reglages => self.peindre_reglages(p, l, &mut zones),
            Detail::Caches => self.peindre_caches(p, &mut zones),
            Detail::Reste => self.peindre_reste(p, &programmes, &mut zones),
            Detail::Son => self.peindre_son(p, l, h, &images, &mut zones),
            Detail::Ilot(Genre::Pilule) => self.peindre_pilule(p, &mut zones),
            Detail::Ilot(g) => self.peindre_detail(p, g, l, h, &mut zones),
        })?;
        self.panneau.zones = zones;
        Ok(())
    }

    fn peindre_caches(&self, p: &Painter, zones: &mut Vec<(Rect, Action)>) {
        for (n, a) in self.caches.iter().enumerate() {
            let z = rect(12.0 + (n % PAR_LIGNE) as f32 * CASE, 12.0 + (n / PAR_LIGNE) as f32 * CASE, CASE, CASE);
            if self.panneau.survol == Some(n) {
                p.fill(z.inset(2.0, 2.0), 11.0, self.palette.raised);
            }
            match self.image_avis(&a.id) {
                Some(b) => p.image_fit(&crate::encre::pour(&b, self.palette.dark), z.center(18.0, 18.0), 1.0),
                None => p.icon('\u{ECAA}', z, 15.0, self.palette.dim),
            }
            zones.push((z, Action::Avis(n)));
        }
    }

    // ---------------------------------------------------- Le reste de la barre ------

    /// Où va chaque chose : les programmes en trop, les éléments repliés, puis les icônes près de l'heure. Et la hauteur du panneau.
    fn places_du_reste(&self) -> (Vec<(Rect, Action)>, f32) {
        let mut v = vec![];
        let mut y = 12.0;
        let grille = |v: &mut Vec<(Rect, Action)>, y: &mut f32, l: Vec<Action>| {
            if l.is_empty() {
                return;
            }
            let n = l.len();
            v.extend(l.into_iter().enumerate().map(|(i, a)| (rect(12.0 + (i % RESTE_PAR_LIGNE) as f32 * CASE, *y + (i / RESTE_PAR_LIGNE) as f32 * CASE, CASE, CASE), a)));
            *y += n.div_ceil(RESTE_PAR_LIGNE) as f32 * CASE + 6.0;
        };
        grille(&mut v, &mut y, if self.en_trop() > 0 { (self.cases.len()..self.entrees.len()).map(Action::Programme).collect() } else { vec![] });
        // Dans l'ordre de la barre.
        for p in self.reglages.ilots.iter().filter(|p| self.replie(p.genre) && p.genre != Genre::Avis) {
            v.push((rect(12.0, y, RESTE - 24.0, RANG_RESTE), Action::Element(p.genre)));
            y += RANG_RESTE;
        }
        if self.replie(Genre::Avis) {
            y += if v.is_empty() { 0.0 } else { 6.0 };
            grille(&mut v, &mut y, (0..self.avis.len()).map(Action::Icone).chain((0..self.caches.len()).map(Action::Avis)).collect());
        }
        (v, y + 6.0)
    }
    fn peindre_reste(&self, p: &mut Painter, programmes: &[Option<Rc<Bitmap>>], zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        *zones = self.places_du_reste().0;
        for (n, (z, a)) in zones.iter().enumerate() {
            let dessus = self.panneau.survol == Some(n);
            let image = |p: &Painter, i: Option<Rc<Bitmap>>, cote: f32| match i {
                Some(b) => p.image_fit(&crate::encre::pour(&b, pal.dark), z.center(cote, cote), 1.0),
                None => p.icon('\u{ECAA}', *z, 15.0, pal.dim),
            };
            if dessus && !matches!(a, Action::Element(Genre::Fenetre)) {
                p.fill(z.inset(2.0, 2.0), 11.0, pal.raised);
            }
            match a {
                Action::Programme(i) => {
                    let Some(e) = self.entrees.get(*i) else { continue };
                    let actif = e.fenetres.contains(&self.devant);
                    image(p, programmes.get(i.wrapping_sub(self.cases.len())).cloned().flatten(), 24.0);
                    // Le même repère que sur la barre.
                    match (actif, e.fenetres.len().min(3)) {
                        (true, _) => p.fill(rect(z.cx() - 7.0, z.bottom() - 5.0, 14.0, 3.0), 1.5, pal.text),
                        (false, f) => (0..f).for_each(|i| p.circle(z.cx() + (i as f32 - (f as f32 - 1.0) / 2.0) * 5.0, z.bottom() - 3.5, 1.6, pal.dim)),
                    }
                }
                Action::Icone(i) => image(p, self.avis.get(*i).and_then(|a| self.image_avis(&a.id)), 18.0),
                Action::Avis(i) => image(p, self.caches.get(*i).and_then(|a| self.image_avis(&a.id)), 18.0),
                Action::Element(g) => {
                    crate::modifier::peindre_dessin(p, Some(*g), rect(z.x + 6.0, z.y, 28.0, z.h), 15.0, pal);
                    // Ce qu'il montrait sur la barre, au bout de la ligne ; un bouton n'a que son nom.
                    let m = match g {
                        Genre::Mode | Genre::Systeme | Genre::Batteries | Genre::Pilule | Genre::Langue => self.contenu(*g, false),
                        _ => vec![],
                    };
                    let l = crate::dessin::largeur(&m, p.shared()).min(z.w - 130.0);
                    let nom = match (g, &self.piste, self.titre_de_devant()) {
                        (Genre::Musique, Some(m), _) => m.titre.clone(),
                        (Genre::Fenetre, _, Some((nom, titre))) => if titre.is_empty() { nom } else { titre },
                        _ => t(g.nom()).to_string(),
                    };
                    p.text(&nom, rect(z.x + 42.0, z.y, z.w - 42.0 - l - 16.0, z.h), style(12.5, 550, pal.text, Align::Left));
                    if l > 0.0 {
                        p.inner(rect(z.right() - l - 8.0, z.y, l, z.h), |p| crate::dessin::peindre(&m, p, 0.0, pal));
                    }
                }
                _ => {}
            }
        }
    }

    // --------------------------------------------------------------- Le son ------

    /// Les sorties montrées : quatre au plus, la choisie toujours.
    fn sorties_montrees(&self) -> Vec<usize> {
        let s = &self.panneau.son.sorties;
        let choisie = s.iter().position(|s| s.choisie);
        let mut v: Vec<usize> = (0..s.len()).filter(|n| Some(*n) != choisie).take(3).chain(choisie).collect();
        v.sort();
        v
    }
    fn haut_son(&self) -> f32 {
        let (s, v) = (self.sorties_montrees().len(), self.panneau.son.voix.len().min(VOIX_MONTREES));
        let groupe = |n: usize, h: f32| if n > 0 { 28.0 + n as f32 * h } else { 0.0 };
        92.0 + groupe(s, 32.0) + groupe(v, 36.0) + 58.0
    }
    pub fn dire_son(&self) -> String {
        match self.etats.son {
            None => t("Aucune sortie audio").into(),
            Some((_, true)) => t("Son coupé").into(),
            Some((v, _)) => tf("Volume : %1", &[&pour_cent(v)]),
        }
    }
    /// Le panneau du son a de nouvelles valeurs, venues de Windows.
    pub fn lire_son(&mut self) -> Result<()> {
        // Une réglette tenue ne saute pas sous la souris.
        let Some(t) = self.panneau.table.as_ref().filter(|_| self.panneau.tenu.is_none()) else { return Ok(()) };
        let s = t.lire();
        if s == self.panneau.son {
            return Ok(());
        }
        let avant = self.haut_son();
        self.panneau.son = s;
        if self.panneau.ouvert != Some(Detail::Son) || self.haut_son() == avant { self.peindre_panneau() } else { self.replacer_panneau() }
    }
    fn demander_au_son(&mut self, d: Demande) -> Result<()> {
        if let Some(t) = &self.panneau.table {
            self.panneau.son.prevoir(&d);
            t.demander(d);
        }
        self.peindre_panneau()
    }
    fn mettre_le_son(&mut self, qui: Option<usize>, v: f32) -> Result<()> {
        let son = &self.panneau.son;
        let d = match qui {
            None if son.volume.is_some_and(|s| s != (v, false)) => Demande::Volume(v),
            Some(MICRO) if son.micro.is_some_and(|s| s != (v, false)) => Demande::Micro(v),
            Some(n) => match son.voix.get(n) {
                Some(x) if x.volume != v || x.muette => Demande::Voix(x.cle.clone(), v),
                _ => return Ok(()),
            },
            _ => return Ok(()),
        };
        self.demander_au_son(d)
    }
    /// La molette dans le panneau : le programme sous la souris, sinon le volume.
    pub fn molette_panneau(&mut self, crans: i32) -> Result<()> {
        if !matches!(self.panneau.ouvert, Some(Detail::Son | Detail::Ilot(Genre::Pilule))) {
            return Ok(());
        }
        let qui = match self.panneau.survol.and_then(|n| self.panneau.zones.get(n)).map(|z| z.1) {
            Some(Action::GlisserSon(q) | Action::CouperSon(q)) => q,
            _ => None,
        };
        let v = match qui {
            None => self.panneau.son.volume.map(|v| v.0),
            Some(MICRO) => self.panneau.son.micro.map(|v| v.0),
            Some(n) => self.panneau.son.voix.get(n).map(|v| v.volume),
        };
        v.map_or(Ok(()), |v| self.mettre_le_son(qui, ((v * 100.0).round() + 2.0 * crans as f32).clamp(0.0, 100.0) / 100.0))
    }
    /// `images` : le nom et l'icône de chaque programme.
    fn peindre_son(&self, p: &Painter, l: f32, h: f32, images: &[(String, Option<Rc<Bitmap>>)], zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let son = &self.panneau.son;
        let b = 18.0;
        let vise = |z: &[(Rect, Action)]| self.panneau.survol == Some(z.len());
        p.text(t("Son"), rect(b + 2.0, 14.0, l - 2.0 * b, 22.0), style(15.0, 650, pal.text, Align::Left));
        // Un bouton qui coupe, une réglette, un nombre.
        let reglette = |zones: &mut Vec<(Rect, Action)>, r: Rect, qui: Option<usize>, v: f32, muet: bool| {
            let rail = rect(r.x, r.cy() - 2.0, r.w - 44.0, 4.0);
            let couleur = if muet { pal.dim } else { pal.accent };
            p.fill(rail, 2.0, pal.raised);
            p.fill(rect(rail.x, rail.y, (rail.w * v).max(4.0), 4.0), 2.0, couleur);
            let ici = vise(zones) || self.panneau.tenu.is_some_and(|t| t.0 == Action::GlisserSon(qui));
            p.circle(rail.x + rail.w * v, rail.cy(), if ici { 8.0 } else { 7.0 }, smooth_shapes::color::Color::WHITE);
            p.text(&pour_cent(v), rect(r.right() - 42.0, r.y, 42.0, r.h), style(11.5, 600, if muet { pal.dim } else { pal.text }, Align::Right));
            zones.push((rect(rail.x, r.y, rail.w, r.h), Action::GlisserSon(qui)));
        };
        match son.volume {
            Some((v, muet)) => {
                let z = rect(b - 4.0, 46.0, 34.0, 34.0);
                p.fill(z, 17.0, if vise(zones) { pal.raised } else { pal.track });
                p.icon(crate::etats::Etats { son: son.volume, ..Default::default() }.dessin_son(), z, 15.0, if muet { pal.dim } else { pal.text });
                zones.push((z, Action::CouperSon(None)));
                reglette(zones, rect(b + 42.0, 46.0, l - 2.0 * b - 42.0, 34.0), None, v, muet);
            }
            None => p.text(t("Aucune sortie audio"), rect(b + 2.0, 46.0, l - 2.0 * b, 34.0), style(12.5, 400, pal.dim, Align::Left)),
        }
        let mut y = 92.0;
        let titre = |m: &str, y: &mut f32| {
            p.text(t(m), rect(b + 2.0, *y, l - 2.0 * b, 22.0), style(11.0, 600, pal.dim, Align::Left));
            *y += 24.0;
        };
        let sorties = self.sorties_montrees();
        if !sorties.is_empty() {
            titre("Sortie", &mut y);
            for n in sorties {
                let s = &son.sorties[n];
                let z = rect(b - 6.0, y, l - 2.0 * b + 12.0, 30.0);
                if s.choisie || vise(zones) {
                    p.fill(z, 12.0, if s.choisie { pal.raised } else { pal.track });
                }
                p.text(&s.nom, rect(z.x + 10.0, z.y, z.w - 44.0, z.h), style(12.5, if s.choisie { 650 } else { 500 }, pal.text, Align::Left));
                if s.choisie {
                    p.icon('\u{E73E}', rect(z.right() - 32.0, z.y, 24.0, z.h), 12.0, pal.accent);
                }
                zones.push((z, Action::Sortie(n)));
                y += 32.0;
            }
            y += 4.0;
        }
        if !son.voix.is_empty() {
            titre("Volume de chaque programme", &mut y);
            for (n, v) in son.voix.iter().enumerate().take(VOIX_MONTREES) {
                let z = rect(b - 4.0, y + 1.0, 32.0, 32.0);
                if vise(zones) {
                    p.fill(z, 11.0, pal.raised);
                }
                let (nom, image) = images.get(n).map_or(("", &None), |i| (i.0.as_str(), &i.1));
                match image {
                    Some(i) => p.image_fit(&crate::encre::pour(i, pal.dark), z.center(20.0, 20.0), if v.muette { 0.4 } else { 1.0 }),
                    None => p.icon(if v.chemin.is_empty() { '\u{E7F3}' } else { '\u{ECAA}' }, z, 15.0, if v.muette { pal.faint } else { pal.text }),
                }
                if v.muette {
                    p.icon('\u{E74F}', rect(z.right() - 13.0, z.bottom() - 13.0, 14.0, 14.0), 10.0, pal.text);
                }
                zones.push((z, Action::CouperSon(Some(n))));
                p.text(if v.chemin.is_empty() { t("Sons de Windows") } else { nom }, rect(z.right() + 6.0, y, 102.0, 34.0), style(12.0, 500, if v.muette { pal.dim } else { pal.text }, Align::Left));
                reglette(zones, rect(z.right() + 116.0, y, l - b - z.right() - 116.0, 34.0), Some(n), v.volume, v.muette);
                y += 36.0;
            }
        }
        let bas = rect(b - 4.0, h - 48.0, l - 2.0 * b + 8.0, 34.0);
        for (r, (m, quoi)) in bas.columns(2, 8.0).into_iter().zip([("Réglages rapides", RAPIDES), ("Mélangeur de volume", "ms-settings:apps-volume")]) {
            p.fill(r, 17.0, if vise(zones) { pal.raised } else { pal.track });
            p.text(t(m), r, style(12.0, 600, pal.text, Align::Center));
            zones.push((r, Action::Aller(quoi)));
        }
    }

    fn peindre_reglages(&self, p: &Painter, l: f32, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let b = 18.0;
        let vise = |z: &[(Rect, Action)]| self.panneau.survol == Some(z.len());
        if self.panneau.onglet == 0 {
            p.text(t(ONGLETS[0]), rect(b, 16.0, l - 2.0 * b, 26.0), style(16.0, 650, pal.text, Align::Left));
        }
        // Les onglets, et de quoi revenir à l'essentiel.
        let suite = if self.panneau.onglet == 0 { 0 } else { ONGLETS.len() - 1 };
        let bande = rect(b + 28.0, 14.0, l - 2.0 * b - 24.0, 34.0);
        if suite > 0 {
            let z = rect(b - 6.0, 16.0, 30.0, 30.0);
            p.fill(z, 15.0, if vise(zones) { pal.raised } else { pal.track });
            p.icon('\u{E76B}', z, 11.0, pal.text);
            zones.push((z, Action::Onglet(0)));
            p.fill(bande, 17.0, pal.well);
        }
        // Chacun à la largeur de son mot : aucun n'est coupé, dans les deux langues.
        let mots: Vec<f32> = ONGLETS[1..].iter().map(|m| p.measure(t(m), 11.0, 650)).collect();
        let dans = bande.inset(3.0, 3.0);
        let air = (dans.w - mots.iter().sum::<f32>()) / mots.len() as f32;
        let mut x = dans.x;
        for (n, nom) in ONGLETS[1..].iter().enumerate().take(suite) {
            let r = rect(x, dans.y, mots[n] + air, dans.h);
            x += r.w;
            let n = n + 1;
            let ici = n == self.panneau.onglet;
            if ici || vise(zones) {
                p.fill(r, 14.0, if ici { pal.raised } else { pal.glow });
            }
            p.text(t(nom), r, style(11.0, if ici { 650 } else { 500 }, if ici { pal.text } else { pal.dim }, Align::Center));
            zones.push((r, Action::Onglet(n)));
        }
        let mut y = DEBUT;
        for ligne in self.lignes(self.panneau.onglet) {
            let r = rect(b, y, l - 2.0 * b, ligne.haut());
            y += ligne.haut();
            let nom = |m: &str, l: f32| p.text(t(m), rect(r.x, r.y, l, r.h), style(12.5, 500, pal.text, Align::Left));
            match ligne {
                Ligne::Note(m) => p.text(t(m), rect(r.x, r.y, r.w, r.h - 6.0), TextStyle { wrap: true, ..style(11.0, 400, pal.dim, Align::Left) }),
                Ligne::Titre(m) => p.text(t(m), rect(r.x, r.y + 5.0, r.w, r.h - 5.0), style(11.0, 600, pal.dim, Align::Left)),
                Ligne::Ilot(g) => {
                    nom(g.nom(), r.w - 160.0);
                    // Sa couleur : un clic passe à la suivante. Un simple cercle : la même que la barre.
                    let z = rect(r.right() - 132.0, r.y, 24.0, 24.0);
                    if vise(zones) {
                        p.fill(z, 13.0, pal.track);
                    }
                    match COULEURS[self.reglages.pose(g).couleur as usize].1 {
                        0 => p.stroke(z.center(14.0, 14.0), 7.0, 1.5, pal.dim),
                        c => p.fill(z.center(14.0, 14.0), 7.0, rgb(c)),
                    }
                    zones.push((z, Action::Teinter(g)));
                    for (droite, x, i) in [(false, r.right() - 100.0, '\u{E76B}'), (true, r.right() - 70.0, '\u{E76C}')] {
                        let z = rect(x, r.y, 24.0, 24.0);
                        p.fill(z, 12.0, if vise(zones) { pal.raised } else { pal.track });
                        p.icon(i, z, 9.5, pal.text);
                        zones.push((z, Action::Deplacer(g, droite)));
                    }
                    let z = rect(r.right() - 36.0, r.y, 36.0, r.h);
                    interrupteur(p, pal, z, self.reglages.pose(g).montre);
                    zones.push((z, Action::Montrer(g)));
                }
                Ligne::Bascule(m, c) => {
                    nom(m, r.w - 44.0);
                    let oui = self.reglages.oui(c);
                    interrupteur(p, pal, rect(r.right() - 36.0, r.y, 36.0, r.h), oui);
                    zones.push((r, Action::Regler(c, !oui as i32)));
                }
                Ligne::Dossiers => {
                    nom("Ouvrir les dossiers avec Dossiers", r.w - 44.0);
                    let oui = self.reglages.dossiers.is_some();
                    interrupteur(p, pal, rect(r.right() - 36.0, r.y, 36.0, r.h), oui);
                    zones.push((r, Action::Dossiers(!oui)));
                }
                Ligne::Depart => {
                    use crate::depart_panneau::{se_montre_allume, Geste};
                    nom("Ouvrir Windows sans l'Explorateur", r.w - 44.0);
                    let oui = se_montre_allume();
                    interrupteur(p, pal, rect(r.right() - 36.0, r.y, 36.0, r.h), oui);
                    zones.push((r, Action::Depart(if oui { Geste::Eteindre } else { Geste::Demander })));
                }
                Ligne::DepartReponses => {
                    use crate::depart_panneau::Geste;
                    let large = (r.w - 8.0) / 2.0;
                    for (n, (m, g)) in [("Annuler", Geste::Annuler), ("Allumer", Geste::Allumer)].into_iter().enumerate() {
                        let z = rect(r.x + n as f32 * (large + 8.0), r.y + 10.0, large, 32.0);
                        let oui = g == Geste::Allumer;
                        p.fill(z, 16.0, if oui { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                        p.text(t(m), z, style(12.0, 600, if oui { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, Action::Depart(g)));
                    }
                }
                Ligne::Elements => {
                    for (n, g) in Genre::TOUS.into_iter().enumerate() {
                        let large = (r.w - 6.0 * (GRILLE.0 - 1) as f32) / GRILLE.0 as f32;
                        let z = rect(r.x + (n % GRILLE.0) as f32 * (large + 6.0), r.y + (n / GRILLE.0) as f32 * GRILLE.1, large, GRILLE.1 - 6.0);
                        let la = self.reglages.pose(g).montre;
                        if la {
                            p.fill(z, 15.0, pal.raised);
                        } else {
                            p.stroke(z, 15.0, 1.0, pal.track);
                        }
                        if vise(zones) {
                            p.stroke(z, 15.0, 1.5, pal.accent);
                        }
                        // Retiré : un plus à la place de son dessin.
                        let d = rect(z.x + 6.0, z.y, 20.0, z.h);
                        if la {
                            crate::modifier::peindre_dessin(p, Some(g), d, 13.0, pal);
                        } else {
                            p.icon('\u{E710}', d, 10.0, pal.dim);
                        }
                        p.text(t(g.nom()), rect(z.x + 30.0, z.y, z.w - 36.0, z.h), style(11.5, if la { 600 } else { 450 }, if la { pal.text } else { pal.dim }, Align::Left));
                        zones.push((z, Action::Prendre(g)));
                    }
                }
                Ligne::Pilule(ouverte, _) => self.peindre_liste(p, ouverte, r, zones),
                Ligne::Plus => {
                    for (z, (m, n)) in rect(r.x, r.y + 6.0, r.w, 32.0).columns(2, 8.0).into_iter().zip([("Dispositions prêtes", MODELES), ("Plus de réglages", 1)]) {
                        p.fill(z, 16.0, if vise(zones) { pal.raised } else { pal.track });
                        p.text(t(m), z, style(12.0, 600, pal.text, Align::Center));
                        p.icon('\u{E76C}', rect(z.right() - 28.0, z.y, 20.0, z.h), 10.0, pal.text);
                        zones.push((z, Action::Onglet(n)));
                    }
                }
                Ligne::Garder => {
                    for (z, (m, i, g)) in rect(r.x, r.y + 6.0, r.w, 30.0).columns(2, 8.0).into_iter().zip([("Garder celle-ci", '\u{E710}', Geste::Garder), ("Importer…", '\u{E8B5}', Geste::Importer)]) {
                        p.fill(z, 15.0, if vise(zones) { pal.raised } else { pal.track });
                        p.icon(i, rect(z.x + 12.0, z.y, 18.0, z.h), 12.0, pal.text);
                        p.text(t(m), rect(z.x + 30.0, z.y, z.w - 42.0, z.h), style(12.0, 600, pal.text, Align::Center));
                        zones.push((z, Action::Disposition(g)));
                    }
                }
                Ligne::Mienne(n) => {
                    let m = &self.panneau.modeles;
                    let (nom, contenu) = &m.miennes.liste[n];
                    let boutons = 3.0 * 30.0;
                    let z = rect(r.x, r.y + 2.0, r.w - boutons - 4.0, 28.0);
                    let dedans = z.inset(12.0, 0.0);
                    match &m.nom {
                        Some((e, ecrit, tout)) if *e == n => {
                            p.fill(z, 14.0, pal.raised);
                            p.stroke(z, 14.0, 1.5, pal.accent);
                            let l = p.measure(ecrit, 12.5, 550).min(dedans.w - 4.0);
                            if *tout {
                                p.fill(rect(dedans.x - 2.0, z.y + 5.0, l + 4.0, 18.0), 4.0, pal.accent.alpha(0.30));
                            }
                            p.text(ecrit, dedans, style(12.5, 550, pal.text, Align::Left));
                            p.fill(rect(dedans.x + l + 1.0, z.y + 6.0, 1.4, 16.0), 0.7, pal.accent);
                        }
                        _ => {
                            let ici = self.reglages.a_la_disposition(contenu);
                            p.fill(z, 14.0, if ici { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                            p.text(nom, dedans, style(12.5, if ici { 650 } else { 550 }, if ici { pal.on_accent } else { pal.text }, Align::Left));
                            zones.push((z, Action::Disposition(Geste::Mienne(n))));
                        }
                    }
                    let sur = m.a_retirer == Some(n);
                    for (k, (i, g)) in [('\u{E70F}', Geste::Nommer(n)), ('\u{EDE1}', Geste::Exporter(n)), (if sur { '\u{E73E}' } else { '\u{E74D}' }, Geste::Retirer(n))].into_iter().enumerate() {
                        let z = rect(r.right() - boutons + 30.0 * k as f32 + 2.0, r.y + 2.0, 28.0, 28.0);
                        let rouge = sur && k == 2;
                        if rouge || vise(zones) {
                            p.fill(z, 14.0, if rouge { pal.bad } else { pal.raised });
                        }
                        p.icon(i, z, 12.0, if rouge { smooth_shapes::color::Color::WHITE } else { pal.text });
                        zones.push((z, Action::Disposition(g)));
                    }
                }
                Ligne::Croquis(m, options) => {
                    p.text(t(m), rect(r.x, r.y + 2.0, r.w, 18.0), style(12.5, 500, pal.text, Align::Left));
                    let cartes = rect(r.x, r.y + 24.0, r.w, 62.0).columns(options.len(), 6.0);
                    for (z, (c, nom, a)) in cartes.into_iter().zip(options) {
                        let ici = match a {
                            Action::Regler(c, v) => self.reglages.de(c) == v,
                            Action::Facon(n) => (self.facon(), self.reglages.de(Champ::Fenetres)) == (FACONS[n].2, FACONS[n].3) || FACONS[n].2 > 0 && self.facon() == FACONS[n].2,
                            Action::Disposer(n) => self.reglages.disposition() == Some(n),
                            Action::Disposition(Geste::Ambiance(n)) => self.reglages.a_l_ambiance(n),
                            Action::Disposition(Geste::Prete(n)) => self.reglages.a_la_disposition(PRETES[n].1),
                            _ => false,
                        };
                        p.fill(z, 13.0, if ici { pal.raised } else { pal.track });
                        if ici || vise(zones) {
                            p.stroke(z, 13.0, if ici { 2.0 } else { 1.0 }, pal.accent);
                        }
                        dessiner(p, c, rect(z.x, z.y + 5.0, z.w, 36.0).center(58.0f32.min(z.w - 8.0), 34.0), pal);
                        p.text(t(nom), rect(z.x + 2.0, z.bottom() - 19.0, z.w - 4.0, 15.0), style(10.5, if ici { 650 } else { 500 }, pal.text, Align::Center));
                        zones.push((z, a));
                    }
                }
                Ligne::Appareils => {
                    nom("Batteries montrées", 130.0);
                    let n = self.batteries.len();
                    if n == 0 {
                        p.text(t("Aucune batterie lue"), rect(r.x + 130.0, r.y, r.w - 130.0, r.h), style(11.5, 450, pal.dim, Align::Right));
                    }
                    let mut x = r.right();
                    // Autant d'appareils qu'il en tient, dans l'ordre de la barre.
                    let place = ((r.w - 130.0) / n.max(1) as f32 - 4.0).min(120.0);
                    for (n, b) in self.batteries.iter().enumerate().rev() {
                        let l = (p.measure(&b.nom, 11.5, 600) + 36.0).min(place);
                        x -= l;
                        let z = rect(x, r.y + 4.0, l, 24.0);
                        let la = !self.reglages.batteries_retirees.contains(&b.nom);
                        p.fill(z, 12.0, if la { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                        let c = if la { pal.on_accent } else { pal.dim };
                        p.icon(icone_batterie(&b.genre), rect(z.x + 6.0, z.y, 18.0, z.h), 12.0, c);
                        p.text(&b.nom, rect(z.x + 27.0, z.y, z.w - 33.0, z.h), style(11.5, if la { 650 } else { 500 }, c, Align::Left));
                        zones.push((z, Action::Batterie(n)));
                        x -= 4.0;
                    }
                }
                Ligne::Choix(..) | Ligne::Tailles => {
                    // Nom, puis pour chaque choix son nom, ce qu'il fait, et si c'est celui-là.
                    let (m, options): (_, Vec<(&str, Action, bool)>) = match ligne {
                        Ligne::Choix(m, c, o) => (m, o.into_iter().map(|(n, v)| (n, Action::Regler(c, v), self.reglages.de(c) == v)).collect()),
                        _ => {
                            let la = self.reglages.taille();
                            ("Taille", TAILLES.iter().enumerate().map(|(n, x)| (x.0, Action::Taille(n), la == Some(n))).collect())
                        }
                    };
                    let larges: Vec<f32> = options.iter().map(|o| p.measure(t(o.0), 11.5, 600) + 18.0).collect();
                    let mut x = r.right() - larges.iter().sum::<f32>() - 4.0;
                    nom(m, x - r.x - 6.0);
                    p.fill(rect(x - 2.0, r.y + 3.0, r.right() - x + 2.0, 26.0), 13.0, pal.well);
                    for ((o, a, ici), large) in options.into_iter().zip(larges) {
                        let z = rect(x, r.y + 5.0, large, 22.0);
                        if ici || vise(zones) {
                            p.fill(z, 11.0, if ici { pal.accent } else { pal.glow });
                        }
                        p.text(t(o), z, style(11.5, if ici { 650 } else { 500 }, if ici { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, a));
                        x += large + 1.0;
                    }
                }
                Ligne::Reglette(m, c, unite) => {
                    nom(m, 150.0);
                    let z = rect(r.x + 156.0, r.y, r.w - 156.0 - 52.0, r.h);
                    let (mini, maxi) = bornes(c);
                    // La hauteur suit TrayCompact tant qu'on n'y a pas touché.
                    let v = if self.reglages.de(c) >= mini { self.reglages.de(c) } else if c == Champ::Cote { self.taille.programme().round() as i32 } else { self.taille.barre as i32 };
                    let part = (v - mini) as f32 / (maxi - mini) as f32;
                    let rail = rect(z.x, z.cy() - 2.0, z.w, 4.0);
                    // Une teinte se choisit sur l'arc-en-ciel.
                    let arc = match c {
                        Champ::Teinte => Some(self.reglages.fond()),
                        Champ::Vive => Some(self.reglages.vive()),
                        _ => None,
                    };
                    if arc.is_some() {
                        p.fill_gradient(rail.inset(0.0, -2.0), 4.0, &ARC.map(|n| (n as f32 / 6.0, smooth_shapes::color::Color::from_hsl(n as f32 * 60.0, 0.82, 0.62))), true);
                    } else {
                        p.fill(rail, 2.0, pal.raised);
                        p.fill(rect(rail.x, rail.y, (rail.w * part).max(4.0), 4.0), 2.0, pal.accent);
                    }
                    let (x, tenu) = (rail.x + rail.w * part, self.panneau.tenu.is_some_and(|t| t.0 == Action::Glisser(c)));
                    p.circle(x, rail.cy(), if tenu || vise(zones) { 8.0 } else { 7.0 }, smooth_shapes::color::Color::WHITE);
                    let ecart = if unite == "%" && anglais() { "" } else { " " };
                    if let Some(c) = arc {
                        p.fill(rect(r.right() - 20.0, r.cy() - 9.0, 18.0, 18.0), 9.0, c);
                        p.stroke(rect(r.right() - 20.0, r.cy() - 9.0, 18.0, 18.0), 9.0, 1.0, pal.dim);
                    } else {
                        p.text(&format!("{v}{ecart}{unite}"), rect(r.right() - 50.0, r.y, 50.0, r.h), style(11.5, 600, pal.dim, Align::Right));
                    }
                    zones.push((z, Action::Glisser(c)));
                }
                Ligne::Couleurs => {
                    nom("Couleur", 90.0);
                    let d = 22.0;
                    let mut x = r.right() - (COULEURS.len() + 1) as f32 * (d + 4.0) + 4.0;
                    // La dernière est la sienne, à choisir sur l'arc-en-ciel.
                    for (n, c) in COULEURS.iter().map(|c| c.1).chain([0]).enumerate() {
                        let z = rect(x, r.y + 5.0, d, d);
                        let ici = self.reglages.de(Champ::Couleur) == n as i32;
                        if ici {
                            p.stroke(z, d / 2.0, 2.0, pal.text);
                        }
                        if n == 0 {
                            // Moitié bleue, moitié orange : elle suit le mode.
                            p.fill_gradient(z.inset(3.5, 3.5), 7.5, &[(0.0, rgb(0x6fb1ea)), (0.49, rgb(0x6fb1ea)), (0.51, rgb(0xff8a5b)), (1.0, rgb(0xff8a5b))], true);
                        } else if n == COULEURS.len() {
                            p.fill_gradient(z.inset(3.5, 3.5), 7.5, &ARC.map(|n| (n as f32 / 6.0, smooth_shapes::color::Color::from_hsl(n as f32 * 60.0, 0.82, 0.62))), true);
                        } else {
                            p.fill(z.inset(3.5, 3.5), 7.5, rgb(c));
                        }
                        zones.push((z, Action::Regler(Champ::Couleur, n as i32)));
                        x += d + 4.0;
                    }
                }
                Ligne::Profils => {
                    nom("Profil TrayCompact", 130.0);
                    let suit = self.reglages.de(Champ::Hauteur) < 32;
                    let noms: Vec<(usize, &str)> = std::iter::once((0, t("En cours"))).chain(self.profils.iter().enumerate().map(|(n, p)| (n + 1, p.nom.as_str()))).collect();
                    let mut x = r.right();
                    // Autant de profils qu'il en tient, le choisi compris.
                    let choisi = self.reglages.profil.as_ref().and_then(|n| self.profils.iter().position(|p| p.nom == *n)).map_or(0, |n| n + 1);
                    let mut montres: Vec<(usize, &str, f32)> = vec![];
                    let mut reste = r.w - 134.0;
                    for (n, t) in noms.iter().filter(|x| x.0 == choisi).chain(noms.iter().filter(|x| x.0 != choisi)) {
                        let l = (p.measure(t, 11.5, 600) + 18.0).min(120.0);
                        if l > reste {
                            break;
                        }
                        reste -= l + 4.0;
                        montres.push((*n, t, l));
                    }
                    montres.sort_by_key(|m| m.0);
                    for (n, t, l) in montres.into_iter().rev() {
                        x -= l;
                        let z = rect(x, r.y + 5.0, l, 22.0);
                        let ici = suit && n == choisi;
                        p.fill(z, 11.0, if ici { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                        p.text(t, z.inset(6.0, 0.0), style(11.5, if ici { 650 } else { 500 }, if ici { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, Action::Profil(n)));
                        x -= 4.0;
                    }
                }
                Ligne::Reponses => {
                    let options = [("Annuler", None), ("Garder le bureau", Some(true)), ("Remplacer", Some(false))];
                    let large = (r.w - 16.0) / 3.0;
                    for (n, (m, quoi)) in options.into_iter().enumerate() {
                        let z = rect(r.x + n as f32 * (large + 8.0), r.y + 10.0, large, 32.0);
                        let oui = quoi == Some(false);
                        p.fill(z, 16.0, if oui { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                        p.text(t(m), z, style(12.0, 600, if oui { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, Action::Repondre(quoi)));
                    }
                }
                Ligne::Pied => {
                    // Revenir en arrière, puis en avant.
                    let mut x = r.x;
                    for (i, a, actif) in [('\u{E7A7}', Action::Annuler, self.annulable()), ('\u{E7A6}', Action::Refaire, self.refaisable())] {
                        let z = rect(x, r.y + 10.0, 46.0, 32.0);
                        p.fill(z, 16.0, if vise(zones) && actif { pal.raised } else { pal.track });
                        p.icon(i, z, 14.0, if actif { pal.text } else { pal.dim.alpha(pal.dim.a * 0.45) });
                        zones.push((z, a));
                        x = z.right() + 8.0;
                    }
                    let large = (r.right() - x - 8.0) / 2.0;
                    for (m, a) in [("Comme au début", Action::Remettre), ("Terminé", Action::Fermer)] {
                        let z = rect(x, r.y + 10.0, large, 32.0);
                        let fin = a == Action::Fermer;
                        p.fill(z, 16.0, if fin { pal.accent } else if vise(zones) { pal.raised } else { pal.track });
                        p.text(t(m), z, style(12.0, 600, if fin { pal.on_accent } else { pal.text }, Align::Center));
                        zones.push((z, a));
                        x = z.right() + 8.0;
                    }
                }
            }
        }
    }

    fn peindre_detail(&self, p: &Painter, g: Genre, l: f32, h: f32, zones: &mut Vec<(Rect, Action)>) {
        let pal = self.palette;
        let b = 20.0;
        let texte = |size: f32, weight: u16, color| style(size, weight, color, Align::Left);
        let droite = |size: f32, weight: u16, color| style(size, weight, color, Align::Right);
        let titre = |m: &str| p.text(m, rect(b, 16.0, l - 2.0 * b, 22.0), texte(15.0, 650, pal.text));
        match g {
            Genre::Mode => {
                titre(t(if self.jeu { "Mode Jeu en cours" } else { "Mode Bureautique en cours" }));
                let boutons: &[(&str, Action)] = if self.opti.is_some() { &[("Ouvrir Opti Monor", Action::OuvrirOpti), ("Modifier la barre", Action::Personnaliser)] } else { &[("Modifier la barre", Action::Personnaliser)] };
                if self.opti.is_some() {
                    self.peindre_tuile(p, Widget::Modes, rect(b, 46.0, l - 2.0 * b, crate::pilule::TUILE), zones);
                } else {
                    p.text(t("Opti Monor n'a pas été trouvé à côté de la barre."), rect(b, 42.0, l - 2.0 * b, 20.0), texte(12.0, 400, pal.dim));
                }
                for (n, (m, a)) in boutons.iter().rev().enumerate() {
                    let z = rect(b, h - 54.0 - n as f32 * 44.0, l - 2.0 * b, 36.0);
                    let premier = *a == Action::OuvrirOpti;
                    p.fill(z, 18.0, if premier { pal.accent } else if self.panneau.survol == Some(zones.len()) { pal.raised } else { pal.track });
                    p.text(t(m), z, style(13.0, 650, if premier { pal.on_accent } else { pal.text }, Align::Center));
                    zones.push((z, *a));
                }
            }
            Genre::Musique => {
                let Some(m) = &self.piste else { return };
                let c = rect(b, b, 88.0, 88.0);
                match &self.pochette {
                    Some((_, i)) => p.image(i, c, 14.0, 1.0),
                    None => {
                        p.fill(c, 14.0, pal.card);
                        p.icon('\u{EC4F}', c, 34.0, pal.accent);
                    }
                }
                let x = c.right() + 16.0;
                p.text(&m.titre, rect(x, 34.0, l - x - b, 24.0), texte(15.0, 650, pal.text));
                p.text(&m.artiste, rect(x, 60.0, l - x - b, 20.0), texte(12.5, 400, pal.dim));
                let boutons = [('\u{E892}', Ordre::Precedent), (if m.joue { '\u{E769}' } else { '\u{E768}' }, Ordre::LecturePause), ('\u{E893}', Ordre::Suivant)];
                for (n, (g, o)) in boutons.into_iter().enumerate() {
                    let z = rect(l / 2.0 - 78.0 + n as f32 * 56.0, h - 54.0, 44.0, 36.0);
                    let milieu = o == Ordre::LecturePause;
                    p.fill(z, 18.0, if milieu { pal.accent } else if self.panneau.survol == Some(zones.len()) { pal.raised } else { pal.track });
                    p.icon(g, z, 14.0, if milieu { pal.on_accent } else { pal.text });
                    zones.push((z, Action::Musique(o)));
                }
            }
            Genre::Systeme => {
                titre(t("Ton PC en ce moment"));
                let m = self.suivi.mesures.lock().unwrap_or_else(|e| e.into_inner()).clone();
                let ram = tf("%1 sur %2 Go", &[&virgule(format!("{:.1}", m.ram_go.0)), &format!("{:.0}", m.ram_go.1)]);
                let lignes = [(t("Processeur"), pour_cent(m.cpu), &m.suite_cpu, m.cpu), (t("Carte graphique"), m.gpu.map_or(t("non lue").into(), pour_cent), &m.suite_gpu, m.gpu.unwrap_or(0.0)), (t("Mémoire"), ram, &m.suite_ram, m.ram)];
                let mut y = 48.0;
                for (nom, v, suite, x) in lignes {
                    p.text(nom, rect(b, y, 130.0, 18.0), texte(12.0, 500, pal.dim));
                    p.text(&v, rect(l - b - 150.0, y, 150.0, 18.0), droite(12.0, 650, pal.text));
                    if suite.len() > 1 {
                        p.chart(rect(b, y + 20.0, l - 2.0 * b, 30.0), suite, 1.6, Ton::charge(x).couleur(&pal), true);
                    }
                    y += 58.0;
                }
                for (nom, hz) in &m.ecrans {
                    p.text(nom, rect(b, y, 160.0, 20.0), texte(12.0, 500, pal.dim));
                    p.text(&format!("{hz} Hz"), rect(l - b - 120.0, y, 120.0, 20.0), droite(12.0, 650, pal.text));
                    y += 26.0;
                }
            }
            Genre::Batteries => {
                titre(t("Batteries"));
                let la = maintenant();
                for (n, x) in self.batteries.iter().enumerate() {
                    let y = 48.0 + n as f32 * 46.0;
                    let ton = Ton::batterie(x.pourcent, x.charge);
                    p.icon(icone_batterie(&x.genre), rect(b, y, 24.0, 34.0), 18.0, pal.dim);
                    p.text(&x.nom, rect(b + 34.0, y, 175.0, 18.0), texte(12.5, 600, pal.text));
                    let etat = if x.charge { t("en charge").into() } else { age(la - x.mesure) };
                    p.text(&etat, rect(b + 34.0, y + 17.0, 175.0, 16.0), texte(11.0, 400, pal.dim));
                    p.text(&pour_cent(x.pourcent as f32 / 100.0), rect(l - b - 70.0, y, 70.0, 18.0), droite(13.0, 650, ton.couleur(&pal)));
                    let jauge = rect(l - b - 60.0, y + 23.0, 60.0, 4.0);
                    p.fill(jauge, 2.0, pal.track);
                    p.fill(rect(jauge.x, jauge.y, jauge.w * x.pourcent as f32 / 100.0, 4.0), 2.0, if ton == Ton::Texte { pal.accent } else { ton.couleur(&pal) });
                }
                if self.batteries.is_empty() {
                    p.text(t("Aucune batterie lue par Opti Monor."), rect(b, 48.0, l - 2.0 * b, 20.0), texte(12.0, 400, pal.dim));
                }
            }
            _ => self.peindre_calendrier(p, l, zones),
        }
    }
    fn peindre_calendrier(&self, p: &Painter, l: f32, zones: &mut Vec<(Rect, Action)>) {
        let pal = &self.palette;
        let b = 20.0;
        let vise = |z: &[(Rect, Action)]| self.panneau.survol == Some(z.len());
        let d = unsafe { GetLocalTime() };
        let (a, m, j) = (d.wYear as i32, d.wMonth as u32, d.wDay as u32);
        p.text(&format!("{:02}:{:02}", d.wHour, d.wMinute), rect(b, 12.0, 100.0, 30.0), style(22.0, 650, pal.text, Align::Left));
        let jour = format!("{} {j} {}", t(JOURS[jour_semaine(a, m, j)]), t(MOIS[m as usize - 1]));
        p.text(&jour, rect(b + 84.0, 14.0, l - 2.0 * b - 84.0, 28.0), style(12.5, 600, pal.dim, Align::Right));
        // Le mois montré, et ses voisins.
        let n = a * 12 + m as i32 - 1 + self.panneau.mois;
        let (an, mois) = (n.div_euclid(12), n.rem_euclid(12) as u32 + 1);
        for (x, i, pas) in [(b - 6.0, '\u{E76B}', -1), (l - b - 24.0, '\u{E76C}', 1)] {
            let z = rect(x, 48.0, 30.0, 30.0);
            p.fill(z, 15.0, if vise(zones) { pal.raised } else { pal.track });
            p.icon(i, z, 10.5, pal.text);
            zones.push((z, Action::Mois(pas)));
        }
        let titre = rect(b + 32.0, 48.0, l - 2.0 * b - 64.0, 30.0);
        if self.panneau.mois != 0 {
            // Un clic sur le nom revient à aujourd'hui.
            if vise(zones) {
                p.fill(titre, 15.0, pal.track);
            }
            zones.push((titre, Action::Mois(0)));
        }
        p.text(&format!("{} {an}", t(MOIS[mois as usize - 1])), titre, style(14.0, 650, pal.text, Align::Center));
        let c = (l - 2.0 * b) / 7.0;
        for (n, jour) in JOURS.iter().enumerate() {
            p.text(&t(jour)[..1].to_uppercase(), rect(b + n as f32 * c, 84.0, c, 18.0), style(11.0, 600, pal.dim, Align::Center));
        }
        let (debut, ce) = (jour_semaine(an, mois, 1) as i32, jours_du_mois(an, mois) as i32);
        let avant = jours_du_mois(if mois == 1 { an - 1 } else { an }, if mois == 1 { 12 } else { mois - 1 }) as i32;
        for q in 0..42 {
            let n = q - debut + 1;
            let z = rect(b + (q % 7) as f32 * c, 104.0 + (q / 7) as f32 * 32.0, c, 30.0);
            let ici = self.panneau.mois == 0 && n == j as i32;
            if ici {
                p.fill(z.center(28.0, 28.0), 14.0, pal.accent);
            }
            let (n, dedans) = if n < 1 { (n + avant, false) } else if n > ce { (n - ce, false) } else { (n, true) };
            p.text(&n.to_string(), z, style(12.5, if ici { 700 } else { 500 }, if ici { pal.on_accent } else if dedans { pal.text } else { pal.faint }, Align::Center));
        }
        let r = rect(b, 300.0, l - 2.0 * b, RANG);
        p.text(t("Cloche à côté de l'heure"), rect(r.x, r.y, r.w - 44.0, r.h), style(12.5, 500, pal.text, Align::Left));
        let oui = self.reglages.oui(Champ::Cloche);
        interrupteur(p, pal, r, oui);
        zones.push((r, Action::Regler(Champ::Cloche, !oui as i32)));
        for (z, (m, i, a)) in rect(b, 340.0, l - 2.0 * b, 52.0).columns(2, 8.0).into_iter().zip([("Notifications", '\u{EA8F}', Action::Notifications), ("Ne pas déranger", '\u{E7ED}', Action::Aller(crate::pilule::DERANGER))]) {
            p.fill(z, 15.0, if vise(zones) { pal.raised } else { pal.track });
            p.icon(i, rect(z.x, z.y + 7.0, z.w, 20.0), 15.0, pal.text);
            p.text(t(m), rect(z.x + 4.0, z.y + 28.0, z.w - 8.0, 17.0), style(11.5, 600, pal.text, Align::Center));
            zones.push((z, a));
        }
    }

    /// Un clic sur un élément pendant qu'on modifie : ses réglages.
    pub fn regler_element(&mut self, g: Genre) -> Result<()> {
        let o = match g {
            Genre::Demarrer | Genre::Recherche | Genre::Taches | Genre::Bureau => 0,
            Genre::Programmes | Genre::Fenetre => 2,
            Genre::Pilule => PILULE,
            _ => 3,
        };
        if self.panneau.ouvert == Some(Detail::Reglages) { self.agir(Action::Onglet(o)) } else { Ok(()) }
    }

    /// Épingle ou désépingle. La première fois, on part de ce que Windows a épinglé.
    pub fn epingler(&mut self, n: usize) -> Result<()> {
        let Some(e) = self.entrees.get(n).cloned() else { return Ok(()) };
        let mut l: Vec<String> = self.epingles.iter().map(cle_gardee).collect();
        let meme = |x: &fenetres::Epingle| x.cle.eq_ignore_ascii_case(&e.cle) || (!x.chemin.is_empty() && x.chemin.eq_ignore_ascii_case(&e.chemin));
        match self.epingles.iter().position(meme) {
            Some(n) => {
                l.remove(n);
            }
            None => l.push(if e.cle.eq_ignore_ascii_case(&e.chemin) { e.chemin.clone() } else { e.cle.clone() }),
        }
        self.reglages.epingles = Some(l);
        self.reglages.mettre(Champ::Epingles, 1);
        self.appliquer(true)
    }
}
/// Un chemin quand on en a un (il marche même sans raccourci), sinon l'identité de l'application.
fn cle_gardee(e: &fenetres::Epingle) -> String {
    if e.chemin.is_empty() || !e.cle.eq_ignore_ascii_case(&e.chemin) && !e.cle.eq_ignore_ascii_case("Microsoft.Windows.Explorer") {
        e.cle.clone()
    } else {
        e.chemin.clone()
    }
}

/// Le plus près possible de `v` entre deux bords. Sur un écran trop étroit pour les deux, le premier l'emporte (`clamp`, lui, s'arrête net).
pub fn entre(v: f32, a: f32, b: f32) -> f32 {
    v.min(b).max(a)
}
/// Les bornes que montre une réglette.
pub fn bornes(c: Champ) -> (i32, i32) {
    let b = CHAMPS[c as usize];
    (match c { Champ::Hauteur => 32, Champ::Cote => 14, _ => b.3 }, b.4)
}
pub fn style(size: f32, weight: u16, color: smooth_shapes::color::Color, align: Align) -> TextStyle {
    TextStyle { size, weight, align, color, wrap: false }
}
/// Un petit écran, sa barre en couleur, et ce qu'il y a autour.
fn dessiner(p: &Painter, c: Croquis, e: Rect, pal: &Palette) {
    let (fenetre, trait_) = (pal.text.alpha(0.30), pal.text.alpha(0.55));
    p.stroke(e, 5.0, 1.2, trait_);
    let dedans = e.inset(2.5, 2.5);
    let barre = rect(dedans.x + 5.0, dedans.bottom() - 7.0, dedans.w - 10.0, 5.0);
    let en_barre = |p: &Painter| p.fill(barre, 2.5, pal.accent);
    match c {
        Croquis::Flotte => {
            p.fill(dedans, 3.0, fenetre);
            en_barre(p);
        }
        Croquis::Repliee => {
            p.fill(dedans, 3.0, fenetre);
            p.fill(rect(dedans.cx() - 8.0, dedans.bottom() - 4.5, 16.0, 2.5), 1.2, pal.text);
        }
        Croquis::Effacee => {
            p.fill(dedans, 3.0, fenetre);
            p.icon('\u{E74B}', rect(dedans.cx() - 6.0, dedans.bottom() - 13.0, 12.0, 12.0), 9.0, pal.text);
        }
        Croquis::Cachee => p.icon('\u{E74B}', rect(dedans.cx() - 6.0, dedans.bottom() - 13.0, 12.0, 12.0), 9.0, pal.text),
        Croquis::Arretee => {
            p.fill(rect(dedans.x, dedans.y, dedans.w, dedans.h - 9.5), 3.0, fenetre);
            en_barre(p);
        }
        Croquis::Derriere => {
            en_barre(p);
            // La fenêtre passe devant : la barre ne se voit plus que là où il n'y a rien.
            let f = rect(dedans.x + 15.0, dedans.y + 3.0, dedans.w - 15.0, dedans.h - 3.0);
            p.fill(f, 3.0, if pal.dark { rgb(0x8a8f9a) } else { rgb(0xb9bfca) });
        }
        Croquis::Prete(n) => {
            let y = dedans.bottom() - 8.0;
            let points = |x: f32, combien: usize| (0..combien).for_each(|n| p.circle(x + n as f32 * 4.6, y + 3.0, 1.5, pal.text));
            let (debut, fin, milieu) = (dedans.x + 1.0, dedans.right() - 1.0, dedans.cx());
            match n {
                // Trois îlots ; sinon une bande d'un bord à l'autre, et un simple trait pour le « Fil ».
                0 => [(debut, 11.0), (milieu - 10.0, 20.0), (fin - 11.0, 11.0)].into_iter().for_each(|(x, l)| p.fill(rect(x, y, l, 6.0), 3.0, fenetre)),
                3 => p.fill(rect(dedans.x, y - 1.0, dedans.w, 1.0), 0.5, trait_),
                4 => p.fill(rect(milieu - 17.0, y, 34.0, 6.0), 3.0, fenetre),
                5 => [(debut, 20.0), (milieu - 5.0, 10.0), (fin - 11.0, 11.0)].into_iter().for_each(|(x, l)| p.fill(rect(x, y, l, 6.0), 3.0, fenetre)),
                _ => p.fill(rect(dedans.x, y - 0.5, dedans.w, 8.0), 2.0, fenetre),
            }
            match n {
                2 | 5 => crate::dessin::logo(p, rect(debut + 1.0, y - 0.5, 6.0, 7.0), 5.5, pal.accent),
                3 => p.fill(rect(debut + 1.0, y + 2.0, 12.0, 2.0), 1.0, pal.accent),
                4 => crate::dessin::logo(p, rect(milieu - 15.0, y - 0.5, 6.0, 7.0), 5.5, pal.accent),
                _ => crate::dessin::logo(p, rect(milieu - 9.0, y - 0.5, 6.0, 7.0), 5.5, pal.accent),
            }
            points(match n { 2 => debut + 12.0, 5 => debut + 10.0, 4 => milieu - 5.0, 3 => milieu - 4.6, _ => milieu }, 3);
            p.fill(rect(if n == 4 { milieu + 8.0 } else { fin - 9.0 }, y + 2.0, 7.0, 2.0), 1.0, trait_);
        }
        Croquis::Ambiance(n) => {
            // La barre dans ses couleurs, et la couleur vive dessus.
            let [theme, t, s, l, couleur, vive] = AMBIANCES[n].1;
            let hsl = |h: i32, s: f32, l: f32| smooth_shapes::color::Color::from_hsl(h as f32, s, l);
            let b = rect(dedans.x + 2.0, e.cy() - 7.0, dedans.w - 4.0, 14.0);
            match theme {
                0 => p.fill_gradient(b, 7.0, &[(0.0, rgb(0x6fb1ea)), (1.0, rgb(0xff8a5b))], true),
                1 => p.fill(b, 7.0, rgb(0xeef2f8)),
                2 => p.fill(b, 7.0, rgb(0x171b23)),
                _ => p.fill(b, 7.0, hsl(t, s as f32 / 100.0, l as f32 / 100.0)),
            }
            p.stroke(b, 7.0, 1.0, trait_);
            let c = match (theme, couleur) {
                (0, _) => smooth_shapes::color::Color::WHITE,
                (_, 9) => hsl(vive, 0.82, 0.68),
                (_, c) => rgb(COULEURS[c as usize].1),
            };
            (0..3).for_each(|n| p.circle(b.cx() - 8.0 + n as f32 * 8.0, b.cy(), 2.4, c));
        }
        Croquis::Places(logo, programmes) => {
            let b = rect(dedans.x + 1.0, e.cy() - 6.0, dedans.w - 2.0, 12.0);
            p.fill(b, 6.0, fenetre);
            let x = |part: f32| b.x + 3.0 + part * (b.w - 6.0);
            crate::dessin::logo(p, rect(x(logo), b.y, 8.0, b.h), 7.0, pal.accent);
            (0..3).for_each(|n| p.circle(x(programmes) + 3.0 + n as f32 * 5.0, b.cy(), 1.8, pal.text));
        }
    }
}
fn interrupteur(p: &Painter, pal: &Palette, r: Rect, oui: bool) {
    let z = rect(r.right() - 36.0, r.cy() - 10.0, 36.0, 20.0);
    p.fill(z, 10.0, if oui { pal.accent } else { pal.raised });
    p.circle(if oui { z.right() - 10.0 } else { z.x + 10.0 }, z.cy(), 7.5, if oui { pal.on_accent } else { smooth_shapes::color::Color::WHITE });
}

/// Une copie du style pour habiller une autre fenêtre pendant que la barre est empruntée.
pub trait Leger {
    fn clone_leger(&self) -> Option<GlassStyle>;
}
impl Leger for Option<GlassStyle> {
    fn clone_leger(&self) -> Option<GlassStyle> {
        self.as_ref().map(|s| GlassStyle { backdrop: s.backdrop.clone(), shadow: s.shadow.clone(), shadow_reach: s.shadow_reach })
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn entre_deux_bords() {
        assert_eq!((entre(5.0, 0.0, 10.0), entre(-5.0, 0.0, 10.0), entre(15.0, 0.0, 10.0)), (5.0, 0.0, 10.0));
        assert_eq!(entre(300.0, 12.0, -80.0), 12.0, "un écran plus étroit que le panneau : collé à gauche, sans s'arrêter");
    }
}
