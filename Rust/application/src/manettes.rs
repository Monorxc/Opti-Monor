//! Déconnecter une manette, et la remettre. Le travail est fait par `Batteries.exe` (1.3), le même que celui du clic droit sur un logo : voir Manettes.cs.
//! Une souris ou un clavier n'est jamais proposé.
use crate::batteries::{self, Logos};
use crate::donnees::{mot, Dossier, Value};
use crate::langue::{lire as dire, t, tf};
use crate::pc::{self, Rendu};
use crate::systeme;
use serde_json::json;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manette {
    pub id: String,
    pub nom: String,
    /// usb, bluetooth ou xbox.
    pub lien: String,
    /// la, coupee ou debranchee.
    pub etat: String,
    /// Coupée jusqu'à ce qu'on la remette ici.
    pub garder: bool,
    /// Déconnectée, elle se recharge quand même : seule sa partie « jeu » est coupée.
    pub recharge: bool,
}
impl Manette {
    pub fn la(&self) -> bool {
        self.etat == "la"
    }
    pub fn cable(&self) -> bool {
        self.lien == "usb"
    }
    pub fn detail(&self) -> String {
        let recharge = if self.etat != "coupee" || !self.cable() { "" } else if self.recharge { "Elle se recharge toujours." } else { "Elle ne se recharge pas pendant ce temps." };
        let suite = if recharge.is_empty() { String::new() } else { format!(" {}", t(recharge)) };
        t(match (&*self.etat, self.cable(), self.garder) {
            ("la", true, _) if self.recharge => "Branchée avec son câble. Déconnectée, elle se recharge toujours : Windows te demandera l'autorisation.",
            ("la", true, _) => "Branchée avec son câble. Déconnectée, elle ne se recharge plus.",
            ("la", ..) => "Connectée sans fil. Déconnectée, elle s'éteint.",
            ("debranchee", ..) => "Son câble est débranché. Elle restera déconnectée quand tu le rebrancheras, sauf si tu la remets ici.",
            (_, true, true) => "Déconnectée, même si tu rebranches son câble. Pour la remettre ici, Windows te demandera l'autorisation.",
            (_, true, false) => "Déconnectée. Rebranche son câble, ou remets-la ici : Windows te demandera l'autorisation.",
            (_, false, true) => "Déconnectée, même si tu appuies sur son bouton.",
            (_, false, false) => "Déconnectée. Appuie sur son bouton pour la remettre.",
        }) + &suite
    }
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manettes {
    /// Une manette déconnectée revient d'elle-même : par son bouton, ou en rebranchant son câble.
    pub revient: bool,
    pub liste: Vec<Manette>,
}
pub fn comprendre(texte: &str) -> Manettes {
    let mut m = Manettes { revient: true, liste: vec![] };
    for c in texte.trim_start_matches('\u{feff}').lines().map(|l| l.split('\t').collect::<Vec<_>>()) {
        match c[..] {
            ["revient", v, ..] => m.revient = v.trim() != "0",
            [id, nom, lien, etat, garder, ref suite @ ..] => m.liste.push(Manette { id: id.into(), nom: nom.into(), lien: lien.into(), etat: etat.into(), garder: garder.trim() == "1", recharge: suite.first().is_some_and(|r| r.trim() == "1") }),
            _ => {}
        }
    }
    m
}
pub fn lire(d: &Dossier) -> Rendu<Manettes> {
    batteries::demander(d, "manettes", 8).map(|s| comprendre(&s))
}
/// Une manette doit rester coupée : le programme des logos la surveille, il part avec Windows.
pub fn gardees(d: &Dossier) -> bool {
    std::fs::read_to_string(d.donnee("manettes.tsv")).is_ok_and(|s| s.lines().map(|l| l.split('\t').collect::<Vec<_>>()).any(|c| c.len() >= 4 && c[3].trim() == "1"))
}

// --------------------------------------------------------------- Les gestes ------

#[derive(Clone, Debug, PartialEq)]
pub enum Geste {
    Couper(Manette),
    /// Un programme s'en sert : avec l'autorisation de Windows.
    Forcer(Manette),
    Remettre(Manette),
    Revient(bool),
}
impl Geste {
    /// Ce qui se lit pendant ce temps.
    pub fn attente(&self) -> String {
        t(match self {
            Geste::Forcer(_) => "Windows te demande l'autorisation...",
            Geste::Couper(m) if m.recharge && !pc::administrateur() => "Windows te demande l'autorisation...",
            Geste::Remettre(m) if m.cable() && m.etat == "coupee" => "Windows te demande l'autorisation...",
            Geste::Couper(_) => "La manette se déconnecte...",
            _ => "",
        })
    }
}
const MOTS: [&str; 7] = ["fait", "occupee", "droits", "refus", "introuvable", "impossible", "rate"];

/// Demande à Batteries.exe, et rend son mot.
pub fn appeler(d: &Dossier, quoi: &str, id: &str) -> Rendu<String> {
    let exe = d.batteries_exe();
    if !exe.is_file() {
        return Err(t("Il manque le fichier Application\\Lanceur\\Batteries.exe."));
    }
    // Avec les droits, il redémarre la prise de la manette : l'arrêter au milieu la laisserait désactivée.
    let r = pc::faire_commande(&exe.display().to_string(), &["manette", quoi, id], if pc::administrateur() { 120 } else { 30 })?;
    if pc::a_blanc() {
        // Un essai peut choisir la réponse.
        let voulu = std::fs::read_to_string(d.donnee(&format!("essai-manette-{quoi}.txt"))).unwrap_or_default();
        return Ok(if voulu.is_empty() { "fait".into() } else { voulu.trim().into() });
    }
    let lu = r.texte.split(['\t', '\r', '\n']).next().unwrap_or_default().to_string();
    Ok(if MOTS.contains(&&*lu) { lu } else { "rate".into() })
}
/// Avec les droits : seulement forcer ou remettre. Batteries.exe vérifie encore que c'est bien une manette.
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("manette", |v, d, _| {
    let quoi = mot(&v[0]);
    if !["forcer", "remettre"].contains(&&*quoi) {
        return Err(t("Ce travail s'est arrêté avant la fin."));
    }
    appeler(d, &quoi, &mot(&v[1])).map(|m| json!(m))
})];
fn avec_droits(d: &Dossier, quoi: &str, id: &str) -> Rendu<String> {
    match crate::admin::demander("manette", json!([quoi, id]), d, &mut |_| {}) {
        Err(e) if crate::admin::refuse(&e) => Ok("refus".into()),
        r => r.map(|v: Value| mot(&v)),
    }
}
/// Ce qui s'est passé : un mot de `MOTS`, et si Steam est ouvert. Hors du fil de la fenêtre.
pub fn faire(d: &Dossier, g: &Geste) -> Rendu<(String, bool)> {
    let avant = gardees(d);
    let r = match g {
        Geste::Couper(m) => appeler(d, "couper", &m.id).and_then(|r| if r == "droits" { avec_droits(d, "forcer", &m.id) } else { Ok(r) }),
        Geste::Forcer(m) => avec_droits(d, "forcer", &m.id),
        Geste::Remettre(m) => appeler(d, "remettre", &m.id).and_then(|r| if r == "droits" { avec_droits(d, "remettre", &m.id) } else { Ok(r) }),
        Geste::Revient(oui) => appeler(d, "revient", if *oui { "1" } else { "0" }),
    }?;
    let apres = gardees(d);
    if avant != apres {
        // Sans ce fichier, le programme des logos s'arrête tout de suite : personne ne la garderait déconnectée.
        if apres && !d.donnee("batteries.json").exists() {
            d.ecrire("batteries.json", &Logos::lire(d).0).map_err(|e| e.to_string())?;
        }
        batteries::suivre_windows(d, &Logos::lire(d), apres)?;
    }
    let steam = r == "occupee" && !systeme::processus(&["steam"]).is_empty();
    Ok((r, steam))
}
/// La phrase à montrer. $revient : le choix en cours.
pub fn phrase(g: &Geste, mot: &str, revient: bool) -> String {
    let nom = |m: &Manette| dire(&m.nom);
    let rate = |s: &str| t(match mot {
        "refus" => "Windows n'a pas eu ton autorisation : rien n'a changé.",
        "introuvable" => "Cette manette n'est plus là.",
        _ => s,
    });
    match (g, mot == "fait") {
        (Geste::Couper(m) | Geste::Forcer(m), true) => tf(if !revient && m.lien != "xbox" { "%1 : déconnectée. Elle le reste jusqu'à ce que tu la remettes ici." } else if m.cable() { "%1 : déconnectée. Rebranche son câble pour la remettre, ou remets-la ici." } else { "%1 : déconnectée. Appuie sur son bouton pour la remettre." }, &[&nom(m)]),
        (Geste::Remettre(m), true) => tf(if m.etat == "debranchee" { "%1 : elle marchera dès que tu rebrancheras son câble." } else if m.cable() { "%1 : elle marche de nouveau." } else { "%1 : appuie sur son bouton pour la rallumer." }, &[&nom(m)]),
        (Geste::Revient(oui), true) => t(if *oui { "Une manette déconnectée reviendra d'elle-même." } else { "Une manette déconnectée le restera, jusqu'à ce que tu la remettes ici." }),
        (Geste::Couper(m) | Geste::Forcer(m), false) => rate(if m.cable() { "Windows a refusé de la déconnecter. Tu peux débrancher son câble." } else { "Cette manette ne s'éteint pas depuis le PC. Garde son bouton appuyé quelques secondes." }),
        (Geste::Remettre(_), false) => rate("Elle n'est pas revenue. Débranche son câble, puis rebranche-le."),
        (Geste::Revient(_), false) => t("Ce choix n'a pas pu être gardé."),
    }
}
/// Un programme s'en sert : que faire ?
pub fn question(m: &Manette, steam: bool) -> crate::choix::Fiche {
    use crate::app::Action;
    let steam = if steam { t(" Steam est ouvert : c'est souvent lui.") } else { String::new() };
    crate::choix::Fiche {
        titre: t("Un programme se sert de cette manette"),
        texte: tf("Tant qu'il l'utilise, Windows ne la laisse pas partir.%1 Ferme-le puis réessaie, ou déconnecte-la quand même : Windows te demandera l'autorisation, et ce programme la verra partir comme si tu débranchais son câble.", &[&steam]),
        boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Déconnecter quand même"), true, Action::Manette(Geste::Forcer(m.clone())))],
        ..Default::default()
    }
}

