//! Le secours : le même programme, ouvert à part et presque vide, qui attend la fin de la barre. Si elle plante, se fige ou qu'on
//! l'arrête de force pendant qu'elle remplace celle de Windows, il remet celle-ci tout de suite, puis rouvre la barre une fois.
//! Deux arrêts en cinq minutes : la barre renonce d'elle-même à remplacer celle de Windows.
use crate::evenements::Attente;
use crate::explorateur::{self, patienter};
use crate::veilleur::{ANNONCE, HOTE};
use crate::{langue, lieux, maintenant, noter, remplacer};
use std::os::windows::io::AsRawHandle;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Input::KeyboardAndMouse::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Arrêts de force acceptés dans ce délai, en secondes, avant de renoncer.
const DELAI: i64 = 300;
/// Ce que le secours dit à la barre par `M_SECOURS` : 0, il s'est arrêté ; puis, si son raccourci clavier est à lui ou non.
pub const RACCOURCI_PRIS: usize = 1;
pub const RACCOURCI_A_LUI: usize = 2;

/// Une par session de Windows : deux personnes connectées en même temps ne remettent pas la barre l'une de l'autre.
pub fn fichier() -> std::path::PathBuf {
    #[cfg(test)]
    {
        // Les mêmes tout au long d'un essai, et seulement pour lui.
        thread_local! { static ICI: std::path::PathBuf = crate::essai::place("opti-secours.tsv"); }
        ICI.with(Clone::clone)
    }
    #[cfg(not(test))]
    lieux::donnees().join(format!("secours-{}.tsv", crate::veilleur::session()))
}
/// Ce qu'il faudrait remettre si la barre s'arrêtait là : une ligne par chose. Une erreur : le fichier est là, mais ne se lit pas.
pub fn notes() -> std::io::Result<Vec<String>> {
    crate::veilleur::lire_les_notes(&fichier())
}
/// Là où ne rien savoir revient à ne rien avoir noté.
fn lignes() -> Vec<String> {
    notes().unwrap_or_default()
}
fn changer(garder: impl Fn(&str) -> bool, neuve: Option<String>) {
    if let Err(e) = crate::veilleur::changer_les_notes(&fichier(), |v| v.iter().filter(|l| garder(l)).cloned().chain(neuve).collect()) {
        noter(&format!("secours : {e}"));
    }
}
/// Le réglage « se cacher toute seule » de Windows, avant qu'on y touche.
pub fn noter_etat(e: Option<u32>) {
    changer(|l| !l.starts_with("etat\t"), e.map(|e| format!("etat\t{e}")));
}
/// Celui qui attend encore d'être remis.
pub fn etat_note() -> Option<u32> {
    lignes().iter().find_map(|l| l.strip_prefix("etat\t")?.parse().ok())
}
/// Les barres de Windows vont être découpées.
pub fn noter_coupe() {
    changer(|l| l != "coupe", Some("coupe".into()));
}
/// Une place prise au bord de l'écran.
pub fn noter_place(f: isize, prise: bool) {
    let l = format!("place\t{f}");
    changer(|x| x != l, prise.then(|| l.clone()));
}
/// L'ouverture en cours : l'Explorateur ne sera relancé que par le gardien de celle-ci.
static OUVERTURE: AtomicU32 = AtomicU32::new(0);
/// L'Explorateur va quitter l'interface de Windows, ou il est revenu. Vrai si c'est bien écrit : sans cette ligne, personne ne saurait le relancer.
pub fn noter_interface(oui: bool) -> bool {
    let l = format!("interface\t{}", OUVERTURE.load(Ordering::Relaxed));
    changer(|x| !x.starts_with("interface\t") && (oui || !x.starts_with("relance\t")), oui.then(|| l.clone()));
    notes().is_ok_and(|l| l.iter().any(|l| l.starts_with("interface\t")) == oui)
}
pub fn interface_notee() -> bool {
    lignes().iter().any(|l| l.starts_with("interface\t"))
}
/// Une session qui s'ouvre sans l'Explorateur : ce qui parlait des programmes de la précédente ne vaut plus rien.
pub fn session_neuve() {
    changer(|l| l.starts_with("etat\t") || l.starts_with("arret\t") || l.starts_with("hote"), None);
}
/// L'Explorateur qui a laissé sa place : son numéro, sa naissance, et s'il était occupé au dernier regard. Le gardien de Windows lit aussi
/// cette ligne : lui ne sait pas reconnaître une copie, il n'arrête donc que celui qui n'est pas noté « occupé ».
pub fn noter_ancien(a: Option<(u32, u64, bool)>) {
    let l = a.map(|(pid, ne, occupe)| format!("{}\t{pid}\t{ne}", if occupe { "occupe" } else { "ancien" }));
    if l.as_ref().is_some_and(|l| lignes().contains(l)) {
        return;
    }
    changer(|x| !est_l_ancien(x), l);
}
/// Le programme de Windows qui montre les applications du Store, ouvert par nous : son numéro et sa naissance. Il tient la place du bureau :
/// celui qui remet l'Explorateur l'arrête d'abord. Seul `magasin` efface cette ligne, quand il n'est plus là : sans elle, personne n'oserait
/// l'arrêter, et ni l'Explorateur ni une autre barre ne pourraient prendre la place.
/// Vrai si c'est bien écrit.
pub fn noter_hote(h: Option<(u32, u64)>) -> bool {
    remplacer_l_hote(h.map(|(pid, ne)| format!("{HOTE}{pid}\t{ne}")))
}
/// Juste avant de l'ouvrir : s'il ne peut pas être noté, mieux vaut le savoir avant ; et si la barre s'arrête aussitôt après, il se retrouve.
pub fn annoncer_hote() -> bool {
    let f = unsafe { windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime() };
    remplacer_l_hote(Some(format!("{ANNONCE}{}\t{}", std::process::id(), (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64)))
}
pub fn parle_de_l_hote(l: &str) -> bool {
    l.starts_with(HOTE) || l.starts_with(ANNONCE)
}
fn remplacer_l_hote(l: Option<String>) -> bool {
    changer(|l| !parle_de_l_hote(l), l.clone());
    notes().is_ok_and(|n| n.iter().filter(|l| parle_de_l_hote(l)).eq(l.iter()))
}
fn est_l_ancien(l: &str) -> bool {
    l.starts_with("ancien\t") || l.starts_with("occupe\t")
}
pub fn ancien_note() -> Option<(u32, u64)> {
    lignes().iter().filter(|l| est_l_ancien(l)).find_map(|l| {
        let mut m = l.split('\t').skip(1);
        Some((m.next()?.parse().ok()?, m.next()?.parse().ok()?))
    })
}
/// L'Explorateur vient d'être relancé, par l'un ou l'autre de nos programmes.
pub fn noter_relance() {
    changer(|l| !l.starts_with("relance\t"), Some(format!("relance\t{}", maintenant())));
}
pub fn relance_recente(secondes: i64) -> bool {
    lignes().iter().any(|l| l.strip_prefix("relance\t").and_then(|t| t.parse::<i64>().ok()).is_some_and(|t| (0..secondes).contains(&(maintenant() - t))))
}
/// La barre de Windows est revenue, avec son réglage. Les places réservées s'effacent une à une.
pub fn tout_rendu() {
    changer(|l| l != "coupe" && !l.starts_with("etat\t"), None);
}
/// Les heures des arrêts de force qui comptent encore.
fn arrets(l: &[String], la: i64) -> Vec<i64> {
    l.iter().filter_map(|l| l.strip_prefix("arret\t")?.parse().ok()).filter(|t| (0..DELAI).contains(&(la - t))).collect()
}
/// Les barres que les logos de batterie cachent, eux, parce que la personne l'a choisi écran par écran : une par ligne.
fn cachees_par_les_logos() -> Vec<isize> {
    let d = lieux::donnees();
    let f = d.parent().map(|p| p.join("barres.txt"));
    f.and_then(|f| std::fs::read_to_string(f).ok()).map(|t| numeros(&t)).unwrap_or_default()
}
fn numeros(t: &str) -> Vec<isize> {
    t.lines().filter_map(|l| l.trim().parse().ok()).collect()
}

// ------------------------------------------------------- Le secours vu de la barre ------

pub struct Gardien {
    lui: HANDLE,
    fin: HANDLE,
    depart: HANDLE,
    _veille: Option<Attente>,
}
/// Un nom par ouverture : celui d'avant n'est pas encore parti quand le suivant s'ouvre.
fn nom_de_fin(pid: u32, n: u32) -> HSTRING {
    HSTRING::from(format!("Local\\OptiMonor.Barre.Fin.{pid}.{n}"))
}
fn nom_de_depart(pid: u32) -> HSTRING {
    HSTRING::from(format!("Local\\OptiMonor.Barre.Depart.{pid}"))
}
fn signale(h: HANDLE) -> bool {
    !h.is_invalid() && unsafe { WaitForSingleObject(h, 0) == WAIT_OBJECT_0 }
}
/// Cette barre va se fermer parce qu'on le lui a demandé : même si elle n'y arrive pas seule, il ne faudra pas la rouvrir.
pub fn prevenir_du_depart(pid: u32) {
    unsafe {
        if let Ok(h) = OpenEventW(EVENT_MODIFY_STATE, false, &nom_de_depart(pid)) {
            let _ = (SetEvent(h), CloseHandle(h));
        }
    }
}
impl Gardien {
    /// `seul` : l'Explorateur va partir. Un second gardien, de Windows celui-là, le relancera même si plus aucun de nos programmes ne tourne.
    pub fn ouvrir(chef: HWND, message: u32, seul: bool) -> Option<Gardien> {
        let (moi, n) = (std::process::id(), OUVERTURE.fetch_add(1, Ordering::Relaxed) + 1);
        let evenement = |nom: HSTRING| unsafe { CreateEventW(None, true, false, &nom) }.unwrap_or_default();
        let mut g = Gardien { lui: HANDLE::default(), fin: evenement(nom_de_fin(moi, n)), depart: evenement(nom_de_depart(moi)), _veille: None };
        if g.fin.is_invalid() || g.depart.is_invalid() {
            return None;
        }
        let exe = std::env::current_exe().ok()?;
        // Par un intermédiaire, qui s'en va aussitôt : « arrêter l'arborescence » de la barre n'emporte pas le secours avec elle.
        let mut autre = Command::new(&exe)
            .args(seul.then_some("--garde"))
            .args(["--ouvrir-secours", &moi.to_string(), &(chef.0 as isize).to_string(), &n.to_string(), "--langue", if langue::anglais() { "en" } else { "fr" }, "--donnees"])
            .arg(lieux::donnees())
            .spawn()
            .map_err(|e| noter(&format!("le secours ne s'ouvre pas : {e}")))
            .ok()?;
        // Un antivirus qui le retient ne doit pas figer la barre.
        if !patienter(6000, Some(HANDLE(autre.as_raw_handle() as _)), || matches!(autre.try_wait(), Ok(Some(_)))) {
            noter("le secours met trop longtemps à s'ouvrir");
            let _ = autre.kill();
            return None;
        }
        let pid = autre.wait().ok()?.code()? as u32;
        // Pendant l'arrêt de Windows, ce n'est pas un numéro mais l'erreur qui a empêché l'intermédiaire de s'ouvrir.
        g.lui = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, false, pid) }.map_err(|_| noter(&format!("le secours ne s'est pas ouvert (code {pid:#x})"))).ok()?;
        if !crate::fenetres::chemin(pid).is_some_and(|c| exe.as_os_str().eq_ignore_ascii_case(&c)) {
            return None;
        }
        if interface_notee() {
            noter_interface(true); // à son numéro à lui
        }
        // S'il s'arrête, la barre le sait et en rouvre un.
        g._veille = Attente::nouvelle(g.lui, chef, message, 0);
        Some(g)
    }
    pub fn vivant(&self) -> bool {
        unsafe { WaitForSingleObject(self.lui, 0) == WAIT_TIMEOUT }
    }
    /// Tout est rendu : il peut partir.
    pub fn congedier(self) {
        let _ = unsafe { SetEvent(self.fin) };
    }
    /// La barre se ferme exprès, mais tout n'est pas rendu : à lui de finir.
    pub fn partir(&self) {
        let _ = unsafe { SetEvent(self.depart) };
    }
}
impl Drop for Gardien {
    fn drop(&mut self) {
        self._veille = None;
        for h in [self.lui, self.fin, self.depart] {
            if !h.is_invalid() {
                let _ = unsafe { CloseHandle(h) };
            }
        }
    }
}

