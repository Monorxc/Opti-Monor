//! Compte les images par seconde d'un jeu avec le suivi de Windows (ETW), comme PresentMon : rien n'est lu ni ajouté dans le jeu. Mêmes règles que Fps.cs de la 1.11.3.
//!
//! La mesure commence quand un autre programme qui affiche des images reste devant, et s'arrête s'il ne l'est plus. Les étapes, puis la fin, sont des listes :
//!   `["Attente", secondes]` | `["Jeu", nom]` | `["Mesure", secondes]`, puis `["Resultat", moyenne, 1 %, 0,1 %, images, incertitude]` | `["Arret", raison]` | `["Erreur", texte]`
//!
//! Windows réserve ce suivi aux administrateurs et au groupe « Utilisateurs du journal de performances ». Pendant un essai, rien n'est ouvert : tout est joué d'avance.
use crate::donnees::{lire_psd1, liste, mot, Dossier};
use crate::pc::{self, Rendu};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowExW, GetForegroundWindow, GetWindowThreadProcessId};

/// En secondes.
const DUREE: u64 = 60;
pub const ATTENTE: u64 = 10;

// ------------------------------------------------------------------- Calculs ------

/// `temps` : les moments où chaque image a été affichée, en dixièmes de microseconde. Rend la moyenne, le 1 % et le 0,1 % les plus lents, et l'incertitude en %.
fn resumer(mut t: Vec<i64>) -> Option<[f64; 4]> {
    if t.len() < 100 {
        return None;
    }
    t.sort_unstable();
    let duree = (t[t.len() - 1] - t[0]) as f64 / 1e7;
    if duree <= 0.0 {
        return None;
    }
    let mut ecarts: Vec<f64> = t.windows(2).map(|x| (x[1] - x[0]) as f64 / 1e7).collect();
    ecarts.sort_by(|a, b| b.total_cmp(a));
    let pires = |part: f64| {
        let n = ((ecarts.len() as f64 * part).round_ties_even() as usize).max(1);
        n as f64 / ecarts[..n].iter().sum::<f64>()
    };
    Some([ecarts.len() as f64 / duree, pires(0.01), pires(0.001), incertitude(&t, duree)])
}
/// La mesure est coupée en six : plus les morceaux diffèrent, moins la moyenne est sûre.
fn incertitude(t: &[i64], duree: f64) -> f64 {
    const N: usize = 6;
    let mut parts = [0f64; N];
    for x in t {
        parts[(((x - t[0]) as f64 / 1e7 / duree * N as f64) as usize).min(N - 1)] += 1.0;
    }
    let m = parts.iter().sum::<f64>() / N as f64;
    100.0 * (parts.iter().map(|p| (p - m) * (p - m)).sum::<f64>() / (N - 1) as f64 / N as f64).sqrt() / m
}

// ----------------------------------------------------------------- Images vues ------