pub const TEXTES: &[(&str, &str)] = &[
    ("Déconnecter une manette", "Disconnect a controller"),
    ("Un interrupteur par manette, branchée ou sans fil. Pareil avec un clic droit sur son logo, dans la barre des tâches.", "One switch per controller, wired or wireless. Same with a right-click on its icon in the taskbar."),
    ("Branchée avec son câble. Déconnectée, elle se recharge toujours : Windows te demandera l'autorisation.", "Connected with its cable. Disconnected, it still charges: Windows will ask for your permission."),
    ("Branchée avec son câble. Déconnectée, elle ne se recharge plus.", "Connected with its cable. Disconnected, it no longer charges."),
    ("Elle se recharge toujours.", "It is still charging."),
    ("Elle ne se recharge pas pendant ce temps.", "It does not charge in the meantime."),
    ("Connectée sans fil. Déconnectée, elle s'éteint.", "Connected wirelessly. Disconnected, it turns off."),
    ("Son câble est débranché. Elle restera déconnectée quand tu le rebrancheras, sauf si tu la remets ici.", "Its cable is unplugged. It will stay disconnected when you plug it back in, unless you bring it back here."),
    ("Déconnectée, même si tu rebranches son câble. Pour la remettre ici, Windows te demandera l'autorisation.", "Disconnected, even if you plug its cable back in. To bring it back here, Windows will ask for your permission."),
    ("Déconnectée. Rebranche son câble, ou remets-la ici : Windows te demandera l'autorisation.", "Disconnected. Plug its cable back in, or bring it back here: Windows will ask for your permission."),
    ("Déconnectée, même si tu appuies sur son bouton.", "Disconnected, even if you press its button."),
    ("Déconnectée. Appuie sur son bouton pour la remettre.", "Disconnected. Press its button to bring it back."),
    ("%1 connectée", "%1 connected"),
    ("Aucune manette en ce moment", "No controller right now"),
    ("Branche-la ou allume-la : tu pourras la déconnecter d'ici.", "Plug it in or turn it on: you will be able to disconnect it from here."),
    ("Revient toute seule", "Comes back by itself"),
    ("Sans fil : dès que tu appuies sur son bouton. Avec un câble : dès que tu le rebranches. Coupe cette ligne pour qu'elle reste déconnectée jusqu'à ce que tu la remettes ici, sauf avec l'adaptateur sans fil Xbox.", "Wireless: as soon as you press its button. With a cable: as soon as you plug it back in. Turn this off to keep it disconnected until you bring it back here, except with the Xbox wireless adapter."),
    ("La manette se déconnecte...", "The controller is disconnecting..."),
    ("%1 : déconnectée. Elle le reste jusqu'à ce que tu la remettes ici.", "%1: disconnected. It stays that way until you bring it back here."),
    ("%1 : déconnectée. Rebranche son câble pour la remettre, ou remets-la ici.", "%1: disconnected. Plug its cable back in, or bring it back here."),
    ("%1 : déconnectée. Appuie sur son bouton pour la remettre.", "%1: disconnected. Press its button to bring it back."),
    ("%1 : elle marchera dès que tu rebrancheras son câble.", "%1: it will work as soon as you plug its cable back in."),
    ("%1 : elle marche de nouveau.", "%1: it works again."),
    ("%1 : appuie sur son bouton pour la rallumer.", "%1: press its button to turn it on again."),
    ("Une manette déconnectée reviendra d'elle-même.", "A disconnected controller will come back by itself."),
    ("Une manette déconnectée le restera, jusqu'à ce que tu la remettes ici.", "A disconnected controller will stay that way until you bring it back here."),
    ("Windows n'a pas eu ton autorisation : rien n'a changé.", "Windows did not get your permission: nothing changed."),
    ("Cette manette n'est plus là.", "This controller is no longer there."),
    ("Windows a refusé de la déconnecter. Tu peux débrancher son câble.", "Windows refused to disconnect it. You can unplug its cable."),
    ("Elle n'est pas revenue. Débranche son câble, puis rebranche-le.", "It did not come back. Unplug its cable, then plug it in again."),
    ("Ce choix n'a pas pu être gardé.", "This choice could not be saved."),
    ("Un programme se sert de cette manette", "A program is using this controller"),
    (" Steam est ouvert : c'est souvent lui.", " Steam is open: it is often the one."),
    ("Tant qu'il l'utilise, Windows ne la laisse pas partir.%1 Ferme-le puis réessaie, ou déconnecte-la quand même : Windows te demandera l'autorisation, et ce programme la verra partir comme si tu débranchais son câble.", "While it is in use, Windows does not let it go.%1 Close that program and try again, or disconnect it anyway: Windows will ask for your permission, and the program will see it leave as if you unplugged its cable."),
    ("Déconnecter quand même", "Disconnect anyway"),
    ("Une manette n'est pas revenue : débranche son câble, puis rebranche-le.", "A controller did not come back: unplug its cable, then plug it in again."),
    ("La manette n'a pas pu être changée : %1", "The controller could not be changed: %1"),
];

