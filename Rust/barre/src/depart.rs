//! Ouvrir Windows sans l'Explorateur (éteint au départ). Windows ouvre lui-même le programme que nomme la valeur `Shell` de la personne ; ici,
//! c'est `Depart.exe`, un tout petit programme à part (voir `bin/depart.rs`).
//!
//! La règle qui protège du PC ouvert sur un écran noir : la valeur n'est là que quand tout va bien. `Depart.exe` commence par la **retirer**,
//! et ne la remet qu'une fois la preuve faite que la barre tient la place. Si quoi que ce soit s'arrête entre les deux, coupure de courant
//! comprise, l'ouverture suivante est celle de Windows. Si `Depart.exe` manque, Windows ouvre l'Explorateur de lui-même ; s'il s'ouvre mais
//! plante avant de l'avoir retirée, un veilleur le voit quelques secondes après (voir `veilleur.rs`), et la barre ou l'application ensuite
//! (voir `oubliee`). La valeur n'est donc jamais posée sans ce veilleur.
//!
//! Rien n'est écrit hors de la personne (HKCU), et tout passe par `Racine` : les essais ont leur propre registre, dans un fichier à eux.
use crate::veilleur;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Security::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{GetSystemMetrics, SM_CLEANBOOT};

const WINLOGON: PCWSTR = w!("Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon");
const SHELL: PCWSTR = w!("Shell");
/// Nos notes : la valeur d'avant, et ce qui s'est passé aux dernières ouvertures.
const NOTES: PCWSTR = w!("Software\\Opti Monor\\Depart");
/// Celles d'une seule ouverture de session : Windows les efface à sa fermeture.
const SESSION: PCWSTR = w!("Software\\Opti Monor\\Depart\\Session");
/// Ouvertures ratées de suite avant de rendre pour de bon l'ouverture à Windows.
pub const RATES: u32 = 2;

/// Où lire et écrire : la personne, ou le registre d'un essai.
#[derive(Clone, Copy)]
pub struct Racine(pub HKEY);
impl Racine {
    pub fn la_personne() -> Racine {
        Racine(HKEY_CURRENT_USER)
    }
}
pub struct Cle(pub HKEY);
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
/// Une valeur telle quelle : son genre et ses octets.
#[derive(Clone, Debug, PartialEq)]
pub struct Valeur {
    pub genre: u32,
    pub octets: Vec<u8>,
}
impl Valeur {
    pub fn texte(t: &str) -> Valeur {
        Valeur { genre: REG_SZ.0, octets: t.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() }
    }
    pub fn nombre(n: u32) -> Valeur {
        Valeur { genre: REG_DWORD.0, octets: n.to_le_bytes().into() }
    }
    pub fn en_texte(&self) -> String {
        let v: Vec<u16> = self.octets.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&v).trim_end_matches('\0').to_string()
    }
    pub fn en_nombre(&self) -> u32 {
        self.octets.first_chunk().map_or(0, |c| u32::from_le_bytes(*c))
    }
}
impl Racine {
    pub fn ouvrir(self, chemin: PCWSTR, ecrire: bool) -> Option<Cle> {
        let mut c = HKEY::default();
        unsafe {
            let r = if ecrire {
                RegCreateKeyExW(self.0, chemin, None, None, REG_OPTION_NON_VOLATILE, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY, None, &mut c, None)
            } else {
                RegOpenKeyExW(self.0, chemin, None, KEY_READ | KEY_WOW64_64KEY, &mut c)
            };
            r.is_ok().then_some(Cle(c))
        }
    }
    pub fn lire(self, chemin: PCWSTR, nom: PCWSTR) -> Option<Valeur> {
        lire_dans(&self.ouvrir(chemin, false)?, nom)
    }
    /// Écrit (ou retire) puis demande à Windows de le poser sur le disque tout de suite : une coupure de courant juste après ne doit rien changer.
    pub fn mettre(self, chemin: PCWSTR, nom: PCWSTR, v: Option<&Valeur>) -> bool {
        if v.is_none() && self.lire(chemin, nom).is_none() {
            return true;
        }
        let Some(c) = self.ouvrir(chemin, true) else { return false };
        unsafe {
            let fait = match v {
                Some(v) => RegSetValueExW(c.0, nom, None, REG_VALUE_TYPE(v.genre), Some(&v.octets)),
                None => RegDeleteValueW(c.0, nom),
            };
            let _ = RegFlushKey(c.0);
            fait.is_ok() && lire_dans(&c, nom).as_ref() == v
        }
    }
    fn note(self, nom: PCWSTR) -> Option<Valeur> {
        self.lire(NOTES, nom)
    }
    fn noter(self, nom: PCWSTR, v: Option<&Valeur>) -> bool {
        self.mettre(NOTES, nom, v)
    }
}
pub fn lire_dans(c: &Cle, nom: PCWSTR) -> Option<Valeur> {
    unsafe {
        let (mut genre, mut n) = (REG_VALUE_TYPE::default(), 0u32);
        RegQueryValueExW(c.0, nom, None, Some(&mut genre), None, Some(&mut n)).ok().ok()?;
        let mut octets = vec![0u8; n as usize];
        RegQueryValueExW(c.0, nom, None, Some(&mut genre), Some(octets.as_mut_ptr()), Some(&mut n)).ok().ok()?;
        octets.truncate(n as usize);
        Some(Valeur { genre: genre.0, octets })
    }
}

