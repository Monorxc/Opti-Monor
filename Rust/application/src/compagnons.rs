//! Les petits programmes livrés à côté d'Opti Monor : la barre des tâches, l'explorateur de fichiers, le gestionnaire des tâches, le mélangeur de volume et le lecteur de musique. Chacun marche sans l'application ouverte ; elle les ouvre, les ferme et note s'ils partent avec Windows.
//! Rien ne s'ouvre tout seul : c'est toujours un clic de la personne.
use crate::app::Action;
use crate::choix::Fiche;
use crate::donnees::{effet, Dossier, Value};
use crate::etat::Page;
use crate::langue::{t, tf};
use crate::onglets::{prendre, Bloc, Ctx, Ligne, Partie, Resultat, Ton, B};
use crate::ouverture::{self, Vrai};
use crate::pc::{self, Reg, Rendu};
use crate::systeme;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const TEXTES: &[(&str, &str)] = &[
    ("Musique d'Opti Monor", "Opti Monor Music"),
    ("Le lecteur", "The player"),
    ("Écoute les musiques de ton PC, sans compte : thèmes, paroles, notes, égaliseur, mode cinéma. Spotify n'y est pas pour le moment.", "Listen to the music on your PC, without an account: themes, lyrics, notes, equalizer, cinema mode. Spotify is not in it for now."),
    ("Dans son lecteur de musique, quand les paroles sont affichées, lrclib.net reçoit le titre, l'artiste, l'album et la durée. Wikipédia reçoit le nom de l'artiste, seulement quand tu ouvres sa page.", "In its music player, when lyrics are shown, lrclib.net receives the title, the artist, the album and the length. Wikipedia receives the artist's name, only when you open their page."),
    ("Ouvert.", "Open."),
    ("Ouvert : %1 de mémoire en ce moment.", "Open: %1 of memory right now."),
    ("Barre d'Opti Monor (essai)", "Opti Monor taskbar (trial)"),
    ("Essayer la barre", "Try the taskbar"),
    ("Une barre flottante en verre clair, posée à côté de celle de Windows : programmes, recherche, musique, batteries. Un clic droit dessus la règle.", "A floating clear glass bar, placed next to the Windows one: programs, search, music, batteries. Right-click it to set it up."),
    ("Remplacer celle de Windows", "Replace the Windows one"),
    ("Celle d'Opti Monor prend sa place. Celle de Windows revient dès que tu coupes cette ligne, ou si la nôtre s'arrête.", "The Opti Monor one takes its place. The Windows one comes back as soon as you turn this off, or if ours stops."),
    ("Ouvrir avec Windows", "Open with Windows"),
    ("À chaque démarrage du PC.", "Every time the PC starts."),
    ("Remplacer la barre de Windows ?", "Replace the Windows taskbar?"),
    ("C'est un essai. L'Explorateur de Windows se ferme et rend sa mémoire. Tes programmes ouverts et tes fichiers ne bougent pas.", "This is a trial. Windows Explorer closes and gives its memory back. Your open programs and your files stay as they are."),
    ("Pour revenir en arrière", "To go back"),
    ("Coupe cette ligne, ou clic droit sur la barre, puis « Fermer la barre ». Si elle s'arrête toute seule, celle de Windows revient.", "Turn this off, or right-click the bar, then \"Close the bar\". If it stops by itself, the Windows one comes back."),
    ("Si plus rien ne répond", "If nothing responds anymore"),
    ("Ctrl + Alt + Maj + B rend la barre de Windows tout de suite. Sinon : Ctrl + Maj + Échap, clic droit sur « Explorateur Windows », puis « Redémarrer ».", "Ctrl + Alt + Shift + B gives the Windows taskbar back at once. Otherwise: Ctrl + Shift + Esc, right-click \"Windows Explorer\", then \"Restart\"."),
    ("Ce qui change", "What changes"),
    ("Notre barre montre elle-même les notifications et fait tourner ton diaporama. Ouvrir les Paramètres ou une application du Store fait revenir l'Explorateur, le temps de s'en servir.", "Our taskbar shows the notifications itself and keeps your slideshow going. Opening Settings or a Store app brings Explorer back for as long as you use it."),
    ("Avec Wallpaper Engine, ou s'il te manque quelque chose", "With Wallpaper Engine, or if you miss something"),
    ("Clic droit sur la barre, « Modifier la barre », « Plus de réglages », « Écrans », puis « Garder le bureau de Windows ». Sa mémoire n'est alors pas rendue.", "Right-click the bar, \"Edit the bar\", \"More settings\", \"Displays\", then \"Keep the Windows desktop\". Its memory is then not given back."),
    ("Explorateur d'Opti Monor", "Opti Monor file explorer"),
    ("L'explorateur de fichiers", "The file explorer"),
    ("Ouvrir mes dossiers avec lui", "Open my folders with it"),
    ("Un double-clic sur un dossier, Windows + E et « Ce PC » s'ouvrent dans l'explorateur d'Opti Monor.", "Double-clicking a folder, Windows + E and \"This PC\" open in the Opti Monor file explorer."),
    ("Ouvrir tes dossiers avec l'explorateur d'Opti Monor ?", "Open your folders with the Opti Monor file explorer?"),
    ("Celui de Windows reste sur ton PC. Il garde l'icône de la Corbeille, le Panneau de configuration et les fenêtres « Ouvrir » et « Enregistrer sous ».", "The Windows one stays on your PC. It keeps the Recycle Bin icon, the Control Panel and the \"Open\" and \"Save as\" windows."),
    ("Coupe cette ligne, ou ouvre « Rendre les dossiers à Windows », dans Documents, Opti Monor.", "Turn this off, or open \"Give folders back to Windows\", in Documents, Opti Monor."),
    ("S'il plante ou disparaît", "If it crashes or disappears"),
    ("Tes dossiers s'ouvrent quand même avec Windows. Une limite : si un antivirus efface le petit fichier Dossiers-relais.exe, un double-clic sur un dossier donne une erreur, jusqu'à ce que tu ouvres Opti Monor.", "Your folders still open with Windows. One limit: if an antivirus deletes the small file Dossiers-relais.exe, double-clicking a folder gives an error, until you open Opti Monor."),
    ("Les ouvrir avec lui", "Open them with it"),
    ("Tes dossiers s'ouvrent maintenant avec l'explorateur d'Opti Monor.", "Your folders now open with the Opti Monor file explorer."),
    ("Tes dossiers s'ouvrent de nouveau avec Windows.", "Your folders open with Windows again."),
    ("Un autre programme ouvre déjà tes dossiers : rien n'a changé.", "Another program already opens your folders: nothing has changed."),
    ("Tes dossiers n'ont pas changé de programme.", "Your folders did not change program."),
    ("Mélangeur de volume", "Volume mixer"),
    ("Le mélangeur", "The mixer"),
    ("Le volume de chaque programme, à côté de l'horloge. Chacun peut avoir sa sortie et son micro.", "The volume of each program, next to the clock. Each one can have its own output and microphone."),
    ("Des onglets, la recherche, la taille des disques et un clic droit qui va à l'essentiel.", "Tabs, search, disk sizes and a right-click menu that gets to the point."),
    ("La barre de Windows était restée cachée : elle est remise.", "The Windows taskbar had stayed hidden: it is back."),
    ("La barre d'Opti Monor n'a pas pris la place : celle de Windows est revenue.", "The Opti Monor taskbar did not take the place: the Windows one is back."),
    ("Remplacer", "Replace"),
    ("Barre d'Opti Monor", "Opti Monor taskbar"),
    ("L'installer dans le menu Démarrer", "Install it in the Start menu"),
    ("Avec son icône à lui : il s'ouvre sans passer par Opti Monor.", "With its own icon: it opens without going through Opti Monor."),
    ("« %1 » est dans le menu Démarrer.", "\"%1\" is in the Start menu."),
    ("« %1 » n'est plus dans le menu Démarrer.", "\"%1\" is no longer in the Start menu."),
    ("%1 n'est pas là. Un antivirus l'a peut-être retiré : mets Opti Monor à jour, ou reprends-le sur sa page.", "%1 is missing. An antivirus may have removed it: update Opti Monor, or get it again from its page."),
    ("%1 ne s'est pas fermé.", "%1 did not close."),
    ("La barre de Windows est revenue.", "The Windows taskbar is back."),
    ("La barre d'Opti Monor prend la place de celle de Windows.", "The Opti Monor taskbar takes the place of the Windows one."),
    ("Il s'ouvrira au prochain démarrage de Windows.", "It will open the next time Windows starts."),
    ("Il ne s'ouvrira plus avec Windows.", "It will no longer open with Windows."),
    ("Gestionnaire des tâches d'Opti Monor", "Opti Monor Task Manager"),
    ("Le gestionnaire des tâches", "The task manager"),
    ("Ce qui occupe ton PC, ce qui part avec Windows, et de quoi arrêter un programme figé.", "What keeps your PC busy, what starts with Windows, and a way to stop a frozen program."),
    ("Ctrl + Maj + Échap", "Ctrl + Shift + Esc"),
    ("En ce moment, celui de Windows s'ouvre.", "Right now, the Windows one opens."),
    ("En ce moment, celui d'Opti Monor s'ouvre.", "Right now, the Opti Monor one opens."),
    ("Celui d'Opti Monor s'ouvre. Il marche, mais une version plus récente est prête.", "The Opti Monor one opens. It works, but a newer version is ready."),
    ("Celui d'Opti Monor s'ouvre. Opti Monor a changé de place : remets-le en place pour qu'il retrouve tes réglages.", "The Opti Monor one opens. Opti Monor has moved: put it back in place so that it finds your settings again."),
    ("Un fichier de celui d'Opti Monor a disparu, sans doute à cause d'un antivirus. Remets-le en place, ou rends celui de Windows.", "A file of the Opti Monor one is gone, probably because of an antivirus. Put it back in place, or give the Windows one back."),
    ("Les fichiers de celui d'Opti Monor ont disparu, sans doute à cause d'un antivirus. Rends celui de Windows, ou mets Opti Monor à jour.", "The files of the Opti Monor one are gone, probably because of an antivirus. Give the Windows one back, or update Opti Monor."),
    ("Un autre programme a déjà cette place : %1. Opti Monor n'y touche pas.", "Another program already has this place: %1. Opti Monor does not touch it."),
    ("Un programme qui n'est plus là tient encore cette place : %1. Le raccourci n'ouvre plus rien.", "A program that is gone still holds this place: %1. The shortcut no longer opens anything."),
    ("Rendre celui de Windows", "Give the Windows one back"),
    ("Remplacer celui de Windows", "Replace the Windows one"),
    ("Le mettre à jour", "Update it"),
    ("Le remettre en place", "Put it back in place"),
    ("Remplacer le Gestionnaire des tâches de Windows ?", "Replace the Windows Task Manager?"),
    ("Ctrl + Maj + Échap, et tout ce qui ouvre le Gestionnaire de Windows, ouvrira celui d'Opti Monor. Celui de Windows reste sur ton PC, sans être modifié.", "Ctrl + Shift + Esc, and everything that opens the Windows Task Manager, will open the Opti Monor one. The Windows one stays on your PC, unmodified."),
    ("Windows va te demander ton accord", "Windows will ask for your permission"),
    ("Pour « Taches.exe », avec « Éditeur inconnu » : Opti Monor n'est pas signé. Il copie deux petits fichiers dans Program Files. Si tu réponds « Non », rien ne change.", "For \"Taches.exe\", with \"Unknown publisher\": Opti Monor is not signed. It copies two small files into Program Files. If you answer \"No\", nothing changes."),
    ("Reviens ici et clique sur « Rendre celui de Windows ». Windows te demandera ton accord une deuxième fois.", "Come back here and click \"Give the Windows one back\". Windows will ask for your permission a second time."),
    ("Celui de Windows s'ouvre à sa place. Une limite : si un antivirus efface le petit fichier Taches-relais.exe, le raccourci n'ouvre plus rien, jusqu'à ce que tu reviennes ici.", "The Windows one opens instead. One limit: if an antivirus deletes the small file Taches-relais.exe, the shortcut no longer opens anything, until you come back here."),
    ("S'il plante ou ne s'ouvre pas", "If it crashes or does not open"),
    ("Ctrl + Maj + Échap ouvre maintenant celui d'Opti Monor.", "Ctrl + Shift + Esc now opens the Opti Monor one."),
    ("Ctrl + Maj + Échap ouvre de nouveau celui de Windows.", "Ctrl + Shift + Esc opens the Windows one again."),
    ("Tu n'as pas donné ton accord à Windows : rien n'a changé.", "You did not give Windows your permission: nothing has changed."),
    ("Un autre programme a déjà la place du Gestionnaire de Windows : rien n'a changé.", "Another program already has the place of the Windows Task Manager: nothing has changed."),
    ("Le programme copié ne s'ouvre pas, sans doute à cause d'un antivirus : rien n'a changé.", "The copied program does not open, probably because of an antivirus: nothing has changed."),
    ("Opti Monor a les droits d'administrateur : Windows ne te demanderait rien. Rouvre-le sans eux, puis recommence.", "Opti Monor has administrator rights: Windows would not ask you anything. Reopen it without them, then try again."),
    ("Celui de Windows n'a pas été remplacé.", "The Windows one was not replaced."),
    ("Celui de Windows n'a pas pu revenir.", "The Windows one could not come back."),
    ("Le Gestionnaire des tâches d'Opti Monor a perdu un fichier : Ctrl + Maj + Échap peut ne plus rien ouvrir. Va dans « Nos programmes ».", "The Opti Monor Task Manager lost a file: Ctrl + Shift + Esc may no longer open anything. Go to \"Our programs\"."),
];