// ------------------------------------------------------------- Le secours lui-même ------

/// `--ouvrir-secours <programme> <fenêtre> <ouverture>` : l'intermédiaire. Rend le numéro du secours, ou 0.
pub fn ouvrir(args: &[String]) -> i32 {
    if args.iter().any(|a| a == "--garde") {
        return ouvrir_garde(args).unwrap_or(0);
    }
    let suite = args.iter().map(|a| if a == "--ouvrir-secours" { "--secours" } else { a });
    std::env::current_exe().and_then(|e| Command::new(e).args(suite).spawn()).map_or(0, |e| e.id() as i32)
}
/// Un antivirus peut arrêter d'un coup tous nos programmes et retirer leur fichier. L'interpréteur de commandes de Windows attend donc la
/// fin du secours : s'il ne finit pas normalement, que l'Explorateur est parti et que la barre n'est plus là non plus, c'est lui qui le relance.
fn ouvrir_garde(args: &[String]) -> Option<i32> {
    use std::os::windows::process::CommandExt;
    const SANS_FENETRE: u32 = 0x0800_0000;
    let exe = std::env::current_exe().ok()?;
    let ici = args.iter().position(|a| a == "--ouvrir-secours")?;
    let nombres: Vec<u64> = args.get(ici + 1..ici + 4)?.iter().filter_map(|a| a.parse().ok()).collect();
    let [pid, chef, n] = nombres[..] else { return None };
    let dossier = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let dossier = std::path::Path::new(&dossier);
    let langue = if langue::anglais() { "en" } else { "fr" };
    // Les chemins passent par l'environnement : aucun de leurs caractères n'est alors compris comme une commande.
    let quoi = format!(
        "/d /v:on /s /c \"start \"\" /b /wait \"!OM_BARRE!\" --secours {pid} {chef} {n} --langue {langue} --donnees \"!OM_DONNEES!\" & if not !errorlevel!==0 (%SystemRoot%\\System32\\ping.exe -n 2 127.0.0.1 >nul & (for /l %i in (1,1,6) do (%SystemRoot%\\System32\\tasklist.exe /nh /fi \"pid eq {pid}\" | %SystemRoot%\\System32\\find.exe \" {pid} \" >nul) && %SystemRoot%\\System32\\ping.exe -n 2 127.0.0.1 >nul) & (%SystemRoot%\\System32\\tasklist.exe /nh /fi \"pid eq {pid}\" | %SystemRoot%\\System32\\find.exe \" {pid} \" >nul) || (if exist \"!OM_BARRE!\" start \"\" /b \"!OM_BARRE!\" --remontrer --donnees \"!OM_DONNEES!\") & for /f \"usebackq tokens=1,2\" %a in (\"!OM_NOTES!\") do if %a==interface if %b=={n} (%SystemRoot%\\System32\\tasklist.exe /nh /fi \"pid eq {pid}\" | %SystemRoot%\\System32\\find.exe \" {pid} \" >nul) || ((for /f \"usebackq tokens=1,2\" %c in (\"!OM_NOTES!\") do if %c==ancien %SystemRoot%\\System32\\taskkill.exe /f /pid %d /fi \"imagename eq explorer.exe\" >>\"!OM_DONNEES!\\garde.txt\" 2>&1) & (for /f \"usebackq tokens=1,2\" %c in (\"!OM_NOTES!\") do if %c==hote %SystemRoot%\\System32\\taskkill.exe /f /pid %d /fi \"imagename eq ShellAppRuntime.exe\" >>\"!OM_DONNEES!\\garde.txt\" 2>&1) & start \"\" \"!OM_EXPLORATEUR!\"))\""
    );
    let mut garde = Command::new(dossier.join("System32").join("cmd.exe"))
        .raw_arg(quoi)
        .env("OM_BARRE", &exe)
        .env("OM_DONNEES", lieux::donnees())
        .env("OM_NOTES", fichier())
        .env("OM_EXPLORATEUR", dossier.join("explorer.exe"))
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(SANS_FENETRE)
        .spawn()
        .ok()?;
    let mut lui = None;
    patienter(4000, None, || {
        lui = crate::fenetres::enfant_de(garde.id(), exe.file_name().unwrap_or_default());
        lui.is_some() || !matches!(garde.try_wait(), Ok(None))
    });
    lui.map(|p| p as i32)
}
/// Ctrl + Alt + Maj + B rend la barre de Windows, même si la nôtre ne répond plus. Pendant un essai, il n'est pas demandé, et rien n'est dit.
fn prendre_le_raccourci() -> bool {
    !explorateur::bureau().eq_ignore_ascii_case("Default") || unsafe { RegisterHotKey(None, 1, MOD_CONTROL | MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_B.0 as u32) }.is_ok()
}
fn repond(f: HWND, ms: u32) -> bool {
    unsafe { SendMessageTimeoutW(f, WM_NULL, WPARAM(0), LPARAM(0), SMTO_NORMAL, ms, None) }.0 != 0 || !unsafe { IsWindow(Some(f)) }.as_bool()
}
/// `--secours <programme> <fenêtre> <ouverture>` : attend, sans rien faire d'autre.
pub fn garder(pid: u32, chef: isize, ouverture: u32) {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return remettre_sans_limite(|| false);
        };
        let evenement = |nom: HSTRING| CreateEventW(None, true, false, &nom).unwrap_or_default();
        let (fin, depart) = (evenement(nom_de_fin(pid, ouverture)), evenement(nom_de_depart(pid)));
        let dire = |quoi: usize| drop(PostMessageW(Some(HWND(chef as _)), crate::M_SECOURS, WPARAM(quoi), LPARAM(0)));
        let mut raccourci = prendre_le_raccourci();
        if !raccourci {
            noter("Ctrl + Alt + Maj + B est déjà pris par un autre programme : il ne rendra pas la barre de Windows");
            dire(RACCOURCI_PRIS);
        }
        let (mut figee, mut fige, mut tours) = (0, 0, 0u32);
        loop {
            // Un départ demandé qui traîne : on regarde de plus près.
            let parti = signale(depart);
            let tous = [p, fin, depart];
            let (attendus, ms) = if parti { (&tous[..2], 500) } else { (&tous[..], if figee + fige > 0 { 1000 } else { 5000 }) };
            let r = MsgWaitForMultipleObjects(Some(attendus), false, ms, if raccourci { QS_HOTKEY } else { QUEUE_STATUS_FLAGS(0) });
            match r.0.wrapping_sub(WAIT_OBJECT_0.0) {
                0 => break,
                1 => return, // la barre a tout rendu elle-même
                2 if !parti => continue,
                n if n == attendus.len() as u32 => {
                    let mut m = MSG::default();
                    while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                        if m.message == WM_HOTKEY {
                            // Si la barre est figée, c'est le moment où elle est arrêtée : la suite de cette boucle le verra.
                            crate::rendre_de_force();
                        }
                    }
                }
                _ if r == WAIT_TIMEOUT => {
                    // Windows ne dit pas figée une fenêtre arrêtée pendant qu'elle attendait : c'est à elle de répondre. Deux silences de suite, et elle ne reviendra pas.
                    figee = if repond(HWND(chef as _), if parti { 1500 } else { 4000 }) { 0 } else { figee + 1 };
                    if figee >= if parti { 1 } else { 2 } {
                        noter("la barre ne répond plus : arrêtée par le secours");
                        let _ = TerminateProcess(p, 3);
                        WaitForSingleObject(p, 3000);
                        break;
                    }
                    // Notre bureau aussi. Arrêté de cette façon, Windows ne relance pas l'Explorateur : la barre en rouvre un.
                    let bureau = crate::interface::nos_bureaux().into_iter().find(|b| !repond(*b, 4000)).unwrap_or_default();
                    fige = if bureau.is_invalid() { 0 } else { fige + 1 };
                    if fige >= 2 {
                        let arrete = crate::interface::arreter_le_notre(crate::interface::programme(bureau));
                        noter(if arrete { "notre bureau ne répond plus : arrêté par le secours" } else { "notre bureau ne répond plus, mais il finit une copie ou attend une réponse : laissé" });
                        fige = 0;
                    }
                    tours += 1;
                    // Le programme qui avait le raccourci est peut-être fermé.
                    if !raccourci && tours % 6 == 0 {
                        raccourci = prendre_le_raccourci();
                        if raccourci {
                            dire(RACCOURCI_A_LUI);
                        }
                    }
                }
                _ => {
                    // L'attente elle-même a échoué : regarder la barre de temps en temps, sans occuper le processeur.
                    std::thread::sleep(Duration::from_millis(500));
                    if WaitForSingleObject(p, 0) != WAIT_TIMEOUT {
                        break;
                    }
                }
            }
        }
        // Une dernière chance de voir qu'elle s'est fermée proprement.
        if signale(fin) {
            return;
        }
        // Fermée ou rendue exprès.
        let expres = || signale(depart) || !crate::reglages::Reglages::lire(lieux::reglages()).oui(crate::reglages::Champ::Remplacer);
        remettre_sans_limite(expres);
        if expres() {
            return;
        }
        if remplacer::tenue() {
            return; // une autre barre a déjà repris la place, avec son propre secours
        }
        let deja = compter_l_arret(maintenant());
        if deja > 0 {
            noter("deux arrêts imprévus en cinq minutes : la barre ne remplace plus celle de Windows");
            crate::reglages::ecrire_remplacer(false, false);
            changer(|l| !l.starts_with("arret\t"), None);
        } else {
            noter("arrêt imprévu : barre de Windows remise, la barre se rouvre");
        }
        if a_rouvrir(deja, crate::interface::gardee_par_un_inconnu()) {
            relancer();
        }
    }
}
/// Note cet arrêt, et rend combien d'autres comptent encore. Pas pu le noter : il compte double, sinon la barre se rouvrirait sans fin.
fn compter_l_arret(la: i64) -> usize {
    let deja = arrets(&lignes(), la).len();
    changer(|l| !l.starts_with("arret\t") || arrets(&[l.to_string()], la).len() == 1, Some(format!("arret\t{la}")));
    if arrets(&lignes(), la).is_empty() { deja.max(1) } else { deja }
}
/// Après un deuxième arrêt, seulement si l'Explorateur ne peut pas venir : la barre est tout ce qu'il reste à la personne. Elle ne remplace plus
/// rien, n'a donc plus de secours, et personne ne la rouvrira une troisième fois.
fn a_rouvrir(deja: usize, inconnu: bool) -> bool {
    deja == 0 || inconnu
}
pub fn relancer() {
    let Ok(exe) = std::env::current_exe() else { return };
    if let Err(e) = Command::new(exe).args(["--langue", if langue::anglais() { "en" } else { "fr" }, "--donnees"]).arg(lieux::donnees()).spawn() {
        noter(&format!("la barre n'a pas pu se rouvrir : {e}"));
    }
}