const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9); // Direct3D 10, 11 et 12
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
const NOYAU: GUID = GUID::from_u128(0x802ec45a_1e99_4b83_9920_87c98277ba9d); // tout le reste : Vulkan et OpenGL

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Source {
    Dxgi,
    D3d9,
    Noyau,
}
/// Programme, moyen d'affichage, surface : les moments de chaque image.
#[derive(Default)]
struct Vues(HashMap<(u32, Source, u64), Vec<i64>>);
impl Vues {
    /// # Safety
    /// `e` vient de Windows : ses données ont la taille annoncée.
    unsafe fn recevoir(&mut self, e: &EVENT_RECORD) {
        let (h, id) = (&e.EventHeader, e.EventHeader.EventDescriptor.Id);
        let source = match h.ProviderId {
            NOYAU if id == 184 => Source::Noyau,
            DXGI if id == 42 || id == 55 => Source::Dxgi,
            D3D9 if id == 1 => Source::D3d9,
            _ => return,
        };
        let mut surface = 0;
        if source != Source::Noyau {
            // Surface puis options : une adresse fait 4 octets dans un jeu 32 bits.
            let adresse = if h.Flags as u32 & EVENT_HEADER_FLAG_32_BIT_HEADER != 0 { 4 } else { 8 };
            if (e.UserDataLength as usize) < adresse + 4 || e.UserData.is_null() {
                return;
            }
            let d = unsafe { std::slice::from_raw_parts(e.UserData as *const u8, adresse + 4) };
            let mut s = [0u8; 8];
            s[..adresse].copy_from_slice(&d[..adresse]);
            surface = u64::from_le_bytes(s);
            // Un essai (DXGI_PRESENT_TEST), pas une image.
            if source == Source::Dxgi && d[adresse] & 1 != 0 {
                return;
            }
        }
        self.0.entry((h.ProcessId, source, surface)).or_default().push(h.TimeStamp);
    }
    fn oublier(&mut self, avant: i64) {
        self.0.values_mut().for_each(|v| v.retain(|t| *t >= avant));
    }
    /// Celles d'un programme entre deux moments. Un jeu peut dessiner sur plusieurs surfaces : on garde la plus active.
    /// Le noyau voit aussi celles de Direct3D : il ne sert que si Direct3D n'a presque rien dit, donc pour Vulkan et OpenGL.
    fn images(&self, programme: u32, debut: i64, fin: i64) -> Vec<i64> {
        let plus = |noyau: bool| {
            let siennes = self.0.iter().filter(|(k, _)| k.0 == programme && (k.1 == Source::Noyau) == noyau);
            siennes.map(|(_, v)| v.iter().copied().filter(|t| (debut..=fin).contains(t)).collect::<Vec<_>>()).max_by_key(Vec::len).unwrap_or_default()
        };
        let (direct, noyau) = (plus(false), plus(true));
        if direct.len() * 2 >= noyau.len() { direct } else { noyau }
    }
}

// ----------------------------------------------------------- Le suivi de Windows ------