// ------------------------------------------------------------------ La ligne ------

/// Ce que Windows ouvrira. S'il ne peut pas (fichier absent, déplacé, refusé, abîmé), il ouvre l'Explorateur de lui-même.
pub fn ligne(depart: &str) -> String {
    format!("\"{depart}\" {OUVRIR}")
}
/// La suite, confiée à l'interpréteur de commandes : si `Depart.exe` plante ou se fait arrêter, c'est lui qui ouvre l'Explorateur. Rien à
/// nous n'est nécessaire pour ça. La valeur, elle, est déjà retirée. Pas directement dans `Shell` : il ouvrirait la fenêtre du Terminal à
/// chaque fois (mesuré).
pub fn garde(depart: &str, suite: &str) -> String {
    format!("/d /s /c \"\"{depart}\" {TRAVAIL} {suite} || (start %SystemRoot%\\explorer.exe & exit {EXPLORATEUR_OUVERT})\"")
}
/// L'interpréteur finit avec ce code quand il a ouvert l'Explorateur.
pub const EXPLORATEUR_OUVERT: i32 = 77;
pub const TRAVAIL: &str = "--travail";
pub const OUVRIR: &str = "--ouvrir-la-session";
/// Cette ligne est-elle à nous, où que le dossier ait été avant ?
fn a_nous(t: &str) -> bool {
    t.contains(OUVRIR)
}
fn celle_de_windows(t: &str) -> bool {
    let t = t.trim().trim_matches('"').to_lowercase();
    t.is_empty() || t == "explorer.exe" || t.ends_with("\\explorer.exe")
}

// ------------------------------------------------------- Activer, revenir ------