const DEMARRAGE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const AUTORISE: &str = "HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lequel {
    Musique,
    Barre,
    Dossiers,
    Taches,
    Melangeur,
}
use Lequel::*;
pub const TOUS: [Lequel; 5] = [Barre, Dossiers, Taches, Melangeur, Musique];
impl Lequel {
    fn nom(self) -> &'static str {
        match self {
            Musique => "Musique",
            Barre => "Barre",
            Dossiers => "Dossiers",
            Taches => "Taches",
            Melangeur => "Melangeur",
        }
    }
    /// Son nom dans les programmes qui partent avec Windows.
    fn valeur(self) -> &'static str {
        match self {
            Musique => "Opti Monor Musique",
            Barre => "Opti Monor Barre",
            Dossiers => "Opti Monor Dossiers",
            Taches => "Opti Monor Taches",
            Melangeur => "Melangeur", // le même que dans son propre menu : il ne part jamais deux fois
        }
    }
    fn titre(self) -> String {
        t(match self {
            Musique => "Musique d'Opti Monor",
            Barre => "Barre d'Opti Monor (essai)",
            Dossiers => "Explorateur d'Opti Monor",
            Taches => "Gestionnaire des tâches d'Opti Monor",
            Melangeur => "Mélangeur de volume",
        })
    }
    /// Son nom dans le menu Démarrer.
    fn enseigne(self) -> String {
        if self == Barre { t("Barre d'Opti Monor") } else { self.titre() }
    }
    /// Il prend la place d'une partie de Windows.
    pub fn remplace_windows(self) -> bool {
        matches!(self, Barre | Dossiers | Taches | Melangeur)
    }
    /// Deux d'entre eux peuvent être sur la même page : chacun reconnaît ses boutons et ses réponses.
    fn a_lui(self, quoi: &str) -> String {
        format!("{quoi}-{}", self.nom())
    }
    pub fn exe(self, d: &Dossier) -> PathBuf {
        d.0.join("Application\\Lanceur").join(format!("{}.exe", self.nom()))
    }
    /// Celui à qui parler. Le gestionnaire a une copie dans Program Files : elle sert si un antivirus a retiré celui d'ici.
    fn outil(self, d: &Dossier) -> PathBuf {
        let ici = self.exe(d);
        if self != Taches || ici.is_file() { ici } else { copie().filter(|c| c.is_file()).unwrap_or(ici) }
    }
    /// Les siens seulement : un autre programme peut s'appeler « Musique.exe ».
    fn ouverts(self, d: &Dossier) -> Vec<systeme::Processus> {
        let mut ici = vec![self.exe(d).display().to_string()];
        // Le raccourci de Windows ouvre celui de Program Files.
        ici.extend(copie().filter(|_| self == Taches).map(|c| c.display().to_string()));
        systeme::processus(&[self.nom()]).into_iter().filter(|p| p.chemin().is_some_and(|c| ici.iter().any(|i| c.eq_ignore_ascii_case(i)) || est_l_ancien(&c, self.nom(), d))).collect()
    }
}
/// Ouvert pendant une mise à jour, il tourne encore depuis la version mise de côté. Défaite, elle l'a déplacé là sous un autre nom.
pub fn est_l_ancien(chemin: &str, nom: &str, d: &Dossier) -> bool {
    let c = chemin.to_lowercase();
    let nom = format!("\\{}.exe", nom.to_lowercase());
    c.starts_with(&d.donnee("version-precedente").display().to_string().to_lowercase()) && c.strip_suffix(crate::remplacer::RETIRE).unwrap_or(&c).ends_with(&nom)
}
const ICI: Page = Page::NosProgrammes;
/// Ce qu'un programme de ce dossier dit de lui.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Vue {
    present: bool,
    ouvert: bool,
    memoire: u64,
    demarrage: bool,
    remplace: bool,
    /// Il est dans le menu Démarrer.
    menu: bool,
    /// Pour le gestionnaire des tâches seulement.
    place: Place,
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
/// La barre, avant une mise à jour : ouverte, et à la place de celle de Windows.
pub fn barre_avant(d: &Dossier) -> (bool, bool) {
    let ouverte = !Barre.ouverts(d).is_empty() && barre_en_place();
    (ouverte, ouverte && remplace(d))
}
/// Elle revient comme elle était. Arrêtée de force, elle a oublié qu'elle remplaçait celle de Windows.
pub fn barre_apres(d: &Dossier, (ouverte, remplacait): (bool, bool)) {
    if ouverte {
        let _ = relancer(Barre, d);
        if remplacait && !remplace(d) {
            let _ = dire(Barre, d, &["--remplacer", "oui"]);
        }
    }
}
/// À l'ouverture : une mise à jour coupée vient d'être défaite, et la barre ouverte tourne depuis un fichier mis de côté. Elle se rouvre depuis le
/// sien : « Ouvrir Windows sans l'Explorateur » n'est rallumé que pour celle-là.
fn ramener(d: &Dossier) {
    use windows::core::{w, PCWSTR};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowThreadProcessId};
    let mut numero = 0;
    if let Ok(f) = unsafe { FindWindowW(w!("OptiMonor.Barre"), PCWSTR::null()) } {
        unsafe { GetWindowThreadProcessId(f, Some(&mut numero)) };
    }
    let ouverte = systeme::Processus { numero, nom: Barre.nom().into() };
    if numero != 0 && Barre.exe(d).is_file() && ouverte.chemin().is_some_and(|c| est_l_ancien(&c, Barre.nom(), d)) {
        let avant = barre_avant(d);
        if fermer(Barre, d) == Ok(true) {
            barre_apres(d, avant);
        }
    }
}
fn remplace_dans(ini: &str) -> bool {
    ini.lines().any(|l| l.split_once('=').is_some_and(|(k, v)| k.trim().eq_ignore_ascii_case("Remplacer") && v.trim() == "1"))
}
/// Fermée, la barre laisse derrière elle, quelques secondes, un programme qui remet les icônes du bureau : elle n'est plus ouverte pour autant.
fn barre_en_place() -> bool {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenMutexW, SYNCHRONIZATION_SYNCHRONIZE};
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, windows::core::w!("Local\\OptiMonor.Barre")).map(|m| CloseHandle(m)).is_ok() }
}
pub fn lire(x: Lequel, d: &Dossier) -> Vue {
    let v = x.ouverts(d);
    let coupe = matches!(pc::lire(AUTORISE, x.valeur()), Some(Reg::Octets(o)) if o.first().is_some_and(|b| b % 2 == 1)); // coupé dans le Gestionnaire des tâches
    Vue {
        present: x.exe(d).is_file(),
        ouvert: !v.is_empty() && (x != Barre || barre_en_place()),
        memoire: v.iter().map(|p| memoire(p.numero)).sum(),
        demarrage: part_avec_windows(x, d) && !coupe,
        remplace: match x {
            Barre => remplace(d),
            Dossiers => ouvre_les_dossiers(),
            Musique | Melangeur | Taches => false,
        },
        place: if x == Taches { place(d) } else { Place::Windows },
        menu: crate::liens::a_son_lien(&x.exe(d)),
    }
}
/// Celui de ce dossier-ci. Le mélangeur existe aussi tout seul, et un autre dossier d'Opti Monor peut servir encore.
fn est_a_nous(commande: &str, exe: &Path) -> bool {
    appele(commande).is_some_and(|p| p.display().to_string().eq_ignore_ascii_case(&exe.display().to_string()))
}
fn part_avec_windows(x: Lequel, d: &Dossier) -> bool {
    est_a_nous(&pc::lire_texte(DEMARRAGE, x.valeur()), &x.exe(d))
}
/// Opti Monor a été déplacé, ou l'ancien dossier effacé : ce qui partait avec Windows ne partirait plus.
fn a_perdu_le_sien(commande: &str, nom: &str) -> bool {
    appele(commande).is_some_and(|p| p.display().to_string().to_lowercase().ends_with(&format!("\\application\\lanceur\\{}.exe", nom.to_lowercase())) && !p.exists() && p.ancestors().last().is_some_and(Path::exists))
}
fn vers_ici(x: Lequel, d: &Dossier) {
    if x.exe(d).is_file() {
        // Seulement le chemin : coupé dans le Gestionnaire des tâches, il le reste.
        let _ = pc::ecrire(DEMARRAGE, x.valeur(), &Reg::Texte(format!("\"{}\"", x.exe(d).display())));
    }
}
/// Les dossiers d'où viennent nos programmes : ceux qui sont ouverts, puis ceux qui partent avec Windows.
pub fn dossiers_connus() -> Vec<PathBuf> {
    let ouverts = systeme::processus(&TOUS.map(|x| x.nom())).into_iter().filter_map(|p| p.chemin()).map(PathBuf::from);
    ouverts.chain(TOUS.into_iter().filter_map(|x| appele(&pc::lire_texte(DEMARRAGE, x.valeur())).map(PathBuf::from))).filter_map(|p| dossier_de(&p)).collect()
}
/// « X\\Application\\Lanceur\\Barre.exe » : X.
pub fn dossier_de(exe: &Path) -> Option<PathBuf> {
    let l = exe.parent()?;
    let est = |p: &Path, n: &str| p.file_name().is_some_and(|x| x.eq_ignore_ascii_case(n));
    (est(l, "Lanceur") && est(l.parent()?, "Application")).then(|| l.parent()?.parent().map(Path::to_path_buf)).flatten()
}
/// Après la reprise d'un ancien dossier : ce qui partait de là-bas avec Windows part d'ici.
pub fn suivre(d: &Dossier, ancien: &Dossier) {
    TOUS.into_iter().filter(|x| part_avec_windows(*x, ancien)).for_each(|x| vers_ici(x, d));
}
/// Lui parle, et attend sa réponse : 0 quand c'est fait. Lancé sans passer par l'Explorateur : Windows poserait sa question sur les fichiers venus d'Internet.
fn dire(x: Lequel, d: &Dossier, args: &[&str]) -> Rendu<i32> {
    let exe = x.outil(d);
    effet(&format!("{} {}", x.nom(), args.join(" ")), || -> Rendu<i32> {
        let mut p = std::process::Command::new(&exe).args(args).current_dir(exe.parent().unwrap_or(&d.0)).creation_flags(0x0800_0000).spawn().map_err(|e| e.to_string())?;
        // La barre de Windows, figée, peut mettre quarante secondes à revenir.
        let fin = Instant::now() + Duration::from_secs(if x == Barre { 45 } else { 10 });
        loop {
            match p.try_wait().map_err(|e| e.to_string())? {
                Some(s) => return Ok(s.code().unwrap_or(-1)),
                None if Instant::now() > fin => return Ok(-1),
                None => std::thread::sleep(Duration::from_millis(30)),
            }
        }
    })
}
pub fn ouvrir(x: Lequel, d: &Dossier) -> Rendu<()> {
    lancer(x, d, if x == Melangeur { &["--ouvrir"] } else { &[] })
}
/// Celui de nos dossiers où la Corbeille peut s'ouvrir : notre explorateur y est.
fn avec_la_corbeille(d: Option<&Dossier>) -> Option<&Dossier> {
    d.filter(|d| Dossiers.exe(d).is_file())
}
/// La Corbeille, dans notre explorateur s'il est là et qu'il s'ouvre ; sinon celle de Windows.
pub fn ouvrir_la_corbeille(d: Option<&Dossier>) -> Rendu<()> {
    if avec_la_corbeille(d).is_some_and(|d| lancer(Dossiers, d, &["corbeille"]).is_ok()) {
        return Ok(());
    }
    effet("ouvrir la Corbeille de Windows", || systeme::ouvrir("shell:RecycleBinFolder", ""))
}
/// Comme il était avant une mise à jour : rien ne s'affiche en plus.
pub fn relancer(x: Lequel, d: &Dossier) -> Rendu<()> {
    lancer(x, d, &[])
}
fn lancer(x: Lequel, d: &Dossier, args: &[&str]) -> Rendu<()> {
    let exe = x.exe(d);
    if !exe.is_file() {
        return Err(tf("%1 n'est pas là. Un antivirus l'a peut-être retiré : mets Opti Monor à jour, ou reprends-le sur sa page.", &[&format!("{}.exe", x.nom())]));
    }
    effet(&format!("ouvrir {}", x.nom()), || std::process::Command::new(&exe).args(args).current_dir(exe.parent().unwrap_or(&d.0)).spawn().map(drop))
}
/// Elle est vraiment à la place de celle de Windows.
pub fn barre_tient(d: &Dossier) -> bool {
    Barre.exe(d).is_file() && dire(Barre, d, &["--etat"]) == Ok(2)
}
/// La barre rend d'abord celle de Windows. Vrai : il était ouvert.
pub fn fermer(x: Lequel, d: &Dossier) -> Rendu<bool> {
    if x.ouverts(d).is_empty() {
        return Ok(false);
    }
    // Une barre figée ne se ferme pas : « --rendre » l'arrête et remet celle de Windows.
    if dire(x, d, &["--quitter"])? == 0 || (x == Barre && dire(x, d, &["--rendre"])? == 0 && x.ouverts(d).is_empty()) { Ok(true) } else { Err(tf("%1 ne s'est pas fermé.", &[&format!("{}.exe", x.nom())])) }
}
/// Le plateau de notre barre (Rust/barre) : là tant qu'elle tient la place de celle de Windows.
fn tenue() -> bool {
    use windows::core::w;
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetPropW};
    let mut f = None;
    // Dix au plus : une fenêtre fermée pendant la lecture ferait repartir du début.
    for _ in 0..10 {
        let Ok(x) = (unsafe { FindWindowExW(None, f, w!("Shell_TrayWnd"), None) }) else { return false };
        if !unsafe { GetPropW(x, w!("OptiMonor.Plateau")) }.is_invalid() {
            return true;
        }
        f = Some(x);
    }
    false
}
/// Les barres de Windows vidées que personne ne tient : ni notre barre, ni les logos (leur liste est dans barres.txt).
fn delaissees(d: &Dossier) -> Vec<isize> {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::Graphics::Gdi::{GetWindowRgnBox, NULLREGION};
    if tenue() {
        return vec![];
    }
    let notees = std::fs::read_to_string(d.donnee("barres.txt")).unwrap_or_default();
    let vide = |f: isize| unsafe { GetWindowRgnBox(HWND(f as _), &mut RECT::default()) } == NULLREGION;
    crate::diagnostic::barres().iter().map(|b| b.fen).filter(|f| vide(*f) && !notees.lines().any(|l| l.trim() == f.to_string())).collect()
}
/// La découpe que l'Explorateur donne lui-même à sa barre : tout le tour de sa fenêtre.
fn remise(f: windows::Win32::Foundation::HWND) -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
    use windows::Win32::UI::WindowsAndMessaging::GetWindowRect;
    let mut r = RECT::default();
    unsafe { GetWindowRect(f, &mut r).is_ok() && SetWindowRgn(f, Some(CreateRectRgn(0, 0, r.right - r.left, r.bottom - r.top)), true) != 0 }
}
/// À l'ouverture : tous les programmes de notre barre ont pu être arrêtés d'un coup (un antivirus, le Gestionnaire des tâches), et celle de Windows rester cachée.
/// Vrai : elle vient d'être remise.
pub fn secourir(d: &Dossier) -> bool {
    use windows::Win32::Foundation::HWND;
    if !d.donnee("barre").is_dir() || delaissees(d).is_empty() {
        return false;
    }
    // Un échange normal est fini bien avant.
    std::thread::sleep(Duration::from_secs(4));
    let v = delaissees(d);
    if v.is_empty() {
        return false;
    }
    if Barre.exe(d).is_file() && dire(Barre, d, &["--rendre"]) == Ok(0) && delaissees(d).is_empty() {
        return true;
    }
    // Son programme n'est plus là, ou n'a pas pu.
    v.into_iter().fold(false, |fait, f| effet("remettre la barre de Windows", || Ok::<_, String>(remise(HWND(f as _)))) == Ok(true) || fait)
}
fn regler_demarrage(x: Lequel, d: &Dossier, oui: bool) -> Rendu<()> {
    if oui {
        pc::ecrire(DEMARRAGE, x.valeur(), &Reg::Texte(format!("\"{}\"", x.exe(d).display())))?;
    } else {
        pc::enlever(DEMARRAGE, x.valeur())?;
    }
    pc::enlever(AUTORISE, x.valeur())
}

