//! Vue « En direct » : ce qui utilise la carte graphique, regroupé par appli, et ce qui s'affiche par-dessus les fenêtres. Même contenu qu'Applis.ps1.
use super::graphique::{Carte, Releve};
use super::*;
use crate::pc;
use crate::programmes::{Catalogue, Genre as Quel, Programme};
use crate::systeme::fiche_fichier;
use std::collections::HashMap;
use std::sync::Arc;

pub const MO: f64 = 1048576.0;

/// Une appli, avec tous ses processus.
#[derive(Clone, Debug)]
pub struct Groupe {
    pub nom: String,
    pub windows: bool,
    pub programme: Option<Arc<Programme>>,
    /// Son overlay, sinon l'appli elle-même.
    pub genre: Quel,
    pub memoire: f64,
    pub charge: f64,
    /// La clé d'un moteur de la carte, et ce qui en est pris.
    moteurs: Vec<(&'static str, f64)>,
    /// S'affiche par-dessus les fenêtres.
    pub dessus: bool,
    nombre: usize,
}
impl Groupe {
    pub fn de(&self, id: &str) -> bool {
        self.programme.as_ref().is_some_and(|p| p.id == id)
    }
    pub fn a_nous(&self) -> bool {
        self.nom.starts_with("Opti Monor")
    }
    pub fn detail(&self) -> String {
        let mut v = vec![];
        if self.dessus {
            v.push(t(if self.genre == Quel::Overlay { "Overlay en marche" } else { "Affiché par-dessus tes fenêtres" }));
        }
        let mut m: Vec<_> = self.moteurs.iter().filter(|m| m.1 >= 0.5).collect();
        m.sort_by(|a, b| b.1.total_cmp(&a.1));
        v.extend(m.iter().map(|m| format!("{} {}", t(m.0), charge(m.1))));
        if self.nombre > 1 {
            v.push(tf("%1 processus", &[&self.nombre]));
        }
        v.join(" · ")
    }
}

/// Les moteurs de la carte graphique, avec des mots simples. L'ordre compte.
fn moteur(nom: &str) -> &'static str {
    let n = nom.to_lowercase();
    let a = |v: &[&str]| v.iter().any(|m| n.contains(m));
    if a(&["decode"]) {
        "lecture vidéo"
    } else if a(&["encode"]) {
        "enregistrement vidéo"
    } else if a(&["codec", "jpeg", "video"]) {
        "vidéo"
    } else if a(&["3d"]) {
        "3D"
    } else if a(&["copy"]) {
        "copie"
    } else if a(&["compute"]) {
        "calcul"
    } else {
        "autre"
    }
}
pub fn charge(n: f64) -> String {
    match n {
        n if n < 0.1 => "0 %".into(),
        n if n < 1.0 => "< 1 %".into(),
        n => format!("{:.0} %", n.min(100.0)),
    }
}
/// Toujours en Mo ou en Go, même presque rien.
pub fn taille(n: f64) -> String {
    if n >= MO { pc::taille(n as u64) } else { pc::taille(1 << 20).replace('1', if n < MO / 2.0 { "0" } else { "1" }) }
}

#[derive(Clone)]
struct Identite {
    nom: String,
    windows: bool,
    programme: Option<Arc<Programme>>,
    genre: Quel,
}
fn identite(c: &Catalogue, nom: &str, chemin: &str, hote: &str) -> Identite {
    // Une page Edge WebView2 : c'est l'appli qui s'en sert qui compte.
    let (nom, chemin) = if hote.is_empty() { (nom, chemin) } else { (hote.strip_suffix(".exe").unwrap_or(hote), "") };
    let simple = |nom: String, windows| Identite { nom, windows, programme: None, genre: Quel::Acceleration };
    let overlay = c.programmes.iter().find(|p| p.reglage(Quel::Overlay).is_some_and(|r| r.processus.iter().any(|x| x.eq_ignore_ascii_case(nom))));
    if let Some(p) = overlay {
        return Identite { nom: format!("Overlay {}", t(&p.nom)), windows: false, programme: Some(p.clone()), genre: Quel::Overlay };
    }
    if let Some(p) = c.programmes.iter().find(|p| p.possede(nom, chemin)) {
        return Identite { nom: t(&p.nom), windows: false, programme: Some(p.clone()), genre: Quel::Acceleration };
    }
    if let Some(n) = c.de_windows(nom) {
        return simple(n, true);
    }
    if let Some(n) = c.nom_connu(nom, chemin) {
        return simple(n, false);
    }
    let texte = fiche_fichier(std::path::Path::new(chemin), "FileDescription").map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    simple(texte.unwrap_or_else(|| nom.into()), crate::programmes::dans(chemin, &pc::etendre("%SystemRoot%")))
}

