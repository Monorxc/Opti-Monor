//! Les petits programmes livrés à côté d'Opti Monor : le lecteur de musique et la barre des tâches. Chacun marche sans l'application ouverte ; elle les ouvre, les ferme et note s'ils partent avec Windows.
//! Rien ne s'ouvre tout seul : c'est toujours un clic de la personne.
use crate::app::Action;
use crate::choix::Fiche;
use crate::donnees::{effet, Dossier, Value};
use crate::etat::Page;
use crate::langue::{t, tf};
use crate::onglets::{prendre, Bloc, Ctx, Ligne, Partie, Resultat, Ton, B};
use crate::pc::{self, Reg, Rendu};
use crate::systeme;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub const TEXTES: &[(&str, &str)] = &[
    ("Musique d'Opti Monor", "Opti Monor Music"),
    ("Le lecteur", "The player"),
    ("Écoute Spotify et les musiques de ton PC, sans ouvrir Spotify. Il faut un compte Spotify Premium ; tes propres fichiers marchent sans compte.", "Listen to Spotify and the music on your PC, without opening Spotify. A Spotify Premium account is needed; your own files work without an account."),
    ("Son lecteur de musique, si tu l'ouvres, parle aussi à Spotify une fois que tu t'y connectes. Quand les paroles sont affichées, lrclib.net reçoit le titre, l'artiste, l'album et la durée.", "Its music player, if you open it, also talks to Spotify once you sign in. When lyrics are shown, lrclib.net receives the title, the artist, the album and the length."),
    ("Ouvert.", "Open."),
    ("Ouvert : %1 de mémoire en ce moment.", "Open: %1 of memory right now."),
    ("Ouvert : %1 de mémoire en ce moment. Spotify, ouvert aussi, en prend %2.", "Open: %1 of memory right now. Spotify, also open, uses %2."),
    ("Avant de te connecter", "Before you sign in"),
    ("Ce lecteur n'est pas fait par Spotify.", "This player is not made by Spotify."),
    ("À lire", "Read this"),
    ("La connexion se fait sur le site de Spotify", "You sign in on Spotify's website"),
    ("Opti Monor ne voit jamais ton mot de passe. Ce que Spotify lui donne est gardé chiffré sur ce PC.", "Opti Monor never sees your password. What Spotify gives it is kept encrypted on this PC."),
    ("Spotify n'a pas donné son accord", "Spotify has not approved it"),
    ("Ses conditions n'autorisent que ses propres applications. Le risque est petit, mais il existe : Spotify pourrait bloquer le lecteur, ou ton compte.", "Its terms only allow its own apps. The risk is small, but it exists: Spotify could block the player, or your account."),
    ("Il ne retire pas de publicité et ne garde aucun titre", "It removes no ads and keeps no tracks"),
    ("Avec Premium, il n'y en a déjà pas. Sans Premium, Spotify refuse la lecture.", "With Premium, there are already none. Without Premium, Spotify refuses to play."),
    ("Barre d'Opti Monor (essai)", "Opti Monor taskbar (trial)"),
    ("Essayer la barre", "Try the taskbar"),
    ("Une barre flottante en verre clair, posée à côté de celle de Windows : programmes, recherche, musique, batteries. Un clic droit dessus la règle.", "A floating clear glass bar, placed next to the Windows one: programs, search, music, batteries. Right-click it to set it up."),
    ("Remplacer celle de Windows", "Replace the Windows one"),
    ("La barre de Windows se cache tant que celle d'Opti Monor est ouverte. Elle revient dès que tu coupes cette ligne, ou si la nôtre s'arrête.", "The Windows taskbar hides while the Opti Monor one is open. It comes back as soon as you turn this off, or if ours stops."),
    ("Ouvrir avec Windows", "Open with Windows"),
    ("À chaque démarrage du PC.", "Every time the PC starts."),
    ("Remplacer la barre de Windows ?", "Replace the Windows taskbar?"),
    ("C'est un essai. Celle de Windows n'est pas supprimée, seulement cachée : elle revient quand tu veux.", "This is a trial. The Windows one is not removed, only hidden: it comes back whenever you want."),
    ("Pour revenir en arrière", "To go back"),
    ("Coupe cette ligne, ou clic droit sur la barre, puis « Fermer la barre ». Si elle s'arrête toute seule, celle de Windows revient.", "Turn this off, or right-click the bar, then \"Close the bar\". If it stops by itself, the Windows one comes back."),
    ("Si plus rien ne répond", "If nothing responds anymore"),
    ("Ctrl + Maj + Échap ouvre le Gestionnaire des tâches : termine « Barre.exe ».", "Ctrl + Shift + Esc opens Task Manager: end \"Barre.exe\"."),
    ("Remplacer", "Replace"),
    ("%1 n'est pas là. Un antivirus l'a peut-être retiré : mets Opti Monor à jour, ou reprends-le sur sa page.", "%1 is missing. An antivirus may have removed it: update Opti Monor, or get it again from its page."),
    ("%1 ne s'est pas fermé.", "%1 did not close."),
    ("La barre de Windows est revenue.", "The Windows taskbar is back."),
    ("La barre d'Opti Monor prend la place de celle de Windows.", "The Opti Monor taskbar takes the place of the Windows one."),
    ("Il s'ouvrira au prochain démarrage de Windows.", "It will open the next time Windows starts."),
    ("Il ne s'ouvrira plus avec Windows.", "It will no longer open with Windows."),
];