// ------------------------------------------------- La place du Gestionnaire de Windows ------

/// À qui elle est (Rust/taches, `remplacer.rs`). Lu ici, sans ouvrir notre programme : un antivirus l'a peut-être retiré.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Place {
    #[default]
    Windows,
    Nous,
    /// À nous, avec la version d'avant une mise à jour.
    Ancienne,
    /// À nous, mais Opti Monor n'est plus là où ce gestionnaire le cherche.
    Deplacee,
    /// À nous, mais un des deux fichiers manque.
    Abimee,
    /// Un autre programme : son nom.
    Autre(String),
    /// Un autre programme, effacé depuis.
    Perdue(String),
}
impl Place {
    fn a_nous(&self) -> bool {
        matches!(self, Place::Nous | Place::Ancienne | Place::Deplacee | Place::Abimee)
    }
}
const GESTIONNAIRE: &str = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Image File Execution Options\\taskmgr.exe";
const RELAIS: &str = "Taches-relais.exe";
/// Le programme que Windows appelle, d'après son réglage.
fn appele(reglage: &str) -> Option<PathBuf> {
    let v = reglage.trim();
    let p = match v.strip_prefix('"').and_then(|r| r.split_once('"')) {
        Some((p, _)) => p,
        None => &v[..v.to_ascii_lowercase().find(".exe").map_or(v.len(), |i| i + 4)],
    };
    Some(PathBuf::from(p)).filter(|_| !p.is_empty())
}
fn est_le_relais(p: &Path) -> bool {
    p.is_absolute() && p.display().to_string().to_lowercase().ends_with("\\opti monor\\gestionnaire\\taches-relais.exe")
}
fn relais_en_place() -> Option<PathBuf> {
    appele(&pc::lire_texte(GESTIONNAIRE, "Debugger")).filter(|p| est_le_relais(p))
}
/// Sa copie dans Program Files, tant qu'elle tient la place.
fn copie() -> Option<PathBuf> {
    relais_en_place().map(|r| r.with_file_name("Taches.exe"))
}
/// `version` : celle écrite dans un programme.
fn juger(reglage: &str, lanceur: &Path, version: &dyn Fn(&Path) -> Option<[u32; 4]>) -> Place {
    let Some(p) = appele(reglage) else { return Place::Windows };
    if !est_le_relais(&p) {
        let nom = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy().into_owned();
        // Un nom sans dossier est cherché par Windows : dans le doute, il est là.
        return if !p.is_absolute() || p.is_file() { Place::Autre(nom) } else { Place::Perdue(nom) };
    }
    let noms = [RELAIS, "Taches.exe"];
    if !noms.iter().all(|n| p.with_file_name(n).is_file()) {
        return Place::Abimee;
    }
    // Opti Monor déplacé : il ne retrouve plus ses réglages, le remettre lui redit où il est.
    let perdu = reglage.split_once("--chez \"").and_then(|x| x.1.split_once('"')).is_some_and(|x| !Path::new(x.0).join("Taches.exe").is_file());
    // Sans ceux d'ici, rien à copier : rien à proposer.
    if !noms.iter().all(|n| lanceur.join(n).is_file()) {
        return Place::Nous;
    }
    // De vraies versions : au moins un plus récent ici, et aucun plus ancien.
    let paires: Vec<_> = noms.iter().map(|n| (version(&lanceur.join(n)), version(&p.with_file_name(n)))).collect();
    let recent = paires.iter().all(|(a, c)| a.is_some() && a >= c) && paires.iter().any(|(a, c)| a > c);
    match (recent, perdu) {
        (true, _) => Place::Ancienne,
        (false, true) => Place::Deplacee,
        (false, false) => Place::Nous,
    }
}
fn place(d: &Dossier) -> Place {
    #[cfg(feature = "scenario")]
    if let Ok(s) = std::env::var("OPTI_ESSAI_PLACE") {
        return match s.as_str() {
            "nous" => Place::Nous,
            "ancienne" => Place::Ancienne,
            "deplacee" => Place::Deplacee,
            "abimee" => Place::Abimee,
            "autre" => Place::Autre("procexp64.exe".into()),
            "perdue" => Place::Perdue("procexp64.exe".into()),
            _ => Place::Windows,
        };
    }
    juger(&pc::lire_texte(GESTIONNAIRE, "Debugger"), &d.0.join("Application\\Lanceur"), &systeme::version_fichier)
}
/// `--installer` ou `--retirer`, avec les droits. La question de Windows vient de cette fenêtre-ci : posée par un programme sans fenêtre, elle resterait cachée dans la barre des tâches.
fn avec_les_droits(d: &Dossier, quoi: &str) -> Rendu<i32> {
    let (exe, chez) = (Taches.outil(d), d.0.join("Application\\Lanceur").display().to_string());
    if !exe.is_file() && !pc::a_blanc() {
        return Err(tf("%1 n'est pas là. Un antivirus l'a peut-être retiré : mets Opti Monor à jour, ou reprends-le sur sa page.", &[&"Taches.exe"]));
    }
    effet(&format!("Taches {quoi}"), || crate::admin::elever_et_attendre(&exe, &format!("{quoi} --chez {}", pc::citer(&chez))))
}
fn refuse(e: String) -> String {
    if crate::admin::refuse(&e) { t("Tu n'as pas donné ton accord à Windows : rien n'a changé.") } else { e }
}
/// Les droits d'administrateur donnés à ce seul programme : Windows ne demanderait alors rien avant de copier.
fn eleve_a_part() -> bool {
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Security::*;
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    let (mut j, mut sorte, mut n) = (HANDLE::default(), TOKEN_ELEVATION_TYPE::default(), 0);
    unsafe {
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).is_err() {
            return false;
        }
        let lu = GetTokenInformation(j, TokenElevationType, Some(&mut sorte as *mut _ as _), size_of::<TOKEN_ELEVATION_TYPE>() as u32, &mut n).is_ok();
        let _ = CloseHandle(j);
        lu && sorte == TokenElevationTypeFull
    }
}
pub fn prendre_la_place(d: &Dossier) -> Rendu<()> {
    if eleve_a_part() && !pc::a_blanc() {
        return Err(t("Opti Monor a les droits d'administrateur : Windows ne te demanderait rien. Rouvre-le sans eux, puis recommence."));
    }
    let e = match avec_les_droits(d, "--installer").map_err(refuse)? {
        0 => return Ok(()),
        10 => "Un autre programme a déjà la place du Gestionnaire de Windows : rien n'a changé.",
        13 => "Le programme copié ne s'ouvre pas, sans doute à cause d'un antivirus : rien n'a changé.",
        _ => "Celui de Windows n'a pas été remplacé.",
    };
    Err(t(e))
}
/// Là où `--installer` range nos deux programmes.
fn rangement() -> Option<PathBuf> {
    use windows::Win32::UI::Shell::{FOLDERID_ProgramFiles, SHGetKnownFolderPath, KF_FLAG_DEFAULT};
    unsafe {
        let p = SHGetKnownFolderPath(&FOLDERID_ProgramFiles, KF_FLAG_DEFAULT, None).ok()?;
        let s = p.to_string();
        windows::Win32::System::Com::CoTaskMemFree(Some(p.0 as _));
        Some(PathBuf::from(s.ok()?).join("Opti Monor").join("Gestionnaire"))
    }
}
/// Ce que le remplacement a posé est encore là, même si un autre programme a pris la place depuis.
fn reste_de_nous_dans(cle: &str, rangement: Option<&Path>) -> bool {
    ["OptiMonorAvant", "OptiMonorCle"].iter().any(|n| pc::lire(cle, n).is_some()) || rangement.is_some_and(|d| [RELAIS, "Taches.exe"].iter().any(|n| d.join(n).is_file()))
}
fn reste_de_nous() -> bool {
    reste_de_nous_dans(GESTIONNAIRE, rangement().as_deref())
}
/// La place est à nous, ou il reste de quoi à enlever.
pub fn a_la_place_du_gestionnaire_ou_ses_restes(d: &Dossier) -> bool {
    place(d).a_nous() || reste_de_nous()
}
/// Rend la place et enlève ce que nous avions posé. La valeur d'un autre programme ne bouge pas.
pub fn rendre_le_gestionnaire(d: &Dossier) -> Rendu<()> {
    if !a_la_place_du_gestionnaire_ou_ses_restes(d) {
        return Ok(());
    }
    // D'abord fermé : ouvert, il garderait son fichier de Program Files, et son dossier, jusqu'au prochain démarrage.
    if !Taches.ouverts(d).is_empty() {
        let _ = dire(Taches, d, &["--quitter"]);
    }
    match avec_les_droits(d, "--retirer") {
        Err(e) if crate::admin::refuse(&e) => return Err(refuse(e)),
        Ok(0) => {}
        // Nos deux programmes ont disparu, ou un antivirus les empêche de s'ouvrir : sans eux, le raccourci n'ouvre plus rien. Opti Monor s'en charge.
        _ => drop(crate::admin::demander("rendre-gestionnaire", Value::Null, d, &mut |_| {}).map_err(refuse)?),
    }
    if place(d).a_nous() && !pc::a_blanc() {
        return Err(t("Celui de Windows n'a pas pu revenir."));
    }
    Ok(())
}
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("rendre-gestionnaire", |_, _, _| effacer_le_reglage(GESTIONNAIRE, rangement()))];
/// Avec les droits, et sans notre gestionnaire : efface le réglage s'il est à nous, puis nos notes et ce qui reste de nos deux fichiers.
fn effacer_le_reglage(cle: &str, rangement: Option<PathBuf>) -> Rendu<Value> {
    let relais = appele(&pc::lire_texte(cle, "Debugger")).filter(|p| est_le_relais(p));
    if relais.is_none() && !reste_de_nous_dans(cle, rangement.as_deref()) {
        return Ok(Value::Null);
    }
    if relais.is_some() {
        // Celui qui avait la place avant nous la reprend, s'il est encore là.
        let avant = pc::lire_texte(cle, "OptiMonorAvant");
        match appele(&avant).filter(|p| !p.is_absolute() || p.is_file()) {
            Some(_) => pc::ecrire(cle, "Debugger", &Reg::Texte(avant))?,
            None => pc::enlever(cle, "Debugger")?,
        }
    }
    // La clé n'existait pas avant nous : elle s'en va si elle est vide.
    let neuve = pc::lire_nombre(cle, "OptiMonorCle") == Some(1);
    for n in ["OptiMonorAvant", "OptiMonorCle"] {
        pc::enlever(cle, n)?;
    }
    if neuve && pc::noms(cle).is_empty() && pc::cles(cle).is_empty() {
        let _ = pc::enlever_cle(cle);
    }
    for d in relais.and_then(|r| r.parent().map(Path::to_path_buf)).into_iter().chain(rangement) {
        for n in [RELAIS, "Taches.exe"] {
            if d.join(n).is_file() {
                let _ = effet(&format!("effacer {n}"), || std::fs::remove_file(d.join(n)));
            }
        }
        // Seulement s'ils sont vides : le sien, puis « Opti Monor ».
        for v in [Some(d.as_path()), d.parent()].into_iter().flatten() {
            let _ = effet("effacer le dossier vide", || std::fs::remove_dir(v));
        }
    }
    Ok(Value::Null)
}