// ----------------------------------------------------------------- Tout remettre ------

/// Ne plus attendre l'Explorateur ? Un inconnu a sa place : la barre se rouvre, et dit à la personne ce qui se passe. Fermée exprès, elle ne se
/// rouvre pas : il faut rester jusqu'à ce que l'autre s'en aille, et rendre l'Explorateur.
fn cesser(tenue: bool, inconnu: bool, expres: bool) -> bool {
    tenue || inconnu && !expres
}
/// L'Explorateur peut être figé ou absent des heures : tant que sa barre n'est pas revenue, un essai toutes les deux secondes.
fn remettre_sans_limite(expres: impl Fn() -> bool) {
    let mut dit = false;
    while !remettre_tout(3000) {
        if !std::mem::replace(&mut dit, true) {
            noter("l'Explorateur est absent ou ne répond pas : la barre de Windows sera remise dès son retour");
        }
        std::thread::sleep(Duration::from_secs(2));
        if cesser(remplacer::tenue(), crate::interface::gardee_par_un_inconnu(), expres()) {
            return;
        }
    }
}
/// À l'ouverture : une barre d'avant a pu être arrêtée avec son secours. Vrai s'il ne reste rien à remettre.
/// Même sans rien de noté, une barre de Windows vide qui n'est pas aux logos de batterie est remise.
pub fn finir_le_travail(ms: u64) -> bool {
    let note = notes().map_or(true, |l| l.iter().any(|l| !l.starts_with("arret\t") && !l.starts_with("hote_") && !est_l_ancien(l)));
    remettre_ce_qui_reste(ms, &cachees_par_les_logos()) || !note && explorateur::barres().is_empty()
}
/// Remet tout ce que la barre avait changé, d'après ce qu'elle avait noté. Vrai si la barre de Windows est là.
pub fn remettre_tout(ms: u64) -> bool {
    // Revenue, mais figée par un Explorateur plus ancien, même si personne ne l'a noté.
    remettre_ce_qui_reste(ms, &[]) && crate::interface::reveiller(ms, false)
}
/// Les notes, pour tout remettre. Illisibles, elles disent peut-être un réglage à remettre : une autre fois (`None`). Illisibles pour de bon, la
/// personne ne reste pas sans barre : tout le reste est remis, et elles ne sont pas effacées. Ce réglage-là attend alors la prochaine ouverture.
fn de_quoi_remettre(rates: &AtomicU32) -> Option<std::io::Result<Vec<String>>> {
    let la = notes();
    let Err(e) = &la else {
        rates.store(0, Ordering::Relaxed);
        return Some(la);
    };
    let n = rates.fetch_add(1, Ordering::Relaxed) + 1;
    if n == ASSEZ_LU {
        noter(&format!("les notes du secours ne se lisent pas ({e}) : la barre de Windows est remise sans elles"));
    }
    (n >= ASSEZ_LU).then_some(la)
}
const ASSEZ_LU: u32 = 5;
fn remettre_ce_qui_reste(ms: u64, sauf: &[isize]) -> bool {
    // Les fenêtres des autres bureaux d'abord : elles n'attendent personne. Une barre qui tient la place garde les siennes.
    if !remplacer::tenue() {
        match crate::cachette::tout_remontrer() {
            0 => {}
            n => noter(&format!("bureaux : {n} fenêtres remontrées")),
        }
    }
    // L'Explorateur n'était plus là : il revient d'abord, avec sa barre et son bureau. Même sans l'avoir noté, s'il manque depuis un moment.
    if interface_notee() {
        if !crate::interface::remettre_l_explorateur(ms) {
            return false;
        }
        noter_interface(false);
    } else if !crate::interface::relancer_si_absent(ms) {
        return false;
    }
    static RATES: AtomicU32 = AtomicU32::new(0);
    let la = match de_quoi_remettre(&RATES) {
        None => return false,
        Some(Err(_)) => return remplacer::remettre(None, ms, sauf),
        Some(Ok(la)) => la,
    };
    let fait = remplacer::remettre(etat_note(), ms, sauf);
    if !fait {
        return false;
    }
    // Les places réservées en dernier : elles demandent une réponse de l'Explorateur, et ne cachent rien à personne.
    let places: Vec<isize> = la.iter().filter_map(|l| l.strip_prefix("place\t")?.parse().ok()).collect();
    let toutes = places.iter().all(|f| explorateur::retirer(*f));
    changer(|l| l.starts_with("arret\t") || l.starts_with("hote") || est_l_ancien(l) || !toutes && l.starts_with("place\t"), None);
    toutes
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Un programme de Windows garde la place du bureau : avant, trois chemins laissaient la personne sans barre ni bureau.
    #[test]
    fn le_dernier_filet_a_cote_d_un_inconnu() {
        // Deuxième arrêt en cinq minutes : la barre revient quand même, puisque l'Explorateur ne peut pas.
        assert_eq!([(0, false), (0, true), (1, false), (1, true)].map(|(deja, inconnu)| a_rouvrir(deja, inconnu)), [true, true, false, true]);
        // Fermée exprès : le secours attend que l'autre s'en aille. Une barre qui a repris la place a le sien.
        assert!(cesser(false, true, false) && !cesser(false, true, true) && !cesser(false, false, true) && cesser(true, true, true));
        // L'Explorateur raté par le veilleur ou par Depart.exe : la barre, une seule fois, et jamais à la place d'un Explorateur qui peut venir.
        use crate::veilleur::{a_ouvrir_faute_de_mieux, barre_seule, Lieux};
        assert_eq!([(true, false), (true, true), (false, false)].map(|(inconnu, barre)| a_ouvrir_faute_de_mieux(inconnu, barre)), [true, false, false]);
        let l = Lieux::ici(Some("D:\\Opti\\Donnees\\barre".into()));
        let c = barre_seule(&l);
        assert_eq!((c.get_program(), c.get_args().collect::<Vec<_>>()), (l.barre.as_os_str(), vec!["--donnees".as_ref(), l.donnees.as_os_str()]), "sans « --sans-explorateur » : elle refuserait de s'ouvrir, la place est prise");
    }
    #[test]
    fn seuls_les_arrets_recents_comptent() {
        let l: Vec<String> = ["arret\t1000", "arret\t700", "arret\t699", "etat\t2", "arret\tx", "arret\t1100"].map(String::from).into();
        assert_eq!(arrets(&l, 1000), [1000], "à cinq minutes pile, il ne compte plus ; un arrêt dans le futur non plus");
        assert_eq!(arrets(&l, 999), [700], "{:?}", arrets(&l, 999));
    }
    /// Écrit, ou pas : celui qui demande le sait.
    #[test]
    fn note_ou_pas_c_est_dit() {
        use std::os::windows::fs::OpenOptionsExt;
        assert!(annoncer_hote() && noter_hote(Some((5, 6))));
        assert_eq!(lignes(), ["hote\t5\t6"], "l'annonce a fait son temps");
        let tenu = std::fs::OpenOptions::new().read(true).share_mode(0).open(fichier()).unwrap();
        assert!(!annoncer_hote() && !noter_hote(Some((7, 8))) && !noter_hote(None) && !noter_interface(true) && !noter_interface(false));
        drop(tenu);
        assert_eq!(lignes(), ["hote\t5\t6"]);
        assert!(noter_hote(None) && !fichier().exists());
    }
    /// Tenues pour de bon par un autre programme : avant, la barre de Windows n'était jamais remise.
    #[test]
    fn des_notes_illisibles_ne_retiennent_pas_la_barre() {
        use std::os::windows::fs::OpenOptionsExt;
        noter_etat(Some(3));
        let rates = AtomicU32::new(0);
        let tenir = || std::fs::OpenOptions::new().read(true).share_mode(0).open(fichier()).unwrap();
        let combien = |n: u32| (0..n).map(|_| de_quoi_remettre(&rates).map(|l| l.is_ok())).collect::<Vec<_>>();
        let tenu = tenir();
        assert_eq!(combien(6), [None, None, None, None, Some(false), Some(false)], "quelques essais, puis sans elles");
        drop(tenu);
        assert_eq!(lignes(), ["etat\t3"], "elles ne sont pas effacées");
        assert_eq!(combien(1), [Some(true)], "de nouveau lisibles : comme d'habitude");
        let tenu = tenir();
        assert_eq!(combien(2), [None, None], "et le compte repart");
        assert_eq!(compter_l_arret(1000), 1, "un arrêt qui ne se note pas : la barre ne se rouvre pas sans fin");
        drop(tenu);
        assert_eq!([1000, 1001, 2000].map(compter_l_arret), [0, 1, 0]);
        changer(|_| false, None);
    }
    #[test]
    fn liste_des_logos() {
        assert_eq!(numeros("65942\r\n 132 \n\nabc\n-5"), [65942, 132, -5]);
    }
}