#[derive(Default)]
pub struct Direct {
    /// Le nom d'un programme demande de lire son fichier : une fois suffit.
    identites: HashMap<(String, String, String), Identite>,
    pub cartes: Vec<Carte>,
    /// Dans l'ordre de la page : chacun garde sa place tant qu'il est là, les nouveaux arrivent à la fin, le plus gros d'abord.
    pub groupes: Vec<Groupe>,
    pub lu: bool,
}
impl Direct {
    pub fn vider(&mut self) {
        *self = Direct::default();
    }
    pub fn recevoir(&mut self, r: Releve, c: &Catalogue) {
        let mut v: Vec<Groupe> = vec![];
        for p in r.programmes {
            let i = self.identites.entry((p.nom, p.chemin, p.hote)).or_insert_with_key(|k| identite(c, &k.0, &k.1, &k.2)).clone();
            let n = v.iter().position(|g| g.nom == i.nom).unwrap_or_else(|| {
                v.push(Groupe { nom: i.nom, windows: i.windows, programme: i.programme, genre: i.genre, memoire: 0.0, charge: 0.0, moteurs: vec![], dessus: false, nombre: 0 });
                v.len() - 1
            });
            let g = &mut v[n];
            g.nombre += 1;
            g.memoire += p.memoire;
            g.dessus |= i.genre == Quel::Overlay || (p.dessus && !i.windows);
            for (m, x) in p.moteurs {
                let m = moteur(&m);
                let n = g.moteurs.iter().position(|y| y.0 == m).unwrap_or_else(|| {
                    g.moteurs.push((m, 0.0));
                    g.moteurs.len() - 1
                });
                g.moteurs[n].1 += x;
                g.charge = g.charge.max(g.moteurs[n].1);
            }
        }
        v.sort_by(|a, b| b.memoire.total_cmp(&a.memoire));
        let place = |g: &Groupe| self.groupes.iter().position(|a| a.nom == g.nom).unwrap_or(usize::MAX);
        v.sort_by_key(place);
        (self.groupes, self.cartes, self.lu) = (v, r.cartes, true);
    }
    pub fn resume(&self) -> String {
        let v = self.cartes.iter().filter(|c| c.utilisee >= MO || c.charge >= 1.0);
        v.map(|c| tf("%1 : %2 d'utilisation, %3 de mémoire sur %4.", &[&c.nom, &charge(c.charge), &taille(c.utilisee), &taille(c.totale)])).collect::<Vec<_>>().join("\n")
    }
}