/// Pourquoi ce PC ne le permet pas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Refus {
    /// Le dossier d'Opti Monor est sur une clé, un disque du réseau, ou son nom contient un signe que Windows comprendrait mal.
    Dossier,
    /// Un autre programme ouvre déjà la session.
    Autre,
    /// Réglé par une entreprise, une école ou un autre outil.
    Regle,
    /// `Depart.exe` ne s'ouvre pas sur ce PC.
    Bloque,
    /// Windows n'a pas voulu l'écrire.
    Ecriture,
    /// Le planificateur de tâches de Windows refuse notre tâche ou ne répond pas : sans elle, rien ne surveille l'ouverture.
    Veilleur,
}
/// Ce qui est propre à ce PC, lu par `verifier_le_pc`.
#[derive(Clone, Default)]
pub struct Pc {
    /// `Winlogon\Shell` de la machine.
    pub machine: Option<String>,
    /// Une règle impose un autre programme, ou interdit l'interpréteur de commandes.
    pub regle: bool,
    pub disque_fixe: bool,
}
pub fn ce_pc(depart: &str) -> Pc {
    let regles = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\System");
    let (moi, tous) = (Racine(HKEY_CURRENT_USER), Racine(HKEY_LOCAL_MACHINE));
    let impose = [moi, tous].iter().any(|r| r.lire(regles, SHELL).is_some());
    let sans_cmd = moi.lire(w!("Software\\Policies\\Microsoft\\Windows\\System"), w!("DisableCMD")).is_some_and(|v| v.en_nombre() != 0);
    let disque: Vec<u16> = depart.encode_utf16().take(3).chain([0]).collect();
    let disque_fixe = depart.get(1..3) == Some(":\\") && unsafe { windows::Win32::Storage::FileSystem::GetDriveTypeW(PCWSTR(disque.as_ptr())) } == 3;
    Pc { machine: tous.lire(WINLOGON, SHELL).map(|v| v.en_texte()), regle: impose || sans_cmd, disque_fixe }
}
fn refus(r: Racine, depart: &str, pc: &Pc) -> Option<Refus> {
    let mal_compris = |c: char| matches!(c, '%' | '"' | '^' | '&' | '!' | '|' | '<' | '>') || c.is_control();
    if !pc.disque_fixe || depart.chars().any(mal_compris) || garde(depart, "").encode_utf16().count() > 900 {
        return Some(Refus::Dossier);
    }
    if pc.regle {
        return Some(Refus::Regle);
    }
    let siennes = [pc.machine.clone(), r.lire(WINLOGON, SHELL).map(|v| v.en_texte()).filter(|t| !a_nous(t))];
    siennes.into_iter().flatten().any(|t| !celle_de_windows(&t)).then_some(Refus::Autre)
}
/// Peut-on le proposer ici ? Ne change rien.
pub fn possible(r: Racine, depart: &str, pc: &Pc) -> std::result::Result<(), Refus> {
    refus(r, depart, pc).map_or(Ok(()), Err)
}
/// La valeur d'avant est notée et posée sur le disque **avant** que la nôtre soit écrite, et le veilleur est en place avant elle aussi.
pub fn activer(r: Racine, depart: &str, pc: &Pc) -> std::result::Result<(), Refus> {
    possible(r, depart, pc)?;
    let avant = r.lire(WINLOGON, SHELL).filter(|v| !a_nous(&v.en_texte()));
    if !est_voulu(r) || avant.is_some() {
        // Avec son genre exact : elle doit revenir telle quelle.
        if !r.noter(w!("Avant"), avant.as_ref()) {
            return Err(Refus::Ecriture);
        }
    }
    let notes = r.noter(w!("Rates"), None) && r.noter(w!("Raison"), None) && r.noter(w!("Ligne"), Some(&Valeur::texte(&ligne(depart)))) && r.noter(w!("Voulu"), Some(&Valeur::nombre(1)));
    let fait = if notes { armer_ou_pourquoi(r) } else { Err(Refus::Ecriture) };
    if fait.is_err() {
        revenir(r);
    }
    fait
}
/// La personne l'a-t-elle demandé ? Vrai aussi pendant l'ouverture, quand la valeur est retirée.
pub fn est_voulu(r: Racine) -> bool {
    r.note(w!("Voulu")).is_some_and(|v| v.en_nombre() == 1)
}
/// Le dossier d'Opti Monor a-t-il changé de place depuis ?
pub fn ailleurs(r: Racine, depart: &str) -> bool {
    est_voulu(r) && r.note(w!("Ligne")).is_some_and(|l| l.en_texte() != ligne(depart))
}
/// La valeur est-elle là, prête pour la prochaine ouverture ?
pub fn est_arme(r: Racine) -> bool {
    r.lire(WINLOGON, SHELL).is_some_and(|v| a_nous(&v.en_texte()))
}
/// Remet notre ligne, si la personne le veut toujours et si personne d'autre n'a pris la place entre-temps. Jamais sans le veilleur : un
/// outil de nettoyage a pu retirer sa tâche.
pub fn armer(r: Racine) -> bool {
    armer_ou_pourquoi(r).is_ok()
}
fn armer_ou_pourquoi(r: Racine) -> std::result::Result<(), Refus> {
    let libre = || r.lire(WINLOGON, SHELL).is_none_or(|v| a_nous(&v.en_texte()) || celle_de_windows(&v.en_texte()));
    let l = r.note(w!("Ligne")).filter(|_| est_voulu(r) && libre()).ok_or(Refus::Ecriture)?;
    // Noté d'abord : ce qui a peut-être été posé devra être retiré.
    if !r.noter(w!("Veilleur"), Some(&Valeur::nombre(1))) {
        return Err(Refus::Ecriture);
    }
    if !programme_de(&l.en_texte()).is_some_and(|d| veilleur::assurer(&d)) {
        return Err(Refus::Veilleur);
    }
    // Le planificateur a pu prendre des secondes : la personne a pu l'éteindre pendant ce temps.
    if !est_voulu(r) || !libre() {
        return Err(Refus::Ecriture);
    }
    if let Some(n) = ouverture() {
        marquer(r, w!("Armee"), n);
    }
    if r.mettre(WINLOGON, SHELL, Some(&l)) { Ok(()) } else { Err(Refus::Ecriture) }
}
/// Le `Depart.exe` que nomme notre ligne.
fn programme_de(ligne: &str) -> Option<String> {
    ligne.strip_prefix('"')?.split_once('"').map(|x| x.0.to_string())
}
/// Remet la valeur d'avant, sans rien oublier de ce que la personne a demandé. Une valeur qui n'est pas à nous n'est jamais touchée.
pub fn desarmer(r: Racine) -> bool {
    !est_arme(r) || r.mettre(WINLOGON, SHELL, r.note(w!("Avant")).as_ref())
}
/// « Revenir comme avant », pour de bon. Vrai si rien de nous ne reste dans l'ouverture de Windows.
pub fn revenir(r: Racine) -> bool {
    let fait = rendre_la_valeur(r);
    if fait {
        congedier_le_veilleur(r);
    }
    fait
}
/// Le registre seulement : fait tout de suite, sans rien demander au planificateur. La tâche part ensuite, avec `congedier_le_veilleur`.
pub fn rendre_la_valeur(r: Racine) -> bool {
    let fait = desarmer(r);
    if fait {
        for n in [w!("Voulu"), w!("Ligne"), w!("Avant"), w!("Rates")] {
            r.noter(n, None);
        }
    }
    fait
}
/// La tâche est-elle encore à retirer ?
pub fn veilleur_a_congedier(r: Racine) -> bool {
    !est_voulu(r) && !est_arme(r) && r.note(w!("Veilleur")).is_some()
}
/// Tant que la valeur est là, le veilleur reste. Pas retiré cette fois, il s'en va de lui-même à la prochaine ouverture. Prend parfois des secondes.
pub fn congedier_le_veilleur(r: Racine) {
    if veilleur_a_congedier(r) && veilleur::retirer() {
        r.noter(w!("Veilleur"), None);
    }
}
/// La personne l'éteint elle-même : ce qui n'allait pas avant ne la regarde plus.
pub fn eteindre(r: Racine) -> bool {
    let fait = revenir(r);
    if fait {
        oublier_la_raison(r);
    }
    fait
}
pub fn oublier_la_raison(r: Racine) {
    r.noter(w!("Raison"), None);
}