// ------------------------------------------------- Pour « Retirer Opti Monor » ------

const CLASSES: &str = "HKCU:\\Software\\Classes";
const VERBE: &str = "OptiMonorDossiers";
/// Windows + E et « Ce PC » (Rust/explorateur, `defaut.rs`).
const OBJETS: [&str; 2] = ["CLSID\\{52205fd8-5dfb-447d-801a-d0b52f2e83e1}", "CLSID\\{20D04FE0-3AEA-1069-A2D8-08002B30309D}"];
fn mene_au_relais(verbe: &str) -> bool {
    pc::lire_texte(&format!("{verbe}\\command"), "").to_lowercase().contains("dossiers-relais.exe")
}
fn objet_a_nous(base: &str, o: &str) -> bool {
    [VERBE, "opennewwindow"].iter().any(|v| mene_au_relais(&format!("{base}\\{o}\\shell\\{v}")))
}
/// Les dossiers de Windows s'ouvrent avec notre explorateur, ou au moins Windows + E : un autre programme a pu prendre le reste.
fn ouvre_les_dossiers() -> bool {
    ouvre_dans(CLASSES)
}
fn ouvre_dans(base: &str) -> bool {
    ["Directory", "Drive"].iter().any(|k| pc::lire_texte(&format!("{base}\\{k}\\shell"), "") == VERBE || mene_au_relais(&format!("{base}\\{k}\\shell\\open"))) || OBJETS.iter().any(|o| objet_a_nous(base, o))
}
fn rendre_les_dossiers(d: &Dossier) -> Rendu<()> {
    if !ouvre_les_dossiers() {
        return Ok(());
    }
    if !Dossiers.exe(d).is_file() && !pc::a_blanc() {
        // Retiré par un antivirus : lui seul savait le faire, et plus aucun dossier ne s'ouvrirait une fois Opti Monor parti.
        return rendre_dans(CLASSES);
    }
    // 2 : un autre programme les ouvre, son réglage reste.
    if [0, 2].contains(&dire(Dossiers, d, &["--rendre-dossiers"])?) { Ok(()) } else { Err(t("Windows n'a pas répondu.")) }
}
/// La même chose que `retirer` dans `defaut.rs`.
fn rendre_dans(base: &str) -> Rendu<()> {
    for o in OBJETS.iter().filter(|o| objet_a_nous(base, o)) {
        pc::enlever_cle(&format!("{base}\\{o}"))?;
    }
    let absentes = pc::lire_texte(&format!("{base}\\Directory\\shell\\{VERBE}"), "Absentes");
    // `Directory`, où sont les notes, en dernier.
    for k in ["Drive", "Directory"].map(|k| format!("{base}\\{k}\\shell")) {
        if pc::lire_texte(&k, "") == VERBE {
            match pc::lire(&format!("{k}\\{VERBE}"), "Avant") {
                Some(avant) => pc::ecrire(&k, "", &avant)?,
                None => pc::enlever(&k, "")?,
            }
        }
        if mene_au_relais(&format!("{k}\\open")) {
            pc::enlever_cle(&format!("{k}\\open"))?;
        }
        pc::enlever_cle(&format!("{k}\\{VERBE}"))?;
    }
    // Ce que nous avions créé, si rien ne s'y est ajouté.
    for k in absentes.split(';').rev().filter(|c| !c.is_empty()).map(|c| format!("{base}\\{c}")) {
        if pc::noms(&k).is_empty() && pc::cles(&k).is_empty() {
            let _ = pc::enlever_cle(&k);
        }
    }
    Ok(())
}
/// Ce que nos programmes ont pu ranger dans le dossier de la personne quand Opti Monor n'était plus à sa place.
fn effacer_le_repli() {
    let Some(l) = std::env::var_os("LOCALAPPDATA").map(|p| PathBuf::from(p).join("Opti Monor")) else { return };
    let _ = effet("effacer les réglages de repli", || {
        let _ = std::fs::remove_file(l.join("taches\\taches.ini"));
        // Seulement s'ils sont vides.
        let _ = std::fs::remove_dir(l.join("taches"));
        let _ = std::fs::remove_dir(&l);
        Ok::<_, String>(())
    });
}
/// Ceux qui sont ouverts, qui partent avec Windows ou qui ouvrent les dossiers.
pub fn restes(d: &Dossier) -> Vec<String> {
    let session = ouverture::reste(&mut Vrai::nouveau(d)).then(|| t("ouverture de Windows sans l'Explorateur"));
    session.into_iter().chain(TOUS.into_iter().filter(|x| !x.ouverts(d).is_empty() || (*x == Taches && a_la_place_du_gestionnaire_ou_ses_restes(d)) || part_avec_windows(*x, d) || crate::liens::a_son_lien(&x.exe(d)) || (*x == Dossiers && ouvre_les_dossiers())).map(Lequel::titre)).collect()
}
/// Windows s'ouvre de nouveau avec l'Explorateur, et plus rien ne le changera. `Err` : le dossier ne doit pas être supprimé.
pub fn rendre_l_ouverture(d: &Dossier) -> Rendu<()> {
    let _seul = ouverture::seul();
    if !pc::a_blanc() {
        // Une mise à jour voulait le rallumer.
        crate::remplacer::noter_depart(d, None)?;
    }
    ouverture::rendre(&mut Vrai::nouveau(d))
}
/// Relu dans Windows.
pub fn tient_la_session(d: &Dossier) -> bool {
    ouverture::tient_la_session(&Vrai::nouveau(d))
}
pub fn retirer(d: &Dossier) -> Rendu<()> {
    // Avant de fermer la barre : sans le dossier, Windows chercherait un programme qui n'est plus là.
    rendre_l_ouverture(d)?;
    // Le dossier va partir : Ctrl + Maj + Échap doit déjà ouvrir celui de Windows.
    rendre_le_gestionnaire(d)?;
    // D'abord : sans lui, plus aucun dossier ne s'ouvrirait.
    let mut r = rendre_les_dossiers(d);
    // Un qui rate n'empêche pas les autres : le premier souci est dit à la fin.
    for x in TOUS {
        let mut ferme = fermer(x, d).map(drop);
        if x == Barre && ferme.is_ok() {
            ferme = ouverture::oublier(&mut Vrai::nouveau(d));
        }
        r = r.and(ferme).and(crate::liens::regler_le_sien(&x.exe(d), "", false).map(drop)).and(if part_avec_windows(x, d) { regler_demarrage(x, d, false) } else { Ok(()) });
    }
    effacer_le_repli();
    r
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
    /// Une seule fois, au lancement d'Opti Monor.
    pub fn demarrer(&self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        let x = self.lequel;
        c.faire(&x.a_lui("compagnon-secouru"), move || {
            if a_perdu_le_sien(&pc::lire_texte(DEMARRAGE, x.valeur()), x.nom()) {
                vers_ici(x, &d);
            }
            match x {
            // Opti Monor déplacé ou mis à jour, ou le relais effacé : l'explorateur remet lui-même son réglage en ordre.
            Dossiers => {
                if ouvre_les_dossiers() && x.exe(&d).is_file() {
                    let _ = dire(x, &d, &["--par-defaut", "etat"]);
                }
                false
            }
            Barre => {
                ramener(&d);
                secourir(&d)
            }
            // Seulement le dire : le remettre demande l'accord de la personne.
            Taches => matches!(place(&d), Place::Abimee),
            Musique | Melangeur => false,
            }
        });
    }
    pub fn lire(&self, c: &mut Ctx) {
        let (Some(d), x) = (c.dossier(), self.lequel) else { return };
        c.faire(&x.a_lui("compagnon-lu"), move || lire(x, &d));
    }
    /// Rien tant qu'il n'est pas livré avec cette version, ou pas encore lu.
    pub fn partie(&self) -> Option<Partie> {
        // Retiré par un antivirus alors qu'il tient la place de celui de Windows, ou qu'il ouvre les dossiers : il faut pouvoir la rendre.
        let v = self.vue.as_ref().filter(|v| v.present || v.place.a_nous() || (self.lequel == Dossiers && v.remplace))?;
        let a = |quoi: &str, v: Value| Action::faire(ICI, &self.lequel.a_lui(quoi), v);
        let etat = match (v.ouvert, v.memoire) {
            (false, _) => String::new(),
            (_, 0) => t("Ouvert."),
            (_, m) => tf("Ouvert : %1 de mémoire en ce moment.", &[&pc::taille(m)]),
        };
        let boutons = |l: Ligne| {
            let l = if etat.is_empty() { l } else { l.note(etat.clone(), Ton::Discret) };
            let l = if v.ouvert { l.bouton(B::simple(t("Fermer"), a("compagnon-fermer", Value::Null))) } else { l };
            l.bouton(B::simple(t("Ouvrir"), a("compagnon-ouvrir", Value::Null)).si(v.present))
        };
        let demarrage = Ligne::nouvelle(t("Ouvrir avec Windows"), t("À chaque démarrage du PC.")).bascule(v.demarrage, a("compagnon-demarrage", (!v.demarrage).into()));
        let menu = Ligne::nouvelle(t("L'installer dans le menu Démarrer"), t("Avec son icône à lui : il s'ouvre sans passer par Opti Monor.")).mots("installer raccourci install").bascule(v.menu, a("compagnon-menu", (!v.menu).into()));
        Some(match self.lequel {
            Musique => Partie::lignes(self.lequel.titre(), vec![
                boutons(Ligne::nouvelle(t("Le lecteur"), t("Écoute les musiques de ton PC, sans compte : thèmes, paroles, notes, égaliseur, mode cinéma. Spotify n'y est pas pour le moment."))).mots("musique lecteur"),
                menu,
            ]),
            Dossiers => Partie::lignes(self.lequel.titre(), vec![
                boutons(Ligne::nouvelle(t("L'explorateur de fichiers"), t("Des onglets, la recherche, la taille des disques et un clic droit qui va à l'essentiel."))).mots("explorateur fichiers dossiers explorer files folders"),
                Ligne::nouvelle(t("Ouvrir mes dossiers avec lui"), t("Un double-clic sur un dossier, Windows + E et « Ce PC » s'ouvrent dans l'explorateur d'Opti Monor."))
                    .bascule(v.remplace, if v.remplace { a("compagnon-remplacer", false.into()) } else { a("voir-compagnon", Value::Null) }),
                menu,
            ]),
            Taches => Partie::lignes(self.lequel.titre(), vec![
                boutons(Ligne::nouvelle(t("Le gestionnaire des tâches"), t("Ce qui occupe ton PC, ce qui part avec Windows, et de quoi arrêter un programme figé."))).mots("processus task manager processes ram cpu"),
                self.raccourci(v),
                menu,
            ].into_iter().take(if v.present { 3 } else { 2 }).collect()),
            Melangeur => Partie::lignes(self.lequel.titre(), vec![
                boutons(Ligne::nouvelle(t("Le mélangeur"), t("Le volume de chaque programme, à côté de l'horloge. Chacun peut avoir sa sortie et son micro."))).mots("son volume micro audio sound mixer casque"),
                demarrage,
                menu,
            ]),
            Barre => Partie::lignes(self.lequel.titre(), vec![
                boutons(Ligne::nouvelle(t("Essayer la barre"), t("Une barre flottante en verre clair, posée à côté de celle de Windows : programmes, recherche, musique, batteries. Un clic droit dessus la règle."))).mots("taskbar barre remplacer"),
                Ligne::nouvelle(t("Remplacer celle de Windows"), t("Celle d'Opti Monor prend sa place. Celle de Windows revient dès que tu coupes cette ligne, ou si la nôtre s'arrête."))
                    // Fermée, elle ne remplace plus rien, même si elle le refera à sa prochaine ouverture.
                    .bascule(v.remplace && v.ouvert, if v.remplace && v.ouvert { a("compagnon-remplacer", false.into()) } else { a("voir-compagnon", Value::Null) }),
                demarrage,
                menu,
            ]),
        })
    }
    /// Qui s'ouvre avec Ctrl + Maj + Échap, et de quoi en changer. Chaque bouton passe par la question de Windows : pas un interrupteur.
    fn raccourci(&self, v: &Vue) -> Ligne {
        let a = |quoi: &str, v: Value| Action::faire(ICI, &self.lequel.a_lui(quoi), v);
        let (texte, ton, prendre) = match &v.place {
            Place::Windows => (t("En ce moment, celui de Windows s'ouvre."), Ton::Discret, Some(("Remplacer celui de Windows", "voir-compagnon"))),
            Place::Nous => (t("En ce moment, celui d'Opti Monor s'ouvre."), Ton::Bien, None),
            Place::Ancienne => (t("Celui d'Opti Monor s'ouvre. Il marche, mais une version plus récente est prête."), Ton::Discret, Some(("Le mettre à jour", "compagnon-remplacer"))),
            Place::Deplacee => (t("Celui d'Opti Monor s'ouvre. Opti Monor a changé de place : remets-le en place pour qu'il retrouve tes réglages."), Ton::Discret, Some(("Le remettre en place", "compagnon-remplacer"))),
            Place::Abimee if !v.present => (t("Les fichiers de celui d'Opti Monor ont disparu, sans doute à cause d'un antivirus. Rends celui de Windows, ou mets Opti Monor à jour."), Ton::Alerte, None),
            Place::Abimee => (t("Un fichier de celui d'Opti Monor a disparu, sans doute à cause d'un antivirus. Remets-le en place, ou rends celui de Windows."), Ton::Alerte, Some(("Le remettre en place", "compagnon-remplacer"))),
            Place::Autre(p) => (tf("Un autre programme a déjà cette place : %1. Opti Monor n'y touche pas.", &[p]), Ton::Discret, None),
            Place::Perdue(p) => (tf("Un programme qui n'est plus là tient encore cette place : %1. Le raccourci n'ouvre plus rien.", &[p]), Ton::Alerte, Some(("Remplacer celui de Windows", "voir-compagnon"))),
        };
        let l = Ligne::nouvelle(t("Ctrl + Maj + Échap"), texte).ton(ton).mots("raccourci remplacer gestionnaire windows ctrl shift esc replace task manager");
        let l = if v.place.a_nous() { l.bouton(B::simple(t("Rendre celui de Windows"), a("compagnon-remplacer", false.into()))) } else { l };
        match prendre.filter(|_| v.present) {
            Some((nom, quoi)) => l.bouton(B::simple(t(nom), a(quoi, true.into()))),
            None => l,
        }
    }
    /// Vrai : c'était pour lui.
    pub fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) -> bool {
        let fin = self.lequel.a_lui("");
        let Some(quoi) = quoi.strip_suffix(&fin) else { return false };
        if !["voir-compagnon", "compagnon-ouvrir", "compagnon-fermer", "compagnon-demarrage", "compagnon-menu", "compagnon-remplacer"].contains(&quoi) {
            return false;
        }
        let (Some(d), x, oui) = (c.dossier(), self.lequel, crate::donnees::vrai(v)) else { return true };
        match quoi {
            "voir-compagnon" => c.fiche(match x {
                Dossiers => Self::avant_d_ouvrir_les_dossiers(),
                Taches => Self::avant_de_prendre_la_place(),
                _ => Self::avant_de_remplacer(),
            }),
            "compagnon-ouvrir" => c.faire(&x.a_lui("compagnon-fait"), move || {
                let r = ouvrir(x, &d).map(|_| String::new());
                std::thread::sleep(Duration::from_millis(if pc::a_blanc() { 0 } else { 900 }));
                r
            }),
            "compagnon-fermer" => c.faire(&x.a_lui("compagnon-fait"), move || fermer(x, &d).map(|_| String::new())),
            "compagnon-demarrage" => c.faire(&x.a_lui("compagnon-fait"), move || regler_demarrage(x, &d, oui).map(|_| t(if oui { "Il s'ouvrira au prochain démarrage de Windows." } else { "Il ne s'ouvrira plus avec Windows." }))),
            "compagnon-menu" => c.faire(&x.a_lui("compagnon-fait"), move || {
                crate::liens::regler_le_sien(&x.exe(&d), &x.enseigne(), oui)?;
                Ok::<_, String>(tf(if oui { "« %1 » est dans le menu Démarrer." } else { "« %1 » n'est plus dans le menu Démarrer." }, &[&x.enseigne()]))
            }),
            _ if x == Taches => {
                c.fermer_fiche();
                c.faire(&x.a_lui("compagnon-fait"), move || {
                    if oui { prendre_la_place(&d)? } else { rendre_le_gestionnaire(&d)? };
                    Ok::<_, String>(t(if oui { "Ctrl + Maj + Échap ouvre maintenant celui d'Opti Monor." } else { "Ctrl + Maj + Échap ouvre de nouveau celui de Windows." }))
                });
            }
            _ if x == Dossiers => {
                c.fermer_fiche();
                let disparu = !oui && !x.exe(&d).is_file();
                c.faire(&x.a_lui("compagnon-fait"), move || match (if disparu { rendre_les_dossiers(&d).map(|()| 0)? } else { dire(x, &d, &["--par-defaut", if oui { "oui" } else { "non" }])? }, oui) {
                    (0, true) => Ok(t("Tes dossiers s'ouvrent maintenant avec l'explorateur d'Opti Monor.")),
                    (0, false) => Ok(t("Tes dossiers s'ouvrent de nouveau avec Windows.")),
                    (2, _) => Err(t("Un autre programme ouvre déjà tes dossiers : rien n'a changé.")),
                    _ => Err(t("Tes dossiers n'ont pas changé de programme.")),
                });
            }
            _ => {
                c.fermer_fiche();
                c.faire(&x.a_lui("compagnon-fait"), move || {
                    let fait = dire(x, &d, &["--remplacer", if oui { "oui" } else { "non" }])? == 0;
                    // 2 : elle est vraiment à la place de celle de Windows. Elle met un instant à s'ouvrir.
                    let fin = Instant::now() + Duration::from_secs(8);
                    while fait && oui && !pc::a_blanc() && dire(x, &d, &["--etat"])? != 2 {
                        if Instant::now() > fin {
                            let _ = dire(x, &d, &["--rendre"]);
                            return Err(t("La barre d'Opti Monor n'a pas pris la place : celle de Windows est revenue."));
                        }
                        std::thread::sleep(Duration::from_millis(300));
                    }
                    if !fait {
                        return Err(t("Windows n'a pas répondu."));
                    }
                    Ok(t(if oui { "La barre d'Opti Monor prend la place de celle de Windows." } else { "La barre de Windows est revenue." }))
                });
            }
        }
        true
    }
    fn avant_d_ouvrir_les_dossiers() -> Fiche {
        let l = |a: &str, b: &str| Ligne::nouvelle(t(a), t(b));
        Fiche {
            titre: t("Ouvrir tes dossiers avec l'explorateur d'Opti Monor ?"),
            texte: t("Celui de Windows reste sur ton PC. Il garde l'icône de la Corbeille, le Panneau de configuration et les fenêtres « Ouvrir » et « Enregistrer sous »."),
            blocs: vec![Bloc::Lignes(vec![
                l("Pour revenir en arrière", "Coupe cette ligne, ou ouvre « Rendre les dossiers à Windows », dans Documents, Opti Monor."),
                l("S'il plante ou disparaît", "Tes dossiers s'ouvrent quand même avec Windows. Une limite : si un antivirus efface le petit fichier Dossiers-relais.exe, un double-clic sur un dossier donne une erreur, jusqu'à ce que tu ouvres Opti Monor."),
            ])],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Les ouvrir avec lui"), true, Action::faire(ICI, &Dossiers.a_lui("compagnon-remplacer"), true))],
            ..Default::default()
        }
    }
    fn avant_de_prendre_la_place() -> Fiche {
        let l = |a: &str, b: &str| Ligne::nouvelle(t(a), t(b));
        Fiche {
            titre: t("Remplacer le Gestionnaire des tâches de Windows ?"),
            texte: t("Ctrl + Maj + Échap, et tout ce qui ouvre le Gestionnaire de Windows, ouvrira celui d'Opti Monor. Celui de Windows reste sur ton PC, sans être modifié."),
            blocs: vec![Bloc::Lignes(vec![
                l("Windows va te demander ton accord", "Pour « Taches.exe », avec « Éditeur inconnu » : Opti Monor n'est pas signé. Il copie deux petits fichiers dans Program Files. Si tu réponds « Non », rien ne change."),
                l("Pour revenir en arrière", "Reviens ici et clique sur « Rendre celui de Windows ». Windows te demandera ton accord une deuxième fois."),
                l("S'il plante ou ne s'ouvre pas", "Celui de Windows s'ouvre à sa place. Une limite : si un antivirus efface le petit fichier Taches-relais.exe, le raccourci n'ouvre plus rien, jusqu'à ce que tu reviennes ici."),
            ])],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Remplacer"), true, Action::faire(ICI, &Taches.a_lui("compagnon-remplacer"), true))],
            ..Default::default()
        }
    }
    fn avant_de_remplacer() -> Fiche {
        let l = |a: &str, b: &str| Ligne::nouvelle(t(a), t(b));
        Fiche {
            titre: t("Remplacer la barre de Windows ?"),
            texte: t("C'est un essai. L'Explorateur de Windows se ferme et rend sa mémoire. Tes programmes ouverts et tes fichiers ne bougent pas."),
            blocs: vec![Bloc::Lignes(vec![
                l("Pour revenir en arrière", "Coupe cette ligne, ou clic droit sur la barre, puis « Fermer la barre ». Si elle s'arrête toute seule, celle de Windows revient."),
                l("Ce qui change", "Notre barre montre elle-même les notifications et fait tourner ton diaporama. Ouvrir les Paramètres ou une application du Store fait revenir l'Explorateur, le temps de s'en servir."),
                l("Avec Wallpaper Engine, ou s'il te manque quelque chose", "Clic droit sur la barre, « Modifier la barre », « Plus de réglages », « Écrans », puis « Garder le bureau de Windows ». Sa mémoire n'est alors pas rendue."),
                l("Si plus rien ne répond", "Ctrl + Alt + Maj + B rend la barre de Windows tout de suite. Sinon : Ctrl + Maj + Échap, clic droit sur « Explorateur Windows », puis « Redémarrer »."),
            ])],
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Remplacer"), true, Action::faire(ICI, &Barre.a_lui("compagnon-remplacer"), true))],
            ..Default::default()
        }
    }
    /// Vrai : c'était pour lui.
    pub fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) -> Option<Resultat> {
        let fin = self.lequel.a_lui("");
        let Some(quoi) = quoi.strip_suffix(&fin) else { return Some(r) };
        match quoi {
            "compagnon-secouru" => {
                if prendre::<bool>(r) == Some(true) {
                    c.dire(t(if self.lequel == Taches { "Le Gestionnaire des tâches d'Opti Monor a perdu un fichier : Ctrl + Maj + Échap peut ne plus rien ouvrir. Va dans « Nos programmes »." } else { "La barre de Windows était restée cachée : elle est remise." }));
                }
            }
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
        let v = Vue { present: true, ouvert: true, memoire: 9 << 20, ..Default::default() };
        let dit = |lequel, vue: &Vue| format!("{:?}", Ici { lequel, vue: Some(vue.clone()) }.partie());
        assert!(dit(Musique, &v).contains("Ouvert : 9") && !dit(Musique, &v).contains("voir-compagnon"));
        assert!(dit(Musique, &v).contains("compagnon-fermer") && !dit(Musique, &Vue { ouvert: false, ..v.clone() }).contains("compagnon-fermer"));
        assert!(dit(Dossiers, &v).contains("compagnon-ouvrir-Dossiers") && !dit(Dossiers, &v).contains("-Musique"), "chacun ses boutons");
        assert!(dit(Dossiers, &v).contains("voir-compagnon-Dossiers") && !dit(Dossiers, &Vue { remplace: true, ..v.clone() }).contains("voir-compagnon"), "allumer demande d'abord, couper non");
        assert!(dit(Barre, &v).contains("voir-compagnon"), "remplacer demande d'abord");
        assert!(!dit(Barre, &Vue { remplace: true, ..v.clone() }).contains("voir-compagnon"), "revenir en arrière ne demande rien");
        assert!(dit(Barre, &Vue { remplace: true, ouvert: false, ..v }).contains("voir-compagnon"), "fermée, la case n'est plus cochée");
    }
    /// Un autre programme a pris la place ensuite : sa valeur reste, nos notes et nos fichiers partent, et le dossier vide avec.
    #[test]
    fn nos_restes_partent_meme_apres_un_autre() {
        let cle = format!("HKCU:\\Software\\OptiMonorEssai-restes-{}", std::process::id());
        let b = std::env::temp_dir().join(format!("OptiMonorEssai-restes-{}", std::process::id()));
        let range = b.join("Opti Monor").join("Gestionnaire");
        std::fs::create_dir_all(&range).unwrap();
        [RELAIS, "Taches.exe"].iter().for_each(|n| std::fs::write(range.join(n), "x").unwrap());
        pc::ecrire(&cle, "Debugger", &Reg::Texte("C:\\autre\\procexp.exe".into())).unwrap();
        pc::ecrire(&cle, "OptiMonorAvant", &Reg::Texte("C:\\ancien.exe".into())).unwrap();
        assert!(reste_de_nous_dans(&cle, Some(&range)));
        effacer_le_reglage(&cle, Some(range.clone())).unwrap();
        assert_eq!((pc::lire_texte(&cle, "Debugger"), pc::lire(&cle, "OptiMonorAvant").is_none()), ("C:\\autre\\procexp.exe".into(), true));
        assert!(!b.join("Opti Monor").exists() && b.exists());
        assert!(!reste_de_nous_dans(&cle, Some(&range)));
        pc::enlever_cle(&cle).unwrap();
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn a_qui_est_la_place() {
        let b = std::env::temp_dir().join(format!("OptiMonorEssai-place-{}", std::process::id()));
        let (lanceur, range) = (b.join("Lanceur"), b.join("Opti Monor\\Gestionnaire"));
        for (f, x) in [(&lanceur, "2"), (&range, "2")] {
            std::fs::create_dir_all(f).unwrap();
            [RELAIS, "Taches.exe"].iter().for_each(|n| std::fs::write(f.join(n), x).unwrap());
        }
        let nous = format!("\"{}\" --chez \"{}\" --", range.join(RELAIS).display(), lanceur.display());
        // Dans ces faux programmes, le contenu est la version.
        let version = |f: &Path| std::fs::read_to_string(f).ok().and_then(|s| s.parse().ok()).map(|v| [v, 0, 0, 0]);
        let j = |v: &str| juger(v, &lanceur, &version);
        assert_eq!([j(""), j("  "), j(&nous), j(&nous.to_uppercase())], [Place::Windows, Place::Windows, Place::Nous, Place::Nous]);
        assert_eq!(j(&nous.replace("Lanceur", "Ancien")), Place::Deplacee, "Opti Monor déplacé : il faut lui redire où il est");
        std::fs::write(lanceur.join("Taches.exe"), "1").unwrap();
        assert_eq!(j(&nous), Place::Nous, "plus ancien que la copie : rien à proposer");
        assert_eq!(j(&nous.replace("Lanceur", "Ancien")), Place::Deplacee);
        std::fs::write(lanceur.join("Taches.exe"), "3").unwrap();
        assert_eq!(j(&nous), Place::Ancienne);
        std::fs::remove_file(lanceur.join(RELAIS)).unwrap();
        assert_eq!(j(&nous), Place::Nous, "rien de plus récent à proposer");
        std::fs::remove_file(range.join("Taches.exe")).unwrap();
        assert_eq!(j(&nous), Place::Abimee);
        std::fs::write(b.join("procexp.exe"), "").unwrap();
        assert_eq!(j(&format!("{} /e", b.join("procexp.exe").display())), Place::Autre("procexp.exe".into()));
        assert_eq!([j("\"Z:\\rien\\procexp.exe\""), j("ntsd.exe -g")], [Place::Perdue("procexp.exe".into()), Place::Autre("ntsd.exe".into())]);
        std::fs::remove_dir_all(&b).unwrap();
    }
    #[test]
    fn carte_du_gestionnaire() {
        crate::langue::forcer(None);
        let dit = |present, place| format!("{:?}", Ici { lequel: Taches, vue: Some(Vue { present, place, ..Default::default() }) }.partie());
        let (prendre, demander, rendre) = ("Remplacer celui de Windows", "voir-compagnon-Taches", "Rendre celui de Windows");
        let v = dit(true, Place::Windows);
        assert!(v.contains(prendre) && v.contains(demander) && !v.contains(rendre) && !v.contains("compagnon-remplacer"), "jamais sans la fiche");
        assert!(!v.contains("compagnon-demarrage"), "il ne part pas avec Windows");
        let v = dit(true, Place::Nous);
        assert!(v.contains(rendre) && !v.contains(prendre) && !v.contains("Le mettre à jour"));
        assert!(dit(true, Place::Deplacee).contains("a changé de place") && !dit(true, Place::Deplacee).contains("version plus récente"));
        assert!([Place::Ancienne, Place::Deplacee, Place::Abimee].into_iter().all(|p| { let v = dit(true, p); v.contains(rendre) && v.contains("compagnon-remplacer-Taches") }));
        let v = dit(true, Place::Autre("procexp64.exe".into()));
        assert!(v.contains("procexp64.exe") && !v.contains(prendre) && !v.contains(rendre), "celui d'un autre ne bouge pas");
        assert!(dit(false, Place::Abimee).contains(rendre) && !dit(false, Place::Abimee).contains("Le remettre en place") && !dit(false, Place::Abimee).contains("compagnon-menu"), "effacé par un antivirus : la place se rend quand même");
        assert_eq!(dit(false, Place::Windows), "None");
        let f = format!("{:?}", Ici::avant_de_prendre_la_place());
        assert!(f.contains("Windows va te demander ton accord") && f.contains("Pour revenir en arrière") && f.contains("compagnon-remplacer-Taches"));
    }
    #[test]
    fn celui_d_un_autre_dossier_n_est_pas_a_nous() {
        let ici = Path::new("D:\\Opti\\Application\\Lanceur\\Melangeur.exe");
        assert!(est_a_nous("\"d:\\opti\\application\\lanceur\\melangeur.exe\"", ici));
        assert!(!est_a_nous("\"D:\\Melangeur\\Melangeur.exe\"", ici) && !est_a_nous("", ici));
        // Opti Monor déplacé : remis vers ici. Un ancien dossier encore là, ou un disque débranché, garde le sien.
        let b = std::env::temp_dir().join(format!("OptiMonorEssai-depart-{}", std::process::id()));
        let exe = b.join("Application\\Lanceur\\Barre.exe");
        let v = format!("\"{}\"", exe.display());
        assert!(a_perdu_le_sien(&v, "Barre") && !a_perdu_le_sien(&v, "Musique") && !a_perdu_le_sien("", "Barre"));
        assert!(!a_perdu_le_sien("\"C:\\rien\\Melangeur.exe\"", "Melangeur"), "le mélangeur tout seul");
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, "").unwrap();
        assert!(!a_perdu_le_sien(&v, "Barre"));
        std::fs::remove_dir_all(&b).unwrap();
    }
    /// Dans une clé d'essai, jamais dans les vraies.
    #[test]
    fn les_dossiers_se_rendent_sans_lui() {
        let racine = format!("HKCU:\\Software\\OptiMonorEssai-{}", std::process::id());
        let base = format!("{racine}\\Classes");
        let ecrire = |k: &str, n: &str, v: &str| pc::ecrire(&format!("{base}\\{k}"), n, &Reg::Texte(v.into())).unwrap();
        let relais = "\"C:\\x\\Dossiers-relais.exe\" --ouvrir";
        ecrire(&format!("Directory\\shell\\{VERBE}"), "Absentes", "Drive;Drive\\shell;CLSID");
        ecrire(&format!("Directory\\shell\\{VERBE}"), "Avant", "none");
        for k in ["Directory", "Drive"] {
            ecrire(&format!("{k}\\shell"), "", VERBE);
            ecrire(&format!("{k}\\shell\\open\\command"), "", relais);
            ecrire(&format!("{k}\\shell\\{VERBE}\\command"), "", relais);
        }
        ecrire("Directory\\shell\\VSCode", "", "Ouvrir avec Code");
        ecrire(&format!("{}\\shell\\opennewwindow\\command", OBJETS[0]), "", relais);
        ecrire(&format!("{}\\shell\\{VERBE}\\command", OBJETS[1]), "", relais);
        assert!(ouvre_dans(&base));
        // Un autre explorateur prend les dossiers : Windows + E reste à nous, et se rend.
        ecrire("Drive\\shell", "", "Autre");
        rendre_dans(&base).unwrap();
        assert!(!ouvre_dans(&base));
        assert_eq!([pc::lire_texte(&format!("{base}\\Directory\\shell"), ""), pc::lire_texte(&format!("{base}\\Drive\\shell"), "")], ["none", "Autre"]);
        assert_eq!((pc::cles(&format!("{base}\\Directory\\shell")), pc::cles(&base)), (vec!["VSCode".to_string()], vec!["Directory".to_string(), "Drive".into()]));
        pc::enlever_cle(&racine).unwrap();
    }
    #[test]
    fn la_corbeille_dans_notre_explorateur() {
        let d = Dossier(std::env::temp_dir().join(format!("opti-corbeille-{}", std::process::id())));
        assert!(avec_la_corbeille(None).is_none() && avec_la_corbeille(Some(&d)).is_none(), "sans lui : celle de Windows");
        let exe = Dossiers.exe(&d);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"").unwrap();
        assert!(avec_la_corbeille(Some(&d)).is_some());
        crate::langue::forcer(None);
        let dit = Ici::avant_d_ouvrir_les_dossiers().texte;
        assert!(dit.contains("l'icône de la Corbeille") && TEXTES.iter().any(|(fr, en)| *fr == dit && en.contains("Recycle Bin icon")), "traduit");
        let _ = std::fs::remove_dir_all(&d.0);
    }
    #[test]
    fn choix_de_la_barre() {
        let d = Dossier("D:\\Opti".into());
        assert_eq!(["d:\\opti\\Application\\Donnees\\version-precedente-20261231\\Application\\Lanceur\\Dossiers.exe", "D:\\Opti\\Application\\Donnees\\version-precedente\\Application\\Lanceur\\Autre-Dossiers.exe", "D:\\Ailleurs\\Dossiers.exe", "D:\\Opti\\Application\\Dossiers.exe.retire"].map(|c| est_l_ancien(c, "Dossiers", &d)), [true, false, false, false]);
        assert_eq!(["[Barre]\r\nRemplacer = 1\r\n", "Remplacer=0", "", "; Remplacer\nAutre=1"].map(remplace_dans), [true, false, false, false]);
    }
    /// Sur un bureau à part, devant une fausse barre : rien de la personne n'est touché.
    #[test]
    fn barre_restee_cachee() {
        use windows::core::{w, PCWSTR, PWSTR};
        use windows::Win32::Foundation::{GENERIC_ALL, HANDLE, HWND, LPARAM, LRESULT, WPARAM};
        use windows::Win32::Graphics::Gdi::{CreateRectRgn, SetWindowRgn};
        use windows::Win32::System::LibraryLoader::GetModuleHandleW;
        use windows::Win32::System::StationsAndDesktops::{CreateDesktopW, SetThreadDesktop, DESKTOP_CONTROL_FLAGS};
        use windows::Win32::UI::WindowsAndMessaging::*;
        unsafe extern "system" fn rien(f: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
            DefWindowProcW(f, m, a, b)
        }
        let d = Dossier(std::env::temp_dir().join(format!("OptiMonorEssai-secours-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("barre")).unwrap();
        std::thread::scope(|s| {
            s.spawn(|| unsafe {
                let nom: Vec<u16> = format!("OptiSecours{}\0", std::process::id()).encode_utf16().collect();
                let bureau = CreateDesktopW(PCWSTR(nom.as_ptr()), None, None, DESKTOP_CONTROL_FLAGS(0), GENERIC_ALL.0, None);
                if !bureau.is_ok_and(|b| SetThreadDesktop(b).is_ok()) {
                    return; // une machine sans bureau
                }
                let ici = GetModuleHandleW(None).unwrap();
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(rien), hInstance: ici.into(), lpszClassName: w!("Shell_TrayWnd"), ..Default::default() });
                let ouvrir = || CreateWindowExW(WS_EX_TOOLWINDOW, w!("Shell_TrayWnd"), PWSTR::null(), WS_POPUP | WS_VISIBLE, 0, 700, 1200, 48, None, None, Some(ici.into()), None).unwrap();
                let f = ouvrir();
                assert!(!secourir(&d), "elle se voit");
                SetWindowRgn(f, Some(CreateRectRgn(0, 0, 0, 0)), true);
                // Tenue par les logos, puis par notre barre : ce n'est pas à nous.
                std::fs::write(d.donnee("barres.txt"), (f.0 as isize).to_string()).unwrap();
                assert!(delaissees(&d).is_empty());
                std::fs::remove_file(d.donnee("barres.txt")).unwrap();
                let plateau = ouvrir();
                SetPropW(plateau, w!("OptiMonor.Plateau"), Some(HANDLE(1 as _))).unwrap();
                assert!(tenue() && !secourir(&d));
                DestroyWindow(plateau).unwrap();
                assert_eq!(delaissees(&d), [f.0 as isize]);
                assert!(secourir(&d) && delaissees(&d).is_empty(), "remise");
                DestroyWindow(f).unwrap();
            });
        });
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    #[test]
    fn rien_d_ouvert() {
        let d = Dossier(std::env::temp_dir().join("OptiMonorEssai-compagnons"));
        assert_eq!(lire(Barre, &d).present, false);
        assert_eq!(fermer(Barre, &d), Ok(false));
        assert!(ouvrir(Musique, &d).unwrap_err().contains("Musique.exe"));
    }
}