/// Une ligne du tableau. `bascule` : ce qui se coupe d'ici, et si ça répond.
#[derive(Clone)]
pub struct Rangee {
    pub groupe: Groupe,
    pub bascule: Option<(Droite, bool)>,
}
impl Rangee {
    /// Pendant une recherche dans la page, une ligne ordinaire.
    pub fn ligne(&self) -> Ligne {
        let g = &self.groupe;
        let mut l = Ligne::nouvelle(g.nom.clone(), g.detail()).ton(if g.dessus { Ton::Alerte } else { Ton::Discret });
        l = l.droite(Droite::Etat(charge(g.charge), if g.charge >= 1.0 { Ton::Accent } else { Ton::Discret })).droite(Droite::Etat(taille(g.memoire), Ton::Texte));
        match &self.bascule {
            Some((d, oui)) => l.droite(d.clone()).si(*oui),
            None => l,
        }
    }
}
/// Le tableau : une appli par ligne, ses chiffres bien alignés.
pub fn tableau(v: Vec<Rangee>, entete: bool) -> Bloc {
    Bloc::dessin(move |p, x, y, l| {
        let c = *p.t;
        let n = p.d.panneaux.len();
        let (x0, l0, haut) = (x, l, y);
        let (x, l) = (x + DEDANS, l - 2.0 * DEDANS);
        let interrupteur = if l > 520.0 { 128.0 } else { 78.0 };
        let (memoire, usage) = (86.0, 86.0);
        let droite = x + l;
        let place = l - interrupteur - memoire - usage - 12.0;
        let mut y = y;
        if entete {
            let nom = t("Accélération ou overlay");
            let h = p.haut(&nom, 12.0, NORMAL, interrupteur - 14.0).max(18.0);
            y += 12.0;
            let bas = |s: &str, p: &mut Toile, x: f32, l: f32| {
                let k = p.t.discret;
                p.droite(s, rect(x, y + h - 18.0, l, 18.0), 12.0, NORMAL, k)
            };
            p.texte(&t("Appli"), rect(x, y + h - 18.0, place, 18.0), style(12.0, NORMAL, c.discret));
            bas(&t("Utilisation"), p, x + place + 12.0, usage);
            bas(&t("Mémoire"), p, x + place + 12.0 + usage, memoire);
            p.para(&nom, droite - interrupteur + 14.0, y, interrupteur - 14.0, 12.0, NORMAL, c.discret, Align::Right);
            y += h + 9.0;
        }
        for (i, r) in v.iter().enumerate() {
            let g = &r.groupe;
            if i > 0 || entete {
                p.boite(rect(x, y, l, 1.0), 0.0, c.trait_);
            }
            let detail = g.detail();
            let ht = p.haut(&g.nom, 14.0, GRAS, place);
            let hd = if detail.is_empty() { 0.0 } else { 1.0 + p.haut(&detail, 13.0, NORMAL, place) };
            let h = (ht + hd + 22.0).max(44.0).round();
            let ty = y + (h - ht - hd) / 2.0;
            p.para(&g.nom, x, ty, place, 14.0, GRAS, c.texte, Align::Left);
            p.para(&detail, x, ty + ht + 1.0, place, 13.0, NORMAL, if g.dessus { c.alerte } else { c.discret }, Align::Left);
            let milieu = y + h / 2.0;
            p.droite(&charge(g.charge), rect(x + place + 12.0, milieu - 12.0, usage, 24.0), 14.0, NORMAL, if g.charge >= 1.0 { c.accent } else { c.discret });
            p.droite(&taille(g.memoire), rect(x + place + 12.0 + usage, milieu - 12.0, memoire, 24.0), 14.0, NORMAL, c.texte);
            if let Some((Droite::Bascule(oui, nom, a), libre)) = &r.bascule {
                let force = p.force;
                p.force = if *libre { force } else { 0.45 };
                p.bascule(rect(droite - 46.0, milieu - 13.0, 46.0, 26.0), *oui == Some(true), nom, c.vif, a.clone());
                if let Some(b) = p.d.bascules.last_mut() {
                    b.partiel = oui.is_none();
                }
                p.force = force;
            }
            y += h;
        }
        p.d.panneaux.insert(n, Panneau { r: rect(x0, haut, l0, y - haut), rayon: crate::pages::ARRONDI, genre: Genre::Carte });
        y
    })
}

