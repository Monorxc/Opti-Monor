//! Outils : des logiciels utiles rangés par catégorie, d'abord ceux du PC, puis ceux qu'on peut ajouter. L'onglet Mises à jour fait le travail (recherche, installation) : voir `maj::Commun`.
use super::maj::Commun;
use super::*;
use crate::donnees::*;
use crate::langue::lire;
use crate::maj::{dater, Copie, EtatOutil};
use crate::pc;
use serde_json::json;
use std::path::Path;

pub const TEXTES: &[(&str, &str)] = &[];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[];

/// Un outil de Windows : nom, explication, programme, arguments.
type Windows = (String, String, String, String);
#[derive(Default)]
pub struct Ici {
    windows: Vec<Windows>,
}
/// Ceux donnés par un dossier ne sont montrés que s'ils y sont : ils ne sont pas livrés avec Opti Monor.
fn windows(d: &Dossier) -> Vec<Windows> {
    let v = crate::inventaire::catalogue(d);
    let fiche = |o: &Value| {
        let m = |k: &str| mot(&o[k]);
        let commande = m("Commande");
        let cible = if commande.is_empty() { d.0.join("Application").join(m("Chemin")).canonicalize().ok()?.to_string_lossy().trim_start_matches("\\\\?\\").to_string() } else { commande };
        Some((m("Nom"), m("Description"), cible, m("Arguments")))
    };
    liste(&v["Windows"]).into_iter().filter_map(fiche).collect()
}