const DEMARRAGE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTORISE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lequel {
    Musique,
    Barre,
}
use Lequel::*;
impl Lequel {
    fn nom(self) -> &'static str {
        if self == Musique { "Musique" } else { "Barre" }
    }
    /// Son nom dans les programmes qui partent avec Windows.
    fn valeur(self) -> &'static str {
        if self == Musique { "Opti Monor Musique" } else { "Opti Monor Barre" }
    }
    pub fn exe(self, d: &Dossier) -> PathBuf {
        d.0.join("Application\\Lanceur").join(format!("{}.exe", self.nom()))
    }
    /// Les siens seulement : un autre programme peut s'appeler « Musique.exe ».
    fn ouverts(self, d: &Dossier) -> Vec<systeme::Processus> {
        let ici = self.exe(d).display().to_string();
        systeme::processus(&[self.nom()]).into_iter().filter(|p| p.chemin().is_some_and(|c| c.eq_ignore_ascii_case(&ici))).collect()
    }
    fn page(self) -> Page {
        if self == Musique { Page::Outils } else { Page::BarreTaches }
    }
}
/// Ce qu'un programme de ce dossier dit de lui.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vue {
    present: bool,
    ouvert: bool,
    memoire: u64,
    /// Ce que Spotify prend pendant ce temps, s'il est ouvert.
    spotify: u64,
    demarrage: bool,
    remplace: bool,
}
/// Sa mémoire à lui seul, sans ce qu'il partage avec les autres.
fn memoire(numero: u32) -> u64 {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, numero) else { return 0 };
        let mut m = PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        let _ = K32GetProcessMemoryInfo(p, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb);
        let _ = CloseHandle(p);
        m.PrivateUsage as u64
    }
}
fn remplace(d: &Dossier) -> bool {
    remplace_dans(&std::fs::read_to_string(d.donnee("barre").join("barre.ini")).unwrap_or_default())
}
fn remplace_dans(ini: &str) -> bool {
    ini.lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim().eq_ignore_ascii_case("Remplacer") && v.trim() == "1"))
}
pub fn lire(x: Lequel, d: &Dossier) -> Vue {
    let v = x.ouverts(d);
    let coupe = matches!(pc::lire(AUTORISE, x.valeur()), Some(Reg::Octets(o)) if o.first().is_some_and(|b| b % 2 == 1)); // coupé dans le Gestionnaire des tâches
    Vue {
        present: x.exe(d).is_file(),
        ouvert: !v.is_empty(),
        memoire: v.iter().map(|p| memoire(p.numero)).sum(),
        spotify: if x == Musique { systeme::processus(&["Spotify"]).iter().map(|p| memoire(p.numero)).sum() } else { 0 },
        demarrage: !pc::lire_texte(DEMARRAGE, x.valeur()).is_empty() && !coupe,
        remplace: x == Barre && remplace(d),
    }
}
/// Lui parle, et attend sa réponse. Lancé sans passer par l'Explorateur : Windows poserait sa question sur les fichiers venus d'Internet.
fn dire(x: Lequel, d: &Dossier, args: &[&str]) -> Rendu<bool> {
    let exe = x.exe(d);
    effet(&format!("{} {}", x.nom(), args.join(" ")), || -> Rendu<bool> {
        let mut p = std::process::Command::new(&exe).args(args).current_dir(exe.parent().unwrap_or(&d.0)).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
        let fin = Instant::now() + Duration::from_secs(10);
        loop {
            match p.try_wait().map_err(|e| e.to_string())? {
                Some(s) => return Ok(s.success()),
                None if Instant::now() > fin => return Ok(false),
                None => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    })
}
pub fn ouvrir(x: Lequel, d: &Dossier) -> Rendu<()> {
    let exe = x.exe(d);
    if !exe.is_file() {
        return Err(tf("%1 n'est pas là. Un antivirus l'a peut-être retiré : mets Opti Monor à jour, ou reprends-le sur sa page.", &[&format!("{}.exe", x.nom())]));
    }
    effet(&format!("ouvrir {}", x.nom()), || std::process::Command::new(&exe).current_dir(exe.parent().unwrap_or(&d.0)).spawn().map(drop))
}
/// La barre rend d'abord celle de Windows. Vrai : il était ouvert.
pub fn fermer(x: Lequel, d: &Dossier) -> Rendu<bool> {
    if x.ouverts(d).is_empty() {
        return Ok(false);
    }
    if dire(x, d, &["--quitter"])? || pc::a_blanc() { Ok(true) } else { Err(tf("%1 ne s'est pas fermé.", &[&format!("{}.exe", x.nom())])) }
}
fn regler_demarrage(x: Lequel, d: &Dossier, oui: bool) -> Rendu<()> {
    if oui {
        pc::ecrire(DEMARRAGE, x.valeur(), &Reg::Texte(format!("\"{}\"", x.exe(d).display())))?;
    } else {
        pc::enlever(DEMARRAGE, x.valeur())?;
    }
    pc::enlever(AUTORISE, x.valeur())
}

// ------------------------------------------------- Pour « Retirer Opti Monor » ------

/// Ceux qui sont ouverts ou qui partent avec Windows.
pub fn restes(d: &Dossier) -> Vec<String> {
    [Musique, Barre].into_iter().filter(|x| !x.ouverts(d).is_empty() || !pc::lire_texte(DEMARRAGE, x.valeur()).is_empty()).map(|x| t(if x == Musique { "Musique d'Opti Monor" } else { "Barre d'Opti Monor (essai)" })).collect()
}
pub fn retirer(d: &Dossier) -> Rendu<()> {
    [Musique, Barre].into_iter().try_for_each(|x| {
        fermer(x, d)?;
        if pc::lire_texte(DEMARRAGE, x.valeur()).is_empty() { Ok(()) } else { regler_demarrage(x, d, false) }
    })
}

// ------------------------------------------------------------- Dans les onglets ------

pub struct Ici {
    lequel: Lequel,
    vue: Option<Vue>,
}
impl Ici {
    pub fn nouveau(lequel: Lequel) -> Ici {
        Ici { lequel, vue: None }
    }
    pub fn lire(&self, c: &mut Ctx) {
        let (Some(d), x) = (c.dossier(), self.lequel) else { return };
        c.faire("compagnon-lu", move || lire(x, &d));
    }
    /// Rien tant qu'il n'est pas livré avec cette version, ou pas encore lu.
    pub fn partie(&self) -> Option<Partie> {
        let v = self.vue.as_ref().filter(|v| v.present)?;
        let a = |quoi: &str, v: Value| Action::faire(self.lequel.page(), quoi, v);
        let etat = match (v.ouvert, v.memoire, v.spotify) {
            (false, ..) => String::new(),
            (_, 0, _) => t("Ouvert."),
            (_, m, 0) => tf("Ouvert : %1 de mémoire en ce moment.", &[&pc::taille(m)]),
            (_, m, s) => tf("Ouvert : %1 de mémoire en ce moment. Spotify, ouvert aussi, en prend %2.", &[&pc::taille(m), &pc::taille(s)]),
        };
        let boutons = |l: Ligne| {
            let l = if etat.is_empty() { l } else { l.note(etat.clone(), Ton::Discret) };
            let l = if v.ouvert { l.bouton(B::simple(t("Fermer"), a("compagnon-fermer", Value::Null))) } else { l };
            l.bouton(B::simple(t("Ouvrir"), a("compagnon-ouvrir", Value::Null)))
        };
        let demarrage = Ligne::nouvelle(t("Ouvrir avec Windows"), t("À chaque démarrage du PC.")).bascule(v.demarrage, a("compagnon-demarrage", (!v.demarrage).into()));
        Some(match self.lequel {
            Musique => Partie::lignes(t("Musique d'Opti Monor"), vec![
                boutons(Ligne::nouvelle(t("Le lecteur"), t("Écoute Spotify et les musiques de ton PC, sans ouvrir Spotify. Il faut un compte Spotify Premium ; tes propres fichiers marchent sans compte."))).mots("spotify musique lecteur"),
                Ligne::nouvelle(t("Avant de te connecter"), t("Ce lecteur n'est pas fait par Spotify.")).bouton(B::simple(t("À lire"), a("voir-compagnon", Value::Null))),
            ]),
            Barre => Partie::lignes(t("Barre d'Opti Monor (essai)"), vec![
                boutons(Ligne::nouvelle(t("Essayer la barre"), t("Une barre flottante en verre clair, posée à côté de celle de Windows : programmes, recherche, musique, batteries. Un clic droit dessus la règle."))).mots("taskbar barre remplacer"),
                Ligne::nouvelle(t("Remplacer celle de Windows"), t("La barre de Windows se cache tant que celle d'Opti Monor est ouverte. Elle revient dès que tu coupes cette ligne, ou si la nôtre s'arrête."))
                    .bascule(v.remplace, if v.remplace { a("compagnon-remplacer", false.into()) } else { a("voir-compagnon", Value::Null) }),
                demarrage,
            ]),
        })
    }
    /// Vrai : c'était pour lui.
    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) -> bool {
        if !["voir-compagnon", "compagnon-ouvrir", "compagnon-fermer", "compagnon-demarrage", "compagnon-remplacer"].contains(&quoi) {
            return false;
        }
        let (Some(d), x, oui) = (c.dossier(), self.lequel, crate::donnees::vrai(v)) else { return true };
        match quoi {
            "voir-compagnon" => c.fiche(self.fiche()),
            "compagnon-ouvrir" => c.faire("compagnon-fait", move || {
                let r = ouvrir(x, &d).map(|_| String::new());
                std::thread::sleep(Duration::from_millis(if pc::a_blanc() { 0 } else { 900 }));
                r
            }),
            "compagnon-fermer" => c.faire("compagnon-fait", move || fermer(x, &d).map(|_| String::new())),
            "compagnon-demarrage" => c.faire("compagnon-fait", move || regler_demarrage(x, &d, oui).map(|_| t(if oui { "Il s'ouvrira au prochain démarrage de Windows." } else { "Il ne s'ouvrira plus avec Windows." }))),
            _ => {
                c.fermer_fiche();
                c.faire("compagnon-fait", move || {
                    let fait = dire(x, &d, &["--remplacer", if oui { "oui" } else { "non" }])? || pc::a_blanc();
                    if !fait {
                        return Err(t("Windows n'a pas répondu."));
                    }
                    if oui && x.ouverts(&d).is_empty() {
                        ouvrir(x, &d)?;
                    }
                    Ok(t(if oui { "La barre d'Opti Monor prend la place de celle de Windows." } else { "La barre de Windows est revenue." }))
                });
            }
        }
        true
    }
    fn fiche(&self) -> Fiche {
        let l = |a: &str, b: &str| Ligne::nouvelle(t(a), t(b));
        match self.lequel {
            Musique => Fiche {
                titre: t("Avant de te connecter"),
                texte: t("Ce lecteur n'est pas fait par Spotify."),
                blocs: vec![Bloc::Lignes(vec![
                    l("La connexion se fait sur le site de Spotify", "Opti Monor ne voit jamais ton mot de passe. Ce que Spotify lui donne est gardé chiffré sur ce PC."),
                    l("Spotify n'a pas donné son accord", "Ses conditions n'autorisent que ses propres applications. Le risque est petit, mais il existe : Spotify pourrait bloquer le lecteur, ou ton compte."),
                    l("Il ne retire pas de publicité et ne garde aucun titre", "Avec Premium, il n'y en a déjà pas. Sans Premium, Spotify refuse la lecture."),
                ])],
                boutons: vec![(t("Fermer"), false, Action::FermerVolet)],
                ..Default::default()
            },
            Barre => Fiche {
                titre: t("Remplacer la barre de Windows ?"),
                texte: t("C'est un essai. Celle de Windows n'est pas supprimée, seulement cachée : elle revient quand tu veux."),
                blocs: vec![Bloc::Lignes(vec![
                    l("Pour revenir en arrière", "Coupe cette ligne, ou clic droit sur la barre, puis « Fermer la barre ». Si elle s'arrête toute seule, celle de Windows revient."),
                    l("Si plus rien ne répond", "Ctrl + Maj + Échap ouvre le Gestionnaire des tâches : termine « Barre.exe »."),
                ])],
                boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Remplacer"), true, Action::faire(Page::BarreTaches, "compagnon-remplacer", true))],
                ..Default::default()
            },
        }
    }
    /// Vrai : c'était pour lui.
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) -> Option<Resultat> {
        match quoi {
            "compagnon-lu" => self.vue = prendre(r).or(self.vue.take()),
            "compagnon-fait" => {
                match prendre::<Rendu<String>>(r) {
                    Some(Ok(s)) if s.is_empty() => {}
                    Some(Ok(s)) | Some(Err(s)) => c.dire(s),
                    None => c.dire(t("Ce travail s'est arrêté avant la fin.")),
                }
                self.lire(c);
            }
            _ => return Some(r),
        }
        None
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn cartes() {
        crate::langue::forcer(None);
        assert!(Ici::nouveau(Musique).partie().is_none(), "pas encore lu");
        assert!(Ici { lequel: Musique, vue: Some(Vue::default()) }.partie().is_none(), "pas livré avec cette version");
        let v = Vue { present: true, ouvert: true, memoire: 9 << 20, spotify: 800 << 20, ..Default::default() };
        let dit = |lequel, vue: &Vue| format!("{:?}", Ici { lequel, vue: Some(vue.clone()) }.partie());
        assert!(dit(Musique, &v).contains("Ouvert : 9") && dit(Musique, &v).contains("en prend 800"));
        assert!(dit(Musique, &v).contains("compagnon-fermer") && !dit(Musique, &Vue { ouvert: false, ..v.clone() }).contains("compagnon-fermer"));
        assert!(dit(Barre, &v).contains("voir-compagnon"), "remplacer demande d'abord");
        assert!(!dit(Barre, &Vue { remplace: true, ..v }).contains("voir-compagnon"), "revenir en arrière ne demande rien");
    }
    #[test]
    fn choix_de_la_barre() {
        assert_eq!(["[Barre]\r\nRemplacer = 1\r\n", "Remplacer=0", "", "; Remplacer\nAutre=1"].map(remplace_dans), [true, false, false, false]);
    }
    #[test]
    fn rien_d_ouvert() {
        let d = Dossier(std::env::temp_dir().join("OptiMonorEssai-compagnons"));
        assert_eq!(lire(Barre, &d).present, false);
        assert_eq!(fermer(Barre, &d), Ok(false));
        assert!(ouvrir(Musique, &d).unwrap_err().contains("Musique.exe"));
    }
}