// ------------------------------------------------------- Les ouvertures ratées ------

/// Une ouverture commence : comptée ratée tant que la preuve n'est pas faite. Rend combien l'étaient déjà.
pub fn compter(r: Racine) -> u32 {
    let n = rates(r);
    r.noter(w!("Rates"), Some(&Valeur::nombre(n.saturating_add(1))));
    n
}
/// Combien de suite, celle en cours comprise.
pub fn rates(r: Racine) -> u32 {
    r.note(w!("Rates")).map_or(0, |v| v.en_nombre())
}
/// Celle-ci est laissée exprès à l'Explorateur : ce n'est pas un raté.
pub fn ne_pas_compter(r: Racine) {
    let n = rates(r).saturating_sub(1);
    r.noter(w!("Rates"), (n > 0).then(|| Valeur::nombre(n)).as_ref());
}
pub fn reussie(r: Racine) {
    r.noter(w!("Rates"), None);
    r.noter(w!("Raison"), None);
}
/// Elle a raté. Vrai si on réessaiera à la prochaine ouverture ; sinon, tout est rendu à Windows et la raison reste écrite.
pub fn ratee(r: Racine, raison: &str) -> bool {
    noter_raison(r, raison);
    let encore = rates(r) < RATES;
    encore || !revenir(r)
}
/// L'ouverture d'avant a été coupée net : la valeur est restée retirée. Remise, sauf si c'est déjà arrivé trop de fois.
pub fn reprendre(r: Racine) -> bool {
    if rates(r) < RATES {
        return armer(r);
    }
    noter_raison(r, COUPEE);
    revenir(r);
    false
}
/// Une installation attend l'Explorateur pour finir (voir `ouverture::a_finir`) : il a son tour une fois. Si la même chose attend toujours
/// après, elle n'attendait pas lui.
pub fn laisser_finir(r: Racine, quoi: Option<String>) -> bool {
    let v = quoi.map(|q| Valeur::texte(&q));
    let neuve = v.is_some() && r.note(w!("Fini")) != v;
    r.noter(w!("Fini"), v.as_ref());
    neuve
}
/// Les raisons qui ne sont pas la faute de la barre : elles ont leur propre phrase (voir `depart_panneau`).
pub const COUPEE: &str = "coupée";
pub const OUBLIEE: &str = "Depart.exe n'a pas fait son travail";
pub const PAS_VOULUE: &str = "la barre ne remplaçait plus l'Explorateur";
pub const SECOURS_TOMBE: &str = "le secours de la barre s'arrête sans cesse";
pub fn noter_raison(r: Racine, raison: &str) {
    r.noter(w!("Raison"), Some(&Valeur::texte(raison)));
}
/// Pourquoi la dernière ouverture n'a pas marché, pour le dire à la personne.
pub fn raison(r: Racine) -> Option<String> {
    r.note(w!("Raison")).map(|v| v.en_texte()).filter(|t| !t.is_empty())
}

// ------------------------------------------------------- Cette session-ci ------