#[cfg(test)]
mod essais {
    use super::*;
    fn m(lien: &str, etat: &str, garder: bool) -> Manette {
        Manette { id: "x".into(), nom: "Manette DualSense Edge".into(), lien: lien.into(), etat: etat.into(), garder, recharge: false }
    }
    #[test]
    fn lecture() {
        let x = comprendre("revient\t0\r\nUSB\\A\tManette DualSense Edge\tusb\tcoupee\t1\r\nabîmée\tligne\r\nBTHENUM\\B\tManette DualSense\tbluetooth\tla\t0\r\n");
        assert_eq!((x.revient, x.liste.len()), (false, 2));
        assert_eq!(x.liste[0], Manette { id: "USB\\A".into(), ..m("usb", "coupee", true) });
        assert!(x.liste[1].la() && !x.liste[1].cable());
        assert_eq!([comprendre("A\tB\tusb\tla\t0\t1\r\n"), comprendre("A\tB\tusb\tla\t0\t0"), comprendre("A\tB\tusb\tla\t0")].map(|x| x.liste[0].recharge), [true, false, false], "le programme des logos d'avant ne le dit pas");
        assert_eq!(comprendre(""), Manettes { revient: true, liste: vec![] });
    }
    #[test]
    fn phrases() {
        crate::langue::forcer(None);
        let (fil, sans) = (m("usb", "la", false), m("bluetooth", "la", false));
        let edge = |etat: &str, recharge| Manette { recharge, ..m("usb", etat, false) }.detail();
        assert!(edge("la", true).contains("elle se recharge toujours") && edge("la", false).ends_with("elle ne se recharge plus."));
        assert!(edge("coupee", true).ends_with("l'autorisation. Elle se recharge toujours.") && edge("coupee", false).ends_with(" Elle ne se recharge pas pendant ce temps."));
        assert!(edge("debranchee", false).ends_with("la remets ici.") && !m("bluetooth", "coupee", false).detail().contains("recharge"));
        assert_eq!(phrase(&Geste::Couper(fil.clone()), "fait", true), "Manette DualSense Edge : déconnectée. Rebranche son câble pour la remettre, ou remets-la ici.");
        assert_eq!(phrase(&Geste::Couper(sans.clone()), "fait", true), "Manette DualSense Edge : déconnectée. Appuie sur son bouton pour la remettre.");
        assert_eq!(phrase(&Geste::Forcer(fil.clone()), "fait", false), "Manette DualSense Edge : déconnectée. Elle le reste jusqu'à ce que tu la remettes ici.");
        assert_eq!(phrase(&Geste::Forcer(fil.clone()), "refus", true), "Windows n'a pas eu ton autorisation : rien n'a changé.");
        assert!(phrase(&Geste::Couper(sans), "impossible", true).starts_with("Cette manette ne s'éteint pas"));
        assert!(phrase(&Geste::Remettre(m("usb", "coupee", true)), "rate", false).starts_with("Elle n'est pas revenue"));
        assert_eq!(phrase(&Geste::Couper(m("xbox", "la", false)), "fait", false), "Manette DualSense Edge : déconnectée. Appuie sur son bouton pour la remettre.", "une place Xbox n'est jamais gardée coupée");
        assert!(question(&fil, true).texte.contains("Steam") && !question(&fil, false).texte.contains("Steam"));
        assert_eq!(Geste::Remettre(m("bluetooth", "coupee", true)).attente(), "");
    }
    #[test]
    fn a_surveiller() {
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-manettes-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("")).unwrap();
        assert!(!gardees(&d));
        std::fs::write(d.donnee("manettes.tsv"), "revient\t1\nUSB\\A\tPad\tusb\t0\n").unwrap();
        assert!(!gardees(&d));
        std::fs::write(d.donnee("manettes.tsv"), "revient\t0\nUSB\\A\tPad\tusb\t1\n").unwrap();
        assert!(gardees(&d) && Logos::lire(&d).avec_windows(&d));
        // Avec les droits, rien d'autre que forcer ou remettre.
        assert!(ADMIN[0].1(&json!(["couper", "USB\\A"]), &d, &mut |_| {}).is_err());
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