#[cfg(test)]
mod essais {
    use super::super::graphique::Vu;
    use super::*;
    fn faux() -> Catalogue {
        crate::programmes::pour_essais(&serde_json::json!({
            "Programmes": [
                { "Id": "Nav", "Nom": "Navigateur test", "Processus": "OptiMonorFaux", "Exe": "C:\\Windows\\explorer.exe", "Acceleration": { "Format": "Json", "Cle": "x", "Fichier": "C:\\rien.json" } },
                { "Id": "Lanceur", "Nom": "Lanceur test", "Processus": "lanceur", "Exe": "C:\\Windows\\notepad.exe", "Overlay": { "Format": "Json", "Cle": "x", "Fichier": "C:\\rien.json", "Processus": "lanceuroverlay" } }
            ],
            "Noms": [{ "Nom": "Souris test", "Chemin": "*\\souris\\*" }],
            "Windows": { "dwm": "Affichage de Windows (dwm)", "SearchHost": "Recherche Windows" }
        }))
    }
    fn vu(nom: &str, chemin: &str, memoire: f64, moteurs: &[(&str, f64)], dessus: bool) -> Vu {
        Vu { nom: nom.into(), chemin: chemin.into(), hote: String::new(), memoire: memoire * MO, moteurs: moteurs.iter().map(|m| (m.0.to_string(), m.1)).collect(), dessus }
    }
    fn exemple() -> Releve {
        Releve {
            cartes: vec![Carte { nom: "Carte Test 9000".into(), utilisee: 2048.0 * MO, totale: 16384.0 * MO, charge: 37.4 }, Carte { nom: "Puce".into(), utilisee: 0.0, totale: 512.0 * MO, charge: 0.0 }],
            programmes: vec![
                vu("OptiMonorFaux", "C:\\Windows\\OptiMonorFaux.exe", 200.0, &[("3D", 3.2), ("VideoDecode", 0.1)], false),
                vu("OptiMonorFaux", "C:\\Windows\\OptiMonorFaux.exe", 100.0, &[("VideoDecode", 4.0)], false),
                vu("OptiMonorFaux", "D:\\Ailleurs\\OptiMonorFaux.exe", 5.0, &[], false),
                vu("dwm", "", 600.0, &[("3D", 0.4)], true),
                Vu { hote: "SearchHost.exe".into(), ..vu("msedgewebview2", "C:\\W\\msedgewebview2.exe", 30.0, &[], false) },
                vu("lanceuroverlay", "C:\\L\\lanceuroverlay.exe", 40.0, &[("3D", 1.0)], false),
                vu("mini", "C:\\Program Files\\SOURIS\\mini.exe", 20.0, &[], true),
                vu("jeu", "C:\\Jeux\\jeu.exe", 1100.0, &[("3D", 37.0), ("Copy", 2.0)], false),
            ],
        }
    }
    fn dire(d: &Direct, windows: bool) -> String {
        d.groupes.iter().filter(|g| g.windows == windows).map(|g| format!("{} [{}] {} {}", g.nom, g.detail(), charge(g.charge), taille(g.memoire))).collect::<Vec<_>>().join(" | ")
    }
    /// Les mêmes attentes que Tests-Applis.ps1.
    #[test]
    fn applis_en_direct() {
        crate::langue::forcer(None);
        let c = faux();
        let mut d = Direct::default();
        d.recevoir(exemple(), &c);
        assert_eq!(d.resume(), "Carte Test 9000 : 37 % d'utilisation, 2,0 Go de mémoire sur 16,0 Go.");
        assert_eq!(dire(&d, false), "jeu [3D 37 % · copie 2 %] 37 % 1,1 Go | Navigateur test [lecture vidéo 4 % · 3D 3 % · 2 processus] 4 % 300 Mo | Overlay Lanceur test [Overlay en marche · 3D 1 %] 1 % 40 Mo | Souris test [Affiché par-dessus tes fenêtres] 0 % 20 Mo | OptiMonorFaux [] 0 % 5 Mo");
        assert_eq!(dire(&d, true), "Affichage de Windows (dwm) [] < 1 % 600 Mo | Recherche Windows [] 0 % 30 Mo");
        // Une ligne ne saute pas quand les chiffres bougent ; une appli fermée disparaît ; une nouvelle arrive à la fin.
        let mut r = exemple();
        r.programmes[0].memoire = 9000.0 * MO;
        r.programmes.pop();
        r.programmes.push(vu("neuf", "C:\\neuf.exe", 5000.0, &[], false));
        d.recevoir(r, &c);
        assert_eq!(d.groupes.iter().filter(|g| !g.windows).map(|g| g.nom.as_str()).collect::<Vec<_>>(), ["Navigateur test", "Overlay Lanceur test", "Souris test", "OptiMonorFaux", "neuf"]);
        assert_eq!((taille(0.0), taille(MO * 0.7), charge(250.0)), ("0 Mo".into(), "1 Mo".into(), "100 %".into()));
    }
}