/// Où il en est, sous son explication.
fn phrase(x: &Commun, cle: &str, e: &EtatOutil) -> String {
    if e.spotify.is_some() {
        return x.phrase_spotify();
    }
    if x.installation.as_ref().is_some_and(|i| i.0 == cle) {
        return t("winget le télécharge chez l'éditeur. Son installation va s'ouvrir.");
    }
    if cle == "Revo" && x.reception.is_some() {
        return x.phrase_reception();
    }
    let Some(c) = &e.copie else { return String::new() };
    let mut s = if c.version.is_empty() { t("Sur ce PC") } else { format!("Version {}", c.version) };
    if !c.installe {
        s += &t(", sans installation");
    }
    if !e.nouvelle.is_empty() || !e.au_site.is_empty() {
        s += &tf(". La %1%2 est disponible", &[&e.nouvelle, &e.au_site]);
    }
    if e.copies.len() > 1 {
        let vieille = e.copies.iter().map(|c| c.date.as_str()).filter(|d| d.len() >= 4).min().map_or(String::new(), |d| tf(", la plus vieille de %1", &[&&d[..4]]));
        s += &tf(". Tu en as %1 copies%2", &[&e.copies.len(), &vieille]);
    }
    s.push('.');
    if !e.doublon.is_empty() {
        s = format!("{s} {}", e.doublon);
    }
    s
}
fn boutons(x: &Commun, o: &Value, e: &EtatOutil) -> Vec<B> {
    let m = |k: &str| mot(&o[k]);
    let (cle, nom, site) = (m("Cle"), lire(&m("Nom")), m("Site"));
    let faire = |quoi: &str| Action::faire(Page::Outils, quoi, cle.as_str());
    let vers_site = |texte: &str| B::simple(t(texte), Action::faire(Page::Maj, "voir-page", site.as_str()));
    let ouvrir = || B::simple(t("Ouvrir"), faire("voir-ouvrir")).nom(tf("Ouvrir %1", &[&nom]));
    if let Some(s) = &e.spotify {
        let mut v = x.boutons_spotify(false);
        if !s.exe.is_empty() && x.spotify.is_none() {
            v.push(ouvrir());
        }
        return v;
    }
    let winget = !e.id.is_empty() && x.lu.winget;
    let Some(c) = &e.copie else {
        if cle == "Revo" {
            return x.boutons_revo(false);
        }
        let mut v = vec![];
        if !site.is_empty() {
            v.push(vers_site(if winget { "Site" } else { "Télécharger sur le site" }));
        }
        if winget {
            v.push(x.bouton_winget(&cle, &nom, &e.id, true));
        }
        return v;
    };
    let mut v = vec![];
    if e.copies.len() > 1 {
        v.push(B::simple(t("Voir les copies"), faire("voir-copies")));
    }
    if !e.nouvelle.is_empty() {
        if cle == "Revo" {
            v.extend(x.boutons_revo(false).pop());
        } else if winget {
            v.push(x.bouton_winget(&cle, &nom, &e.id, false));
        }
    }
    if !e.au_site.is_empty() {
        v.push(vers_site("Télécharger sur le site"));
    }
    if !c.fichier.is_empty() {
        v.push(ouvrir());
    }
    v
}
fn ligne(x: &Commun, o: &Value, e: &EtatOutil) -> Ligne {
    let neuf = !e.nouvelle.is_empty() || !e.au_site.is_empty() || e.spotify.as_ref().is_some_and(|s| s.nouveau);
    let l = Ligne::nouvelle(lire(&mot(&o["Nom"])), t(&mot(&o["Texte"]))).note(phrase(x, &mot(&o["Cle"]), e), if neuf { Ton::Alerte } else { Ton::Discret });
    boutons(x, o, e).into_iter().fold(l, Ligne::bouton)
}
fn copies(e: &Etat, cle: &str) -> Vec<Copie> {
    e.lu::<Commun>().and_then(|x| Some(x.lu.etat_outil(x.lu.outil(cle)?).copies)).unwrap_or_default()
}
/// Une seule suffit. Opti Monor ne supprime rien.
fn fiche_copies(nom: &str, cle: &str, v: &[Copie]) -> Fiche {
    let chez_moi = std::env::var("USERPROFILE").unwrap_or_default();
    let court = |f: &str| if f.to_lowercase().starts_with(&chez_moi.to_lowercase()) { format!("~{}", &f[chez_moi.len()..]) } else { f.to_string() };
    let lignes = v
        .iter()
        .enumerate()
        .map(|(n, c)| {
            let mut s = if c.version.is_empty() { t("Version inconnue") } else { format!("Version {}", c.version) };
            if !c.date.is_empty() {
                s += &dater(", fichier du {0:dd/MM/yyyy}", &c.date);
            }
            if c.installe {
                s += &t(", installé");
            }
            let l = Ligne::nouvelle(if c.fichier.is_empty() { t("Installé, programme introuvable") } else { court(&c.fichier) }, s + ".");
            if c.fichier.is_empty() { l } else { l.bouton(B::simple(t("Montrer"), Action::faire(Page::Outils, "voir-montrer", json!({ "cle": cle, "n": n })))) }
        })
        .collect();
    Fiche {
        titre: tf("%1 : %2 copies", &[&nom, &v.len()]),
        texte: t("Une seule suffit : garde la première. Opti Monor ne supprime rien, « Montrer » ouvre le dossier pour que tu puisses le faire."),
        blocs: vec![Bloc::Lignes(lignes)],
        boutons: vec![(t("Fermer"), true, Action::FermerVolet)],
        ..Default::default()
    }
}
/// Un outil s'ouvre depuis son dossier, comme avec un double clic : certains y cherchent leurs fichiers.
fn ouvrir(f: &str) -> Rendu<()> {
    use windows::core::{w, HSTRING};
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let dossier = HSTRING::from(Path::new(f).parent().unwrap_or(Path::new("")).as_os_str());
    effet(&format!("ouvrir {f}"), || {
        let r = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(f), None, &dossier, SW_SHOWNORMAL) };
        if r.0 as usize > 32 { Ok(()) } else { Err(windows::core::Error::from_thread().message()) }
    })
}
/// Ouvre le dossier de ce fichier, et le montre.
fn montrer_fichier(f: &str) -> Rendu<()> {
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

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        if let Some(d) = c.dossier().filter(|_| self.windows.is_empty()) {
            c.faire("windows", move || windows(&d));
        }
        c.agir(Action::faire(Page::Maj, "voir-ouvrir", Value::Null));
    }
    fn page(&self, e: &Etat) -> Contenu {
        let intro = t("De bons outils pour un PC de jeu : d'abord ceux que tu as, puis ceux que tu peux ajouter. « Installer » passe par winget, l'outil de Microsoft : il prend le programme chez l'éditeur, puis ouvre son installation.");
        let tete = vec![B::simple(t("Voir les mises à jour"), Action::Aller(Page::Maj))];
        let Some(x) = e.lu::<Commun>().filter(|x| x.pret()) else { return Contenu { intro, tete, ..Default::default() } };
        let mut parties = vec![];
        // Pas de liste tant qu'on ne sait pas : un outil installé ne doit pas passer pour absent.
        let connu = x.lu.outils.is_object() || !x.lu.lecture;
        if !connu {
            parties.push(Partie::nouvelle("", vec![Bloc::Texte(t("Je regarde ce qui est déjà sur ton PC..."), Ton::Discret)]));
        } else {
            if !x.lu.winget {
                parties.push(Partie::nouvelle("", vec![Bloc::Texte(t("winget n'est pas sur ce PC : les boutons ouvrent les sites des éditeurs. Il est gratuit dans le Microsoft Store, sous le nom « Programme d'installation d'application »."), Ton::Discret)]));
            }
            let mut listes: [(usize, Vec<Bloc>); 2] = Default::default();
            let mut etats = x.outils.iter();
            for groupe in liste(&x.lu.catalogue["Categories"]) {
                let mut lignes: [Vec<Ligne>; 2] = Default::default();
                for (o, e) in liste(&groupe["Outils"]).into_iter().zip(&mut etats) {
                    let absent = e.copie.is_none();
                    // Pour l'autre marque de carte, ou montré seulement s'il est là.
                    if (vrai(&o["Carte"]) && o["Carte"] != x.lu.carte.marque) || (absent && vrai(&o["SiPresent"])) {
                        continue;
                    }
                    lignes[usize::from(absent)].push(ligne(x, o, e));
                }
                for ((n, blocs), v) in listes.iter_mut().zip(lignes) {
                    if !v.is_empty() {
                        *n += v.len();
                        blocs.extend([Bloc::Groupe(t(&mot(&groupe["Nom"]))), Bloc::Lignes(v)]);
                    }
                }
            }
            for ((n, blocs), nom) in listes.into_iter().zip(["Sur ton PC", "Pas installés"]) {
                if n > 0 {
                    parties.push(Partie::nouvelle(format!("{} ({n})", t(nom)), blocs));
                }
            }
        }
        if !self.windows.is_empty() {
            let v = self.windows.iter().enumerate().map(|(n, w)| B::simple(t(&w.0), Action::faire(Page::Outils, "voir-windows", n)).aide(t(&w.1))).collect();
            parties.push(Partie::nouvelle(t("Déjà dans Windows"), vec![Bloc::Boutons(v)]));
        }
        Contenu { intro, tete, parties, ..Default::default() }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "voir-windows" => {
                if let Some((nom, _, cible, arguments)) = v.as_u64().and_then(|n| self.windows.get(n as usize)).cloned() {
                    c.ouvrir(&t(&nom), &cible, &arguments, "");
                }
            }
            "voir-ouvrir" => {
                let Some(f) = c.e.lu::<Commun>().and_then(|x| {
                    let e = x.lu.etat_outil(x.lu.outil(&mot(v))?);
                    e.spotify.map(|s| s.exe).or(e.copie.map(|c| c.fichier)).filter(|f| !f.is_empty())
                }) else { return };
                c.faire("ouvert", move || ouvrir(&f).map_err(|_| tf("%1 n'a pas été ouvert.", &[&Path::new(&f).file_name().unwrap_or_default().to_string_lossy()])));
            }
            "voir-copies" => {
                let cle = mot(v);
                let nom = c.e.lu::<Commun>().and_then(|x| Some(lire(&mot(&x.lu.outil(&cle)?["Nom"])))).unwrap_or_default();
                let v = copies(c.e, &cle);
                c.fiche(fiche_copies(&nom, &cle, &v));
            }
            "voir-montrer" => {
                let Some(f) = v["n"].as_u64().and_then(|n| copies(c.e, &mot(&v["cle"])).get(n as usize).map(|x| x.fichier.clone())) else { return };
                c.faire("ouvert", move || montrer_fichier(&f).map_err(|e| tf("Impossible d'ouvrir le dossier : %1", &[&e])));
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        if quoi == "windows" {
            self.windows = prendre(r).unwrap_or_default();
        } else if let Some(Err(s)) = prendre::<Rendu<()>>(r) {
            c.dire(s);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::super::maj::essais::{commun_faux, dire, maj, outils};
    use super::*;
    fn vue(x: &Commun, cle: &str) -> String {
        let (o, e) = crate::inventaire::outils(&x.lu.catalogue).into_iter().zip(&x.outils).find(|(o, _)| o["Cle"] == cle).unwrap();
        format!("{} [{}]", phrase(x, cle, e), dire(&ligne(x, o, e)))
    }
    #[test]
    fn lignes() {
        let Some(mut x) = commun_faux(maj(), outils()) else { return };
        assert_eq!(vue(&x, "HWiNFO"), "Version 8.48. La 8.54 est disponible. [Mettre à jour, Ouvrir]");
        assert_eq!(vue(&x, "Occt"), " [Site, Installer]");
        assert_eq!(vue(&x, "UserDiag"), " [Télécharger sur le site]");
        assert_eq!(vue(&x, "MemTest86"), " [Télécharger sur le site]");
        assert_eq!(vue(&x, "Autoruns"), "Version 14.31, sans installation. Tu en as 2 copies, la plus vieille de 2019. [Voir les copies, Ouvrir]");
        assert_eq!(vue(&x, "Parsec"), "Version 150. []", "installé, sans programme connu : rien à ouvrir");
        assert_eq!(vue(&x, "Revo"), "Version 2.7.2. La 2.7.5 est disponible. [Mettre à jour, Ouvrir]");
        assert!(vue(&x, "Geek").contains("La 1.6.1.201 est disponible.") && vue(&x, "Geek").ends_with("[Télécharger sur le site, Ouvrir]"));
        x.lu.winget = false;
        assert_eq!(vue(&x, "Occt"), " [Télécharger sur le site]", "sans winget : le site");
    }
    #[test]
    fn copies() {
        let Some(x) = commun_faux(maj(), outils()) else { return };
        let v = x.lu.etat_outil(x.lu.outil("Autoruns").unwrap()).copies;
        let f = fiche_copies("Autoruns", "Autoruns", &v);
        let Bloc::Lignes(l) = &f.blocs[0] else { panic!() };
        assert_eq!((f.titre.as_str(), l[0].detail.as_str(), l[1].detail.as_str()), ("Autoruns : 2 copies", "Version 14.31, fichier du 17/06/2026.", "Version 13.9, fichier du 28/06/2019."));
    }
    /// Ni MSI Utility ni ServiWin ne sont livrés : ils ne se montrent que si quelqu'un les a posés là. Battery Hub n'est jamais proposé.
    #[test]
    fn jamais_livres() {
        let c = crate::inventaire::essais::vrai_catalogue();
        if c.is_null() {
            return;
        }
        let d = Dossier(Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("essai-windows"));
        let app = d.0.join("Application");
        std::fs::create_dir_all(&app).unwrap();
        let source = ["../donnees/fr", "../MODE JEU", "../.."].iter().map(|x| Path::new(env!("CARGO_MANIFEST_DIR")).join(x).join("Application/Outils.psd1")).find(|f| f.is_file()).unwrap();
        std::fs::copy(source, app.join("Outils.psd1")).unwrap();
        let v = windows(&d);
        std::fs::remove_dir_all(&d.0).unwrap();
        assert!(!v.is_empty() && v.len() == liste(&c["Windows"]).iter().filter(|o| vrai(&o["Commande"])).count());
        assert!(!c.to_string().contains("BatteryHub") && !c.to_string().contains("Battery Hub"));
    }
}
