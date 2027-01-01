//! Nos programmes : ceux qui prennent la place d'une partie de Windows, puis les autres. Ce que chacun sait faire est dans `crate::compagnons`.
use super::*;
use crate::compagnons::{self, TOUS};
use crate::donnees::Value;

pub const TEXTES: &[(&str, &str)] = &[
    ("Nos programmes", "Our programs"),
    ("De petits programmes faits maison, légers, qui marchent aussi sans Opti Monor. Rien ne remplace Windows tant que tu ne le demandes pas, et tout se défait ici.", "Small, light, home-made programs that also work without Opti Monor. Nothing replaces Windows until you ask for it, and everything can be undone here."),
    ("La recherche du menu Démarrer", "The Start menu search"),
    ("Celle d'Opti Monor, à la place de celle de Windows, se règle dans l'onglet Barre des tâches.", "The Opti Monor one, in place of the Windows one, is set in the Taskbar tab."),
    ("Je regarde ceux qui sont là...", "Checking which ones are here..."),
    ("Une autre barre, à côté ou à la place", "Another taskbar, next to it or in its place"),
    ("Elle est avec nos autres programmes.", "It is with our other programs."),
    ("Ouvrir Nos programmes", "Open Our programs"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

pub struct Ici {
    tous: Vec<(bool, compagnons::Ici)>,
}
impl Default for Ici {
    fn default() -> Ici {
        Ici { tous: TOUS.map(|x| (x.remplace_windows(), compagnons::Ici::nouveau(x))).into() }
    }
}
impl Onglet for Ici {
    fn demarrer(&mut self, c: &mut Ctx) {
        self.tous.iter().for_each(|x| x.1.demarrer(c));
    }
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.tous.iter().for_each(|x| x.1.lire(c));
    }
    fn page(&self, _: &Etat) -> Contenu {
        let intro = t("De petits programmes faits maison, légers, qui marchent aussi sans Opti Monor. Rien ne remplace Windows tant que tu ne le demandes pas, et tout se défait ici.");
        let ceux = |windows: bool| self.tous.iter().filter(move |x| x.0 == windows).filter_map(|x| x.1.partie());
        let mut parties: Vec<Partie> = ceux(true).collect();
        if parties.is_empty() {
            parties.push(Partie::nouvelle("", vec![Bloc::Texte(t("Je regarde ceux qui sont là..."), Ton::Discret)]));
        }
        let recherche = Ligne::nouvelle(t("La recherche du menu Démarrer"), t("Celle d'Opti Monor, à la place de celle de Windows, se règle dans l'onglet Barre des tâches."));
        parties.push(Partie::lignes(t("La recherche du menu Démarrer"), vec![recherche.bouton(B::simple(t("Ouvrir Barre des tâches"), Action::AllerVers(Page::BarreTaches, "Remplacer la recherche de Windows")))]));
        parties.extend(ceux(false));
        Contenu { intro, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        let _ = self.tous.iter_mut().any(|x| x.1.agir(quoi, v, c));
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        let mut reste = Some(r);
        for x in &mut self.tous {
            let Some(r) = reste.take() else { return };
            reste = x.1.recevoir(quoi, r, c);
        }
    }
}