/// Un renseignement sur le compte de ce programme, ou sur son double (administrateur et ordinaire sont deux pour Windows).
fn jeton<T: Default>(quoi: TOKEN_INFORMATION_CLASS, double: bool) -> Option<T> {
    unsafe {
        let mut j = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).ok()?;
        let mut n = 0;
        if double {
            let mut d = TOKEN_LINKED_TOKEN::default();
            let r = GetTokenInformation(j, TokenLinkedToken, Some(&mut d as *mut _ as _), size_of::<TOKEN_LINKED_TOKEN>() as u32, &mut n);
            let _ = CloseHandle(j);
            r.ok()?;
            j = d.LinkedToken;
        }
        let mut s = T::default();
        let r = GetTokenInformation(j, quoi, Some(&mut s as *mut _ as _), size_of::<T>() as u32, &mut n);
        let _ = CloseHandle(j);
        r.ok().map(|_| s)
    }
}
fn numero(double: bool) -> Option<u64> {
    jeton::<TOKEN_STATISTICS>(TokenStatistics, double).map(|s| (s.AuthenticationId.HighPart as u32 as u64) << 32 | s.AuthenticationId.LowPart as u64)
}
/// Le numéro que Windows donne à cette ouverture-ci, jamais deux fois le même avant un redémarrage.
pub fn ouverture() -> Option<u64> {
    numero(false)
}
/// Tous les numéros de cette ouverture-ci : un programme administrateur n'a pas le même que les autres.
pub fn ouvertures() -> Vec<u64> {
    [false, true].into_iter().filter_map(numero).collect()
}
/// Le numéro du compte (« S-1-5-21-… »).
pub fn sid() -> Option<String> {
    use windows::Win32::Security::Authorization::ConvertSidToStringSidW;
    unsafe {
        let mut j = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut j).ok()?;
        let (mut o, mut n) = ([0u64; 32], 0);
        let r = GetTokenInformation(j, TokenUser, Some(o.as_mut_ptr() as _), 256, &mut n);
        let _ = CloseHandle(j);
        r.ok()?;
        let mut t = PWSTR::null();
        ConvertSidToStringSidW((*(o.as_ptr() as *const TOKEN_USER)).User.Sid, &mut t).ok()?;
        let s = t.to_string().ok();
        let _ = LocalFree(Some(HLOCAL(t.0 as _)));
        s
    }
}
/// Note ce numéro, pour cette ouverture seulement : Windows l'efface avec elle. Faux s'il y était déjà.
fn marquer(r: Racine, quoi: PCWSTR, ouverture: u64) -> bool {
    let mut c = HKEY::default();
    unsafe {
        if RegCreateKeyExW(r.0, SESSION, None, None, REG_OPTION_VOLATILE, KEY_READ | KEY_WRITE | KEY_WOW64_64KEY, None, &mut c, None).is_err() {
            return true;
        }
        let c = Cle(c);
        let v = Valeur { genre: REG_QWORD.0, octets: ouverture.to_le_bytes().into() };
        if lire_dans(&c, quoi).as_ref() == Some(&v) {
            return false;
        }
        let _ = RegSetValueExW(c.0, quoi, None, REG_VALUE_TYPE(v.genre), Some(&v.octets));
        true
    }
}
fn marquee(r: Racine, quoi: PCWSTR, ici: &[u64]) -> bool {
    r.lire(SESSION, quoi).is_some_and(|v| v.octets.first_chunk().is_some_and(|o| ici.contains(&u64::from_le_bytes(*o))))
}
/// `Depart.exe` prend cette ouverture en main. Vrai la première fois, faux ensuite : Windows relance le programme de `Shell` quand le
/// bureau plante ; ce n'est alors plus une ouverture, et la personne a déjà ses programmes.
pub fn commence(r: Racine, ouverture: u64) -> bool {
    marquer(r, w!("Ouverte"), ouverture)
}
/// Un seul programme ouvre la session, même si l'autre arrive quand le travail est déjà fini. Vrai pour le premier.
pub fn prendre_le_travail(r: Racine, ouverture: u64) -> bool {
    marquer(r, w!("Travail"), ouverture)
}
pub fn a_commence(r: Racine, ici: &[u64]) -> bool {
    marquee(r, w!("Ouverte"), ici)
}
/// La valeur était là à l'ouverture de cette session, et `Depart.exe` n'a pas fait son travail : absent, refusé, planté, arrêté ou figé.
/// Elle y serait encore à chaque allumage : elle est à rendre. Posée pendant cette session-ci, elle n'a pas encore servi.
pub fn oubliee(r: Racine, ici: &[u64]) -> bool {
    // En mode sans échec, Windows a pu ouvrir la session autrement.
    est_arme(r) && !ici.is_empty() && !marquee(r, w!("Armee"), ici) && !a_commence(r, ici) && unsafe { GetSystemMetrics(SM_CLEANBOOT) } == 0
}