/// Ce que Windows livre pendant la séance ouverte.
static VUES: Mutex<Option<Vues>> = Mutex::new(None);
/// Une séance est ouverte dans ce programme : la fermer avant de partir, sinon Windows la garde jusqu'au redémarrage.
static OUVERTE: AtomicBool = AtomicBool::new(false);
fn vues<R>(f: impl FnOnce(&mut Vues) -> R) -> R {
    f(VUES.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}
unsafe extern "system" fn recevoir(e: *mut EVENT_RECORD) {
    if let Some(e) = unsafe { e.as_ref() } {
        vues(|v| unsafe { v.recevoir(e) });
    }
}

const NOM: PCWSTR = w!("Opti Monor FPS");
/// EVENT_TRACE_PROPERTIES, puis la place pour son nom.
#[repr(C)]
struct Proprietes(EVENT_TRACE_PROPERTIES, [u16; 128]);
impl Proprietes {
    fn nouvelles() -> Proprietes {
        let mut p = Proprietes(EVENT_TRACE_PROPERTIES::default(), [0; 128]);
        p.0.Wnode.BufferSize = size_of::<Proprietes>() as u32;
        p.0.Wnode.ClientContext = 1; // horloge précise
        p.0.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
        p.0.BufferSize = 64; // en Ko
        (p.0.MinimumBuffers, p.0.MaximumBuffers) = (16, 128);
        p.0.LogFileMode = EVENT_TRACE_REAL_TIME_MODE; // sans fichier
        p.0.FlushTimer = 1; // livré chaque seconde
        p.0.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
        p
    }
}
struct Seance {
    seance: CONTROLTRACE_HANDLE,
    lecture: PROCESSTRACE_HANDLE,
    fil: Option<std::thread::JoinHandle<()>>,
}
fn verifier(r: WIN32_ERROR) -> std::result::Result<(), WIN32_ERROR> {
    if r == ERROR_SUCCESS { Ok(()) } else { Err(r) }
}
impl Seance {
    fn ouvrir() -> std::result::Result<Seance, WIN32_ERROR> {
        vues(|v| v.0.clear());
        let mut s = Seance { seance: CONTROLTRACE_HANDLE::default(), lecture: PROCESSTRACE_HANDLE::default(), fil: None };
        unsafe {
            let demarrer = |h: &mut CONTROLTRACE_HANDLE| StartTraceW(h, NOM, &mut Proprietes::nouvelles().0);
            let mut code = demarrer(&mut s.seance);
            // Restée ouverte après un arrêt brutal.
            if code == ERROR_ALREADY_EXISTS {
                let _ = ControlTraceW(CONTROLTRACE_HANDLE::default(), NOM, &mut Proprietes::nouvelles().0, EVENT_TRACE_CONTROL_STOP);
                code = demarrer(&mut s.seance);
            }
            if code != ERROR_SUCCESS {
                s.seance = CONTROLTRACE_HANDLE::default();
                return Err(code);
            }
            OUVERTE.store(true, Ordering::SeqCst);
            s.suivre(&DXGI, 0x8000_0000_0000_0002, &[42, 55])?;
            s.suivre(&D3D9, 0x8000_0000_0000_0002, &[1])?;
            s.suivre(&NOYAU, 0x800_0001, &[184])?; // sans son mot-clé « Performance », qui peut ralentir le PC sur certaines versions de Windows
            let mut nom: Vec<u16> = NOM.as_wide().iter().copied().chain([0]).collect();
            let mut journal = EVENT_TRACE_LOGFILEW { LoggerName: PWSTR(nom.as_mut_ptr()), ..Default::default() };
            journal.Anonymous1.ProcessTraceMode = PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
            journal.Anonymous2.EventRecordCallback = Some(recevoir);
            let lecture = OpenTraceW(&mut journal);
            if lecture.Value == u64::MAX {
                return Err(GetLastError());
            }
            s.lecture = lecture;
            s.fil = Some(std::thread::spawn(move || {
                let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
                let _ = ProcessTrace(&[lecture], None, None);
            }));
        }
        Ok(s)
    }
    /// Demande à Windows ces événements-là, et rien d'autre.
    fn suivre(&self, fournisseur: &GUID, mots: u64, numeros: &[u16]) -> std::result::Result<(), WIN32_ERROR> {
        // EVENT_FILTER_EVENT_ID : garder, nombre, numéros.
        let mut liste = vec![1u16, numeros.len() as u16];
        liste.extend(numeros);
        let mut filtre = EVENT_FILTER_DESCRIPTOR { Ptr: liste.as_ptr() as u64, Size: 2 * liste.len() as u32, Type: EVENT_FILTER_TYPE_EVENT_ID };
        let options = ENABLE_TRACE_PARAMETERS { Version: ENABLE_TRACE_PARAMETERS_VERSION_2, EnableFilterDesc: &mut filtre, FilterDescCount: 1, ..Default::default() };
        verifier(unsafe { EnableTraceEx2(self.seance, fournisseur, EVENT_CONTROL_CODE_ENABLE_PROVIDER.0, 4, mots, mots, 0, Some(&options)) })
    }
    /// Windows garde les dernières images un moment : on les réclame, puis on leur laisse le temps d'arriver.
    fn livrer(&self) {
        let _ = unsafe { ControlTraceW(self.seance, PCWSTR::null(), &mut Proprietes::nouvelles().0, EVENT_TRACE_CONTROL_FLUSH) };
        std::thread::sleep(Duration::from_millis(1500));
    }
}
impl Drop for Seance {
    fn drop(&mut self) {
        unsafe {
            if self.seance.Value != 0 {
                let _ = ControlTraceW(self.seance, PCWSTR::null(), &mut Proprietes::nouvelles().0, EVENT_TRACE_CONTROL_STOP);
            }
            if self.lecture.Value != 0 {
                let _ = CloseTrace(self.lecture);
            }
        }
        // Windows rend la main au fil dès que la séance est fermée ; on ne l'attend pas plus de deux secondes.
        if let Some(f) = self.fil.take() {
            let debut = Instant::now();
            while !f.is_finished() && debut.elapsed() < Duration::from_secs(2) {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        OUVERTE.store(false, Ordering::SeqCst);
    }
}
/// Windows laisse-t-il ce compte mesurer sans autorisation ? À demander à part.
pub fn libre() -> bool {
    if pc::a_blanc() { faux()[0] != "droits" } else { Seance::ouvrir().is_ok() }
}

// ------------------------------------------------------------------- La mesure ------

/// Le moment présent, comme Windows date les images.
fn maintenant() -> i64 {
    const DEPUIS_1601: i64 = 116_444_736_000_000_000;
    DEPUIS_1601 + SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| (d.as_nanos() / 100) as i64)
}
/// Le programme qui est devant. Un jeu du Microsoft Store peut vivre dans une fenêtre de Windows : c'est celle qu'elle contient qui compte.
fn devant() -> u32 {
    unsafe {
        let f = GetForegroundWindow();
        if f.is_invalid() {
            return 0;
        }
        let dedans = FindWindowExW(Some(f), None, w!("Windows.UI.Core.CoreWindow"), None).unwrap_or(f);
        let mut p = 0;
        GetWindowThreadProcessId(dedans, Some(&mut p));
        p
    }
}
/// Le chemin d'un programme encore ouvert.
fn chemin(programme: u32) -> Option<String> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, programme).ok()?; // le droit le plus faible : lire son nom
        let (mut fin, mut texte, mut n) = (0, [0u16; 1024], 1024);
        let ok = GetExitCodeProcess(h, &mut fin).is_ok() && fin == STILL_ACTIVE.0 as u32 && QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(texte.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| String::from_utf16_lossy(&texte[..n as usize]))
    }
}
/// Des notes l'une après l'autre : hauteur en Hz, durée en millisecondes.
fn sonner(notes: &'static [(u32, u32)]) {
    windows::core::link!("kernel32.dll" "system" fn Beep(hauteur: u32, duree: u32) -> BOOL);
    static TOUR: Mutex<()> = Mutex::new(());
    std::thread::spawn(move || {
        let _tour = TOUR.lock();
        for (hauteur, duree) in notes {
            let _ = unsafe { Beep(*hauteur, *duree) };
        }
    });
}