#[cfg(test)]
pub mod essais {
    use super::*;
    /// Un registre à part, dans un fichier : jamais celui de la personne.
    pub struct Faux(pub Racine, std::path::PathBuf);
    impl Faux {
        pub fn nouveau(nom: &str) -> Faux {
            let f = crate::essai::place(&format!("opti-depart-{nom}.dat"));
            let _ = std::fs::remove_file(&f);
            let mut c = HKEY::default();
            let r = unsafe { RegLoadAppKeyW(&HSTRING::from(f.as_os_str()), &mut c, KEY_ALL_ACCESS.0, REG_PROCESS_APPKEY, None) };
            assert!(r.is_ok(), "{r:?}");
            Faux(Racine(c), f)
        }
    }
    impl Drop for Faux {
        fn drop(&mut self) {
            let _ = unsafe { RegCloseKey(self.0 .0) };
            for e in ["dat", "dat.LOG1", "dat.LOG2"] {
                let _ = std::fs::remove_file(self.1.with_extension(e));
            }
        }
    }
    const DEPART: &str = r"C:\Jeux d'été\Opti Monor\Application\Lanceur\Depart.exe";
    fn pc() -> Pc {
        Pc { machine: Some("explorer.exe".into()), regle: false, disque_fixe: true }
    }
    fn shell(r: Racine) -> Option<String> {
        r.lire(WINLOGON, SHELL).map(|v| v.en_texte())
    }
    #[test]
    fn activer_puis_revenir_ne_laisse_rien() {
        let f = Faux::nouveau("aller");
        let r = f.0;
        assert!(!est_voulu(r) && !est_arme(r));
        assert_eq!(activer(r, DEPART, &pc()), Ok(()));
        assert_eq!(shell(r).as_deref(), Some(ligne(DEPART).as_str()));
        assert!(est_voulu(r) && est_arme(r));
        assert!(revenir(r));
        assert_eq!(shell(r), None);
        assert!(!est_voulu(r) && !est_arme(r) && r.note(w!("Avant")).is_none());
        assert!(revenir(r), "deux fois de suite, sans mal");
    }
    #[test]
    fn la_valeur_d_avant_revient_telle_quelle() {
        let f = Faux::nouveau("avant");
        let r = f.0;
        let avant = Valeur { genre: REG_EXPAND_SZ.0, ..Valeur::texte(r"%SystemRoot%\explorer.exe") };
        assert!(r.mettre(WINLOGON, SHELL, Some(&avant)));
        assert_eq!(activer(r, DEPART, &pc()), Ok(()));
        // Activé une seconde fois : ce n'est pas notre propre ligne qui devient « celle d'avant ».
        assert_eq!(activer(r, DEPART, &pc()), Ok(()));
        // Le dossier a changé de place : la ligne suit, la valeur d'avant reste la même.
        assert!(!ailleurs(r, DEPART) && ailleurs(r, r"D:\Depart.exe"));
        assert_eq!(activer(r, r"D:\Depart.exe", &pc()), Ok(()));
        assert!(!ailleurs(r, r"D:\Depart.exe") && est_arme(r));
        assert!(revenir(r));
        assert_eq!(r.lire(WINLOGON, SHELL), Some(avant));
    }
    #[test]
    fn jamais_a_la_place_d_un_autre() {
        let f = Faux::nouveau("autre");
        let r = f.0;
        let autre = Valeur::texte(r"C:\Autre\coquille.exe");
        assert!(r.mettre(WINLOGON, SHELL, Some(&autre)));
        assert_eq!(activer(r, DEPART, &pc()), Err(Refus::Autre));
        assert!(revenir(r));
        assert_eq!(r.lire(WINLOGON, SHELL), Some(autre.clone()), "celle d'un autre n'est jamais retirée");
        // Il l'a prise pendant que nous étions allumés : ni remise, ni retirée.
        assert!(r.mettre(WINLOGON, SHELL, None));
        assert_eq!(activer(r, DEPART, &pc()), Ok(()));
        assert!(r.mettre(WINLOGON, SHELL, Some(&autre)));
        assert!(!armer(r) && desarmer(r) && revenir(r));
        assert_eq!(r.lire(WINLOGON, SHELL), Some(autre));
    }
    #[test]
    fn refuse_ce_qui_pourrait_ne_pas_s_ouvrir() {
        let f = Faux::nouveau("refus");
        let r = f.0;
        for (d, p, voulu) in [
            (r"D:\100% jeux\Depart.exe", pc(), Refus::Dossier),
            (r"D:\a & b\Depart.exe", pc(), Refus::Dossier),
            (DEPART, Pc { disque_fixe: false, ..pc() }, Refus::Dossier),
            (DEPART, Pc { regle: true, ..pc() }, Refus::Regle),
            (DEPART, Pc { machine: Some("kiosque.exe".into()), ..pc() }, Refus::Autre),
        ] {
            assert_eq!(activer(r, d, &p), Err(voulu), "{d}");
            assert!(shell(r).is_none() && !est_voulu(r));
        }
    }
    /// Une coupure de courant au milieu de l'ouverture : la valeur est déjà retirée, la suivante est celle de Windows.
    #[test]
    fn coupee_au_milieu_la_suivante_est_celle_de_windows() {
        let f = Faux::nouveau("coupure");
        let r = f.0;
        activer(r, DEPART, &pc()).unwrap();
        assert_eq!(compter(r), 0);
        assert!(desarmer(r));
        assert_eq!(shell(r), None);
        assert!(est_voulu(r), "la personne le veut toujours");
        assert!(reprendre(r) && est_arme(r), "une fois : la barre la remet, plus tard, quand elle tient la place");
        assert_eq!(compter(r), 1);
        assert!(desarmer(r));
        assert!(!reprendre(r) && !est_voulu(r) && shell(r).is_none() && raison(r).is_some(), "deux fois : c'est fini");
    }
    #[test]
    fn deux_ratees_et_c_est_fini() {
        let f = Faux::nouveau("rates");
        let r = f.0;
        activer(r, DEPART, &pc()).unwrap();
        compter(r);
        desarmer(r);
        assert!(ratee(r, "la barre manque"), "une seule fois : on réessaiera");
        assert!(armer(r));
        assert_eq!(compter(r), 1);
        desarmer(r);
        assert!(!ratee(r, "la barre manque"));
        assert!(!est_voulu(r) && !armer(r) && shell(r).is_none());
        assert_eq!(raison(r).as_deref(), Some("la barre manque"), "la raison reste, pour le dire");
        // Rallumé par la personne : le compte repart de zéro.
        activer(r, DEPART, &pc()).unwrap();
        assert!(raison(r).is_none() && compter(r) == 0);
    }
    #[test]
    fn une_reussite_efface_le_compte() {
        let f = Faux::nouveau("reussite");
        let r = f.0;
        activer(r, DEPART, &pc()).unwrap();
        compter(r);
        assert!(ratee(r, "x"));
        compter(r);
        reussie(r);
        assert!(compter(r) == 0 && raison(r).is_none());
    }
    #[test]
    fn une_installation_a_son_tour_une_fois() {
        let f = Faux::nouveau("finir");
        let r = f.0;
        assert!(!laisser_finir(r, None));
        assert!(laisser_finir(r, Some("a".into())) && !laisser_finir(r, Some("a".into())));
        assert!(laisser_finir(r, Some("a, b".into())), "une autre est arrivée");
        assert!(!laisser_finir(r, None) && laisser_finir(r, Some("a".into())));
    }
    #[test]
    fn une_seule_ouverture_par_session() {
        let f = Faux::nouveau("session");
        let r = f.0;
        assert!(commence(r, 7) && !commence(r, 7));
        assert!(marquer(r, w!("Armee"), 7), "chaque chose a sa marque");
        assert!(commence(r, 8), "la session suivante");
        let ici = ouvertures();
        assert!(ici.contains(&ouverture().unwrap()) && ici.len() <= 2);
    }
    /// Ce que Windows fait à la fermeture de la session : les marques d'une seule ouverture s'effacent.
    fn session_suivante(r: Racine) {
        assert!(unsafe { RegDeleteTreeW(r.0, SESSION) }.is_ok());
    }
    /// `Depart.exe` s'ouvre, puis plante, est arrêté ou se fige avant d'avoir retiré la valeur : sans ce contrôle, l'écran serait noir à chaque allumage.
    #[test]
    fn une_ouverture_oubliee_se_voit() {
        let f = Faux::nouveau("oubliee");
        let (r, ici) = (f.0, ouvertures());
        assert!(!oubliee(r, &ici), "jamais allumé");
        activer(r, DEPART, &pc()).unwrap();
        assert!(!oubliee(r, &ici), "allumé à l'instant : il servira la prochaine fois");
        session_suivante(r);
        assert!(est_arme(r) && oubliee(r, &ici), "la valeur a servi, et personne n'a rien fait");
        assert!(!oubliee(r, &[]), "sans savoir où l'on est, rien n'est conclu");
        // L'ouverture ordinaire : il prend la main, retire la valeur, puis la remet.
        assert!(commence(r, ici[0]) && !oubliee(r, &ici));
        desarmer(r);
        assert!(!oubliee(r, &ici));
        assert!(armer(r) && !oubliee(r, &ici));
        // Une autre session de Windows encore ouverte, ou un numéro d'avant : ce n'est pas celle-ci.
        session_suivante(r);
        assert!(commence(r, ici[0] ^ 1) && oubliee(r, &ici));
        noter_raison(r, OUBLIEE);
        assert!(revenir(r) && !oubliee(r, &ici) && shell(r).is_none());
        assert_eq!(raison(r).as_deref(), Some(OUBLIEE), "la raison reste, pour le dire");
    }
    /// Le planificateur peut mettre des secondes à répondre : rendre l'ouverture à Windows ne l'attend pas, et ne l'interroge même pas.
    #[test]
    fn rendre_la_valeur_n_attend_pas_le_planificateur() {
        use crate::veilleur::planificateur::{DEMANDES, MUET, TACHE};
        let f = Faux::nouveau("sans-attendre");
        let r = f.0;
        activer(r, DEPART, &pc()).unwrap();
        MUET.set(true);
        let avant = DEMANDES.get();
        assert!(rendre_la_valeur(r) && shell(r).is_none() && !est_voulu(r));
        assert_eq!(DEMANDES.get(), avant);
        assert!(veilleur_a_congedier(r), "la tâche est encore à retirer : c'est noté");
        congedier_le_veilleur(r);
        assert!(veilleur_a_congedier(r), "muet : une autre fois");
        // Muet, il n'est pas interrogé trois fois de suite : la personne attendrait pour rien.
        let avant = DEMANDES.get();
        assert_eq!(activer(r, DEPART, &pc()), Err(Refus::Veilleur));
        assert_eq!(DEMANDES.get() - avant, 2, "une question, puis un essai pour retirer la tâche");
        MUET.set(false);
        congedier_le_veilleur(r);
        assert!(!veilleur_a_congedier(r) && TACHE.with(|t| t.borrow().is_none()));
        // Rallumé entre-temps : la tâche n'est plus à retirer.
        activer(r, DEPART, &pc()).unwrap();
        congedier_le_veilleur(r);
        assert!(est_arme(r) && TACHE.with(|t| t.borrow().is_some()));
    }
    #[test]
    fn jamais_sans_le_veilleur() {
        use crate::veilleur::planificateur::{REFUSE, TACHE};
        let tache = || TACHE.with(|t| t.borrow().clone());
        let f = Faux::nouveau("veilleur");
        let r = f.0;
        REFUSE.set(true);
        assert_eq!(activer(r, DEPART, &pc()), Err(Refus::Veilleur), "pas de veilleur, pas de réglage");
        assert!(shell(r).is_none() && !est_voulu(r));
        REFUSE.set(false);
        activer(r, DEPART, &pc()).unwrap();
        assert_eq!(tache().as_deref(), Some(DEPART));
        // Le dossier déménage : lui aussi.
        activer(r, r"D:\Depart.exe", &pc()).unwrap();
        assert_eq!(tache().as_deref(), Some(r"D:\Depart.exe"));
        // Retirée par un outil de nettoyage : remise avant la valeur. Impossible : la valeur ne revient pas.
        TACHE.with(|t| t.borrow_mut().take());
        desarmer(r);
        REFUSE.set(true);
        assert!(!armer(r) && shell(r).is_none());
        REFUSE.set(false);
        assert!(armer(r) && tache().is_some());
        // Windows refuse de la retirer : l'ouverture est rendue quand même, et c'est réessayé.
        REFUSE.set(true);
        assert!(revenir(r) && shell(r).is_none() && tache().is_some());
        REFUSE.set(false);
        assert!(revenir(r) && tache().is_none() && r.note(w!("Veilleur")).is_none());
    }
    #[test]
    fn eteint_par_la_personne_la_raison_s_efface() {
        let f = Faux::nouveau("raison");
        let r = f.0;
        activer(r, DEPART, &pc()).unwrap();
        compter(r);
        ratee(r, "la barre manque");
        assert!(est_voulu(r) && raison(r).is_some());
        assert!(eteindre(r) && raison(r).is_none());
    }
    #[test]
    fn laissee_a_l_explorateur_n_est_pas_un_rate() {
        let f = Faux::nouveau("exprès");
        let r = f.0;
        activer(r, DEPART, &pc()).unwrap();
        for _ in 0..5 {
            compter(r);
            ne_pas_compter(r);
        }
        assert_eq!(rates(r), 0);
        compter(r);
        compter(r);
        ne_pas_compter(r);
        assert_eq!(rates(r), 1, "celui d'avant compte toujours");
    }
    #[test]
    fn la_garde_ouvre_l_explorateur_et_le_dit() {
        let g = garde(DEPART, "--arme");
        assert!(g.contains("explorer.exe & exit 77") && g.contains("--travail --arme"));
        assert!(!g.contains("reg"), "elle n'écrit rien");
        // Jouée pour de vrai, sans l'Explorateur : un programme qui finit mal, un programme absent, un programme qui finit bien.
        for (programme, voulu) in [("where.exe", EXPLORATEUR_OUVERT), ("rien-de-tel.exe", EXPLORATEUR_OUVERT), ("cmd.exe", 0)] {
            use std::os::windows::process::CommandExt;
            let (s32, nul) = (std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32"), std::process::Stdio::null);
            let l = garde(&s32.join(programme).to_string_lossy(), "--arme").replace("start %SystemRoot%\\explorer.exe", "cd .");
            assert!(!l.contains("explorer"));
            let c = std::process::Command::new(s32.join("cmd.exe")).raw_arg(l).stdin(nul()).stdout(nul()).stderr(nul()).creation_flags(CREATE_NO_WINDOW.0).status().unwrap();
            assert_eq!(c.code(), Some(voulu), "{programme}");
        }
        assert_eq!(programme_de(&ligne(DEPART)).as_deref(), Some(DEPART));
    }
}