/// De quoi arrêter une mesure : l'autre programme, avec ses droits, regarde si ce fichier existe.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Demande {
    parent: u32,
    pub numero: u32,
}
impl Demande {
    pub fn nouvelle() -> Demande {
        static NUMERO: AtomicU32 = AtomicU32::new(1);
        Demande { parent: std::process::id(), numero: NUMERO.fetch_add(1, Ordering::Relaxed) }
    }
    /// Celle de ce numéro, faite par ce programme.
    pub fn numero(numero: u32) -> Demande {
        Demande { parent: std::process::id(), numero }
    }
    pub fn json(&self) -> Value {
        json!([self.parent, self.numero])
    }
    /// Seulement deux nombres : rien de ce qui est demandé ne peut désigner un autre fichier ni un programme.
    fn de(v: &Value) -> Option<Demande> {
        let n = |i: usize| v[i].as_u64().and_then(|n| u32::try_from(n).ok());
        Some(Demande { parent: n(0)?, numero: n(1)? })
    }
    fn fichier(&self, d: &Dossier) -> PathBuf {
        d.donnee(&format!("fps-arret-{}-{}.txt", self.parent, self.numero))
    }
    pub fn arreter(&self, d: &Dossier) {
        let _ = std::fs::write(self.fichier(d), "");
    }
    pub fn ranger(&self, d: &Dossier) {
        let _ = std::fs::remove_file(self.fichier(d));
    }
    /// Annulée, ou Opti Monor n'est plus là.
    fn finie(&self, d: &Dossier) -> bool {
        self.fichier(d).exists() || chemin(self.parent).is_none()
    }
}
/// Avant de fermer Opti Monor : laisse à la mesure faite ici même le temps de fermer son suivi.
pub fn laisser_finir() {
    let debut = Instant::now();
    while OUVERTE.load(Ordering::SeqCst) && debut.elapsed() < Duration::from_secs(2) {
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Mesure le jeu. Avec l'autorisation de Windows, ou sans si `libre`.
pub fn mesurer(v: &Value, d: &Dossier, dire: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let m = Demande::de(v).ok_or("demande illisible")?;
    let r = if pc::a_blanc() { jouer(&m, d, dire) } else { vraie(&m, d, dire) };
    m.ranger(d);
    Ok(r)
}
fn arret(raison: &str) -> Value {
    json!(["Arret", raison])
}
fn vraie(m: &Demande, d: &Dossier, dire: &mut dyn FnMut(Value)) -> Value {
    let seance = match Seance::ouvrir() {
        Ok(s) => s,
        Err(ERROR_ACCESS_DENIED) => return json!(["Erreur", "acces"]),
        Err(e) => return json!(["Erreur", Error::from(e.to_hresult()).message()]),
    };
    let jeu = match attendre(m, d, dire) {
        Ok(p) => p,
        Err(raison) => return arret(raison),
    };
    vues(|v| v.oublier(i64::MAX));
    sonner(&[(880, 350)]);
    let (depart, debut) = (Instant::now(), maintenant());
    let duree = Duration::from_secs(DUREE);
    let (mut dit, mut perdu) = (None::<Instant>, None::<Instant>);
    while depart.elapsed() < duree {
        if m.finie(d) {
            return arret("annulee");
        }
        if devant() == jeu {
            perdu = None;
        } else if perdu.get_or_insert_with(Instant::now).elapsed() > Duration::from_millis(1500) {
            sonner(&[(220, 500)]);
            std::thread::sleep(Duration::from_millis(600));
            return arret("quitte");
        }
        if dit.is_none_or(|x| x.elapsed() >= Duration::from_secs(1)) {
            dit = Some(Instant::now());
            dire(json!(["Mesure", (duree.saturating_sub(depart.elapsed())).as_secs_f64().ceil() as u64]));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let fin = maintenant();
    sonner(&[(880, 150), (1175, 250)]);
    seance.livrer();
    let images = vues(|v| v.images(jeu, debut, fin));
    let n = images.len();
    resumer(images).map_or_else(|| arret("images"), |r| json!(["Resultat", r[0], r[1], r[2], n, r[3]]))
}
/// Le programme à mesurer : un autre qu'Opti Monor, qui affiche des images et reste devant assez longtemps pour s'y installer.
fn attendre(m: &Demande, d: &Dossier, dire: &mut dyn FnMut(Value)) -> std::result::Result<u32, &'static str> {
    let debut = Instant::now();
    let (mut vu, mut depuis, mut dit) = (0, debut, None::<Instant>);
    while debut.elapsed() < Duration::from_secs(180) {
        if m.finie(d) {
            return Err("annulee");
        }
        let p = devant();
        let passe = maintenant() - 50_000_000; // Windows livre les images par paquets, parfois 2 secondes après
        if p == 0 || p == m.parent || vues(|v| v.images(p, passe, i64::MAX).len()) < 40 {
            vu = 0;
        } else if p != vu {
            (vu, depuis) = (p, Instant::now());
            sonner(&[(440, 120)]);
            dire(json!(["Jeu", nom_jeu(d, &chemin(p).unwrap_or_default())]));
        } else if depuis.elapsed() >= Duration::from_secs(ATTENTE) {
            return Ok(vu);
        }
        if dit.is_none_or(|x| x.elapsed() >= Duration::from_secs(1)) {
            dit = Some(Instant::now());
            dire(json!(["Attente", if vu == 0 { 0 } else { ATTENTE.saturating_sub(depuis.elapsed().as_secs()).max(1) }]));
            if vu == 0 {
                vues(|v| v.oublier(passe));
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Err("attente")
}

/// Pendant un essai, la mesure est jouée d'avance. `faux-fps.json`, à côté du programme d'essai, donne ses lignes ; un nombre seul est une attente en millisecondes, et « droits » en premier fait comme si Windows voulait son autorisation.
fn faux() -> Value {
    let f = std::env::current_exe().map(|x| x.with_file_name("faux-fps.json")).ok();
    f.and_then(|f| crate::donnees::lire_json(&f)).unwrap_or_else(|| {
        json!([["Attente", 0], 300, ["Jeu", "C:\\Jeux\\Mon_Jeu-Win64-Shipping.exe"], ["Attente", 7], 300, ["Mesure", 60], 300, ["Mesure", 1], 300, ["Resultat", 187.42, 120.5, 80.25, 11245, 0.8]])
    })
}
fn jouer(m: &Demande, d: &Dossier, dire: &mut dyn FnMut(Value)) -> Value {
    for x in liste(&faux()).into_iter().filter(|x| !x.is_string()) {
        if let Some(ms) = x.as_u64() {
            let debut = Instant::now();
            while debut.elapsed() < Duration::from_millis(ms) {
                if m.finie(d) {
                    return arret("annulee");
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        } else if matches!(x[0].as_str(), Some("Resultat" | "Arret" | "Erreur")) {
            return x.clone();
        } else if x[0] == "Jeu" {
            dire(json!(["Jeu", nom_jeu(d, &mot(&x[1]))]));
        } else {
            dire(x.clone());
        }
    }
    arret("attente")
}

// --------------------------------------------------------------- Le nom du jeu ------

/// `motif` : un chemin où * remplace n'importe quoi. Sans tenir compte des majuscules.
fn ressemble(chemin: &str, motif: &str) -> bool {
    let (c, motif) = (chemin.to_lowercase(), motif.to_lowercase());
    let v: Vec<&str> = motif.split('*').collect();
    let [premier, milieu @ .., dernier] = v.as_slice() else { return c == motif };
    let Some(mut reste) = c.strip_prefix(premier) else { return false };
    for m in milieu {
        match reste.find(m) {
            Some(i) => reste = &reste[i + m.len()..],
            None => return false,
        }
    }
    reste.ends_with(dernier)
}
/// Les repères de Jeux.psd1 sont des expressions simples : des morceaux de chemin séparés par « | », où « \ » protège le signe d'après.
fn contient(chemin: &str, repere: &str) -> bool {
    let c = chemin.to_lowercase();
    repere.split('|').any(|r| {
        let (mut net, mut lettres) = (String::new(), r.chars());
        while let Some(x) = lettres.next() {
            net.extend(if x == '\\' { lettres.next() } else { Some(x) });
        }
        !net.is_empty() && c.contains(&net.to_lowercase())
    })
}
/// Le nom d'un jeu connu d'Opti Monor, sinon celui que donne son programme.
fn nom_jeu(d: &Dossier, exe: &str) -> String {
    let connu = |j: &&Value| !mot(&j["Motif"]).is_empty() && ressemble(exe, &mot(&j["Motif"]));
    if let Some(j) = liste(&d.lire("jeux.json")["Trouves"]).into_iter().find(connu) {
        return mot(&j["Nom"]);
    }
    if let Some(n) = liste(&lire_psd1(&d.0.join("Application\\Jeux.psd1"))["Noms"]).into_iter().find(|n| contient(exe, &mot(&n["Dans"]))) {
        return mot(&n["Nom"]);
    }
    let fichier = Path::new(exe);
    let seul = fichier.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    if !fichier.exists() {
        return seul;
    }
    for quoi in ["ProductName", "FileDescription"] {
        let nom = crate::systeme::fiche_fichier(fichier, quoi).unwrap_or_default();
        let bas = nom.to_lowercase();
        if nom.trim().chars().count() > 2 && !["bootstrappackagedgame", "unreal", "unity", "platform"].iter().any(|x| bas.contains(x)) && !bas.ends_with("launcher") {
            return nom.trim().into();
        }
    }
    sans_moteur(&seul)
}
/// Le nom du programme, sans ce que les moteurs de jeu y ajoutent.
fn sans_moteur(nom: &str) -> String {
    let coupe = ["Client-Win64-Shipping", "-Win64-Shipping", "-WinGDK-Shipping", "Bootstrapper", "_x64", "_64", "64"].iter().find_map(|f| {
        let i = nom.len().checked_sub(f.len())?;
        nom.get(i..)?.eq_ignore_ascii_case(f).then(|| &nom[..i])
    });
    coupe.unwrap_or(nom).split(['_', '-']).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" ").trim().into()
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Les écarts entre les images, en millisecondes.
    fn calcul(ecarts: &[f64]) -> Option<[f64; 4]> {
        let mut x = 133_000_000_000_000_000i64;
        let mut t = vec![x];
        for e in ecarts {
            x += (e * 10_000.0) as i64;
            t.push(x);
        }
        resumer(t).map(|r| r.map(|n| (n * 100.0).round() / 100.0))
    }
    #[test]
    fn calculs() {
        assert_eq!(calcul(&[10.0; 1200]), Some([100.0, 100.0, 100.0, 0.08]));
        // 1000 images : 990 à 10 ms, 9 à 20 ms, 1 à 60 ms. Moyenne : 1000 / 10,14 s. 1 % : (9 x 20 + 60) / 10 = 24 ms. 0,1 % : 60 ms.
        let saccades = [vec![10.0; 500], vec![20.0; 9], vec![60.0], vec![10.0; 490]].concat();
        assert_eq!(calcul(&saccades).unwrap()[..3], [98.62, 41.67, 16.67]);
        assert!(calcul(&[vec![10.0; 600], vec![20.0; 300]].concat()).unwrap()[3] > 10.0, "rythme qui change en route");
        assert_eq!(calcul(&[10.0; 50]), None);
    }
    /// Les places que la 1.11.3 lisait et écrivait octet par octet.
    #[test]
    fn les_structures_de_windows() {
        use std::mem::offset_of;
        assert_eq!((size_of::<EVENT_TRACE_PROPERTIES>(), offset_of!(EVENT_TRACE_PROPERTIES, LoggerNameOffset), offset_of!(EVENT_TRACE_PROPERTIES, LogFileMode)), (120, 116, 64));
        assert_eq!((size_of::<EVENT_TRACE_LOGFILEW>(), offset_of!(EVENT_TRACE_LOGFILEW, LoggerName), offset_of!(EVENT_TRACE_LOGFILEW, Anonymous1), offset_of!(EVENT_TRACE_LOGFILEW, Anonymous2)), (448, 8, 28, 424));
        assert_eq!((offset_of!(EVENT_RECORD, UserDataLength), offset_of!(EVENT_RECORD, UserData)), (86, 96));
        assert_eq!((size_of::<ENABLE_TRACE_PARAMETERS>(), offset_of!(ENABLE_TRACE_PARAMETERS, EnableFilterDesc), offset_of!(ENABLE_TRACE_PARAMETERS, FilterDescCount)), (48, 32, 40));
        assert_eq!((size_of::<EVENT_FILTER_DESCRIPTOR>(), size_of::<Proprietes>()), (16, 376));
        assert_eq!(EVENT_FILTER_TYPE_EVENT_ID, 0x8000_0200);
    }
    #[test]
    fn ce_qui_compte_comme_une_image() {
        let mut v = Vues::default();
        let mut voir = |fournisseur: GUID, id: u16, programme: u32, temps: i64, donnees: &[u8], drapeaux: u16| {
            let mut e = EVENT_RECORD::default();
            (e.EventHeader.ProviderId, e.EventHeader.EventDescriptor.Id, e.EventHeader.ProcessId, e.EventHeader.TimeStamp, e.EventHeader.Flags) = (fournisseur, id, programme, temps, drapeaux);
            (e.UserDataLength, e.UserData) = (donnees.len() as u16, donnees.as_ptr() as *mut _);
            unsafe { v.recevoir(&e) };
        };
        let surface = |n: u8, options: u8| [n, 0, 0, 0, 0, 0, 0, 0, options, 0, 0, 0];
        for i in 0..10 {
            voir(DXGI, 42, 7, i, &surface(1, 0), 0);
            voir(NOYAU, 184, 7, i, &[], 0);
            voir(NOYAU, 184, 8, i, &[], 0);
        }
        voir(DXGI, 42, 7, 3, &surface(2, 0), 0); // une autre surface, moins active
        voir(DXGI, 42, 7, 4, &surface(1, 1), 0); // un essai
        voir(DXGI, 43, 7, 4, &surface(1, 0), 0); // un autre événement
        voir(DXGI, 42, 7, 4, &[0; 5], 0); // trop court
        voir(D3D9, 1, 9, 5, &[1, 0, 0, 0, 0, 0, 0, 0], 0x20); // un jeu 32 bits
        voir(DXGI, 42, 8, 5, &surface(1, 0), 0); // Vulkan : Direct3D n'a presque rien dit
        assert_eq!(v.images(7, 0, 100).len(), 10);
        assert_eq!(v.images(7, 2, 5), [2, 3, 4, 5]);
        assert_eq!((v.images(8, 0, 100).len(), v.images(9, 0, 100).len(), v.images(1, 0, 100).len()), (10, 1, 0));
        v.oublier(8);
        assert_eq!(v.images(7, 0, 100), [8, 9]);
    }
    #[test]
    fn noms() {
        assert!(ressemble("C:\\Jeux\\Fortnite\\Binaries\\F.exe", "c:\\jeux\\fortnite\\*"));
        assert!(ressemble("C:\\R\\version-12\\R.exe", "C:\\R\\*\\R.exe") && !ressemble("C:\\R\\v\\S.exe", "C:\\R\\*\\R.exe"));
        assert!(!ressemble("C:\\Jeux [a]\\x", "C:\\Jeux a\\*") && ressemble("C:\\Jeux [a]\\x", "C:\\Jeux [a]\\*"));
        assert!(contient("C:\\Users\\x\\.lunarclient\\jre\\javaw.exe", "\\\\\\.lunarclient\\\\"));
        assert!(contient("C:\\MINECRAFT\\javaw.exe", "minecraft|\\\\\\.tlauncher\\\\") && !contient("C:\\a.exe", "minecraft|\\\\\\.tlauncher\\\\"));
        for (a, b) in [("Mon_Jeu-Win64-Shipping", "Mon Jeu"), ("SandfallClient-Win64-Shipping", "Sandfall"), ("jeu_x64", "jeu"), ("Halo-WinGDK-Shipping", "Halo"), ("é", "é"), ("Celeste", "Celeste")] {
            assert_eq!(sans_moteur(a), b);
        }
        assert_eq!(nom_jeu(&Dossier(std::env::temp_dir().join("opti-rust-sans")), "C:\\rien\\Mon_Jeu-Win64-Shipping.exe"), "Mon_Jeu-Win64-Shipping", "un programme introuvable : son nom tel quel");
    }
    #[test]
    fn annuler() {
        let d = Dossier(std::env::temp_dir().join(format!("opti-rust-fps-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("x").parent().unwrap()).unwrap();
        let m = Demande::nouvelle();
        assert_eq!(Demande::de(&m.json()), Some(m));
        assert!(Demande::de(&json!(["..\\x", 1])).is_none() && Demande::de(&json!([1, -1])).is_none());
        assert!(!m.finie(&d), "Opti Monor est ouvert");
        m.arreter(&d);
        assert!(m.finie(&d));
        assert_eq!(jouer(&m, &d, &mut |_| {}), arret("annulee"));
        m.ranger(&d);
        assert!(!m.finie(&d) && Demande { parent: 3, numero: 1 }.finie(&d));
        std::fs::remove_dir_all(&d.0).unwrap();
    }
}
