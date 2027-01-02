//! Ce que ce PC a de particulier, et ce qu'il vaut mieux y régler. Même logique qu'Adaptation.ps1.
//! Aussi : reconnaître un dossier qui arrive d'un autre PC ou d'un autre compte, et un dossier où rien ne peut être gardé.
use crate::donnees::*;
use crate::etat::{Etat, Page};
use crate::langue::{t, tf};
use crate::moteur::{coupe_ailleurs, Lu, Reglage, Reglages, Voulu};
use crate::pc;
use serde_json::json;
use std::path::Path;

/// Ce que Windows dit du PC, sans autorisation. Ce qui n'a pas pu être lu laisse le conseil général.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Materiel {
    pub portable: bool,
    pub coeurs: i64,
    /// En Go.
    pub memoire: i64,
    pub edition: String,
    /// « HDD », « SSD » ou rien : le disque où est Windows.
    pub disque: String,
    pub wifi: bool,
    pub en_wifi: bool,
    pub bluetooth: bool,
    /// Appareils Bluetooth déjà associés.
    pub associes: usize,
    /// Sans celles qui n'écrivent que des fichiers.
    pub imprimantes: Vec<String>,
    pub lecteurs_reseau: usize,
    /// Le Bureau à distance est autorisé.
    pub distance: bool,
    /// Ce qui a besoin de la virtualisation.
    pub machines: Vec<String>,
}
const CLASSES: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class";

/// Une demi-seconde : à lancer à part.
pub fn lire_materiel() -> Materiel {
    let nombre = |v: Vec<serde_json::Map<String, Value>>, k: &str| v.iter().filter_map(|x| mot(x.get(k)?).parse::<i64>().ok()).sum::<i64>();
    let wmi = |q: &str| pc::wmi("root\\cimv2", q).unwrap_or_default();
    let mut m = std::thread::scope(|s| {
        let systeme = s.spawn(|| wmi("SELECT PCSystemType, TotalPhysicalMemory FROM Win32_ComputerSystem"));
        let coeurs = s.spawn(|| nombre(wmi("SELECT NumberOfCores FROM Win32_Processor"), "NumberOfCores"));
        let barrettes = s.spawn(|| nombre(wmi("SELECT Capacity FROM Win32_PhysicalMemory"), "Capacity"));
        let disque = s.spawn(disque_de_windows);
        let systeme = systeme.join().unwrap_or_default();
        let barrettes = barrettes.join().unwrap_or(0);
        let octets = if barrettes > 0 { barrettes } else { nombre(systeme.clone(), "TotalPhysicalMemory") };
        Materiel {
            portable: matches!(nombre(systeme, "PCSystemType"), 2 | 8),
            coeurs: coeurs.join().unwrap_or(0),
            memoire: (octets as f64 / (1u64 << 30) as f64).round() as i64,
            disque: disque.join().unwrap_or_default(),
            ..Default::default()
        }
    });
    m.edition = pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion", "EditionID");
    let (ici, connecte) = sans_fil();
    // Le registre garde aussi une carte débranchée ou coupée : « absente » veut donc dire qu'il n'y en a jamais eu.
    let fiches = |classe: &str| -> Vec<String> { let c = format!("{CLASSES}\\{classe}"); pc::cles(&c).into_iter().filter(|x| x.starts_with('0')).map(|x| format!("{c}\\{x}")).collect() };
    m.wifi = ici || fiches("{4d36e972-e325-11ce-bfc1-08002be10318}").iter().any(|c| pc::lire_nombre(c, "*PhysicalMediaType") == Some(9) || pc::lire_nombre(c, "*IfType") == Some(71));
    m.en_wifi = connecte;
    m.bluetooth = !fiches("{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}").is_empty();
    m.associes = pc::cles("HKLM:\\SYSTEM\\CurrentControlSet\\Services\\BTHPORT\\Parameters\\Devices").len();
    m.imprimantes = imprimantes();
    m.lecteurs_reseau = pc::cles("HKCU:\\Network").len();
    m.distance = pc::lire_nombre("HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Terminal Server", "fDenyTSConnections") == Some(0);
    if !pc::cles("HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss").is_empty() {
        m.machines.push("WSL".into());
    }
    if Path::new(&pc::etendre("%ProgramFiles%\\Docker\\Docker")).is_dir() {
        m.machines.push("Docker".into());
    }
    m
}
fn disque_de_windows() -> String {
    let espace = "root\\Microsoft\\Windows\\Storage";
    let lettre = std::env::var("SystemDrive").unwrap_or_default().chars().next().unwrap_or('C');
    let lire = |q: &str| pc::wmi(espace, q).unwrap_or_default();
    // Une lettre seule : Windows la donne comme un nombre, ou comme un texte.
    let ici = |v: &Value| v.as_i64() == Some(lettre as i64) || mot(v).chars().next() == Some(lettre);
    let Some(numero) = lire("SELECT DiskNumber, DriveLetter FROM MSFT_Partition").iter().find(|p| p.get("DriveLetter").is_some_and(ici)).and_then(|p| p.get("DiskNumber").map(mot)) else { return String::new() };
    match lire(&format!("SELECT MediaType FROM MSFT_PhysicalDisk WHERE DeviceId = '{numero}'")).first().and_then(|x| x.get("MediaType")).map(mot).as_deref() {
        Some("3") => "HDD".into(),
        Some("4") => "SSD".into(),
        _ => String::new(),
    }
}
/// Une carte Wi-Fi est là, et elle est reliée à Internet.
fn sans_fil() -> (bool, bool) {
    use windows::Win32::NetworkManagement::IpHelper::*;
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let mut n = 32 * 1024u32;
    for _ in 0..3 {
        let mut o = vec![0u64; n as usize / 8 + 1];
        let premier = o.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let r = unsafe { GetAdaptersAddresses(0, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(premier), &mut n) };
        if r == 111 {
            continue; // trop petit : `n` dit maintenant combien il faut
        }
        let (mut ici, mut connecte) = (false, false);
        let mut a = if r == 0 { premier } else { std::ptr::null_mut() };
        while !a.is_null() {
            let x = unsafe { &*a };
            if x.IfType == IF_TYPE_IEEE80211 {
                ici = true;
                connecte |= x.OperStatus == IfOperStatusUp && !x.FirstGatewayAddress.is_null();
            }
            a = x.Next;
        }
        return (ici, connecte);
    }
    (false, false)
}
fn imprimantes() -> Vec<String> {
    let racine = "HKLM:\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Print\\Printers";
    let commence = |s: &str, v: &[&str]| v.iter().any(|x| s.to_uppercase().starts_with(x));
    let mut v: Vec<String> = pc::cles(racine).into_iter().filter(|n| {
        let c = format!("{racine}\\{n}");
        let qui = format!("{n} {}", pc::lire_texte(&c, "Printer Driver")).to_uppercase();
        !commence(&pc::lire_texte(&c, "Port"), &["PORTPROMPT", "SHRFAX", "NUL", "XPSPORT", "FILE"]) && !["PDF", "XPS", "ONENOTE", "FAX"].iter().any(|x| qui.contains(x))
    }).collect();
    v.extend(pc::cles("HKCU:\\Printers\\Connections").into_iter().map(|n| n.rsplit(',').next().unwrap_or("").to_string()));
    v
}

/// Les Ryzen de bureau récents : leur série (5000, 7000... sans les zéros), et ceux qui ne montent pas plus haut.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ryzen {
    pub serie: u32,
    pub x3d: bool,
    /// Bridé d'usine à sa fréquence maximale.
    pub bride: bool,
}
pub fn ryzen(processeur: &str) -> Ryzen {
    let mots: Vec<&str> = processeur.split_whitespace().collect();
    let x3d = processeur.to_uppercase().contains("X3D");
    // « Ryzen 7 9800X3D », « Ryzen 5 PRO 5650G » : le premier chiffre du modèle.
    let serie = mots.iter().position(|m| m.eq_ignore_ascii_case("ryzen")).and_then(|i| {
        mots.get(i + 1).filter(|m| m.len() == 1 && m.chars().all(|c| c.is_ascii_digit()))?;
        let modele = mots.get(i + 2).filter(|m| !m.eq_ignore_ascii_case("pro")).or(mots.get(i + 3))?;
        let c: Vec<u32> = modele.chars().map_while(|c| c.to_digit(10)).collect();
        (c.len() == 4 && (5..=9).contains(&c[0])).then_some(c[0])
    }).unwrap_or(0);
    Ryzen { serie, x3d, bride: x3d && serie > 0 && serie <= 7 }
}
pub fn processeur() -> String {
    pc::lire_texte("HKLM:\\HARDWARE\\DESCRIPTION\\System\\CentralProcessor\\0", "ProcessorNameString").split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------- Le conseil, sur ce PC ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Conseil {
    /// `None` : selon l'usage.
    pub etat: Option<Voulu>,
    /// Ce que le PC a de particulier.
    pub raison: String,
    /// Ne change rien sur ce PC.
    pub inutile: bool,
    /// Proposé d'office. Ce que quelqu'un a coupé exprès n'est jamais coché, sauf si c'est sans contrepartie.
    pub coche: bool,
}
impl Conseil {
    pub fn dire(&self) -> String {
        t(match self.etat {
            _ if self.inutile => "Sans effet ici",
            Some(Voulu::Active) => "Conseillé : activé",
            Some(Voulu::Desactive) => "Conseillé : désactivé",
            _ => "Selon ton usage",
        })
    }
}
pub fn conseil(r: &Reglage, m: Option<&Materiel>) -> Conseil {
    let mut c = Conseil { etat: Voulu::de(&mot(&r.v["Conseil"])), ..Default::default() };
    let portable = m.is_some_and(|m| m.portable);
    if let Some(m) = m {
        let active = |raison: String| (Some(Voulu::Active), raison);
        let garde = |raison: &str| (c.etat, t(raison));
        let (etat, raison) = match r.id.as_str() {
            "WiFi" if m.en_wifi => active(t("Tu es connecté en Wi-Fi.")),
            "WiFi" if !m.wifi => {
                c.inutile = true;
                garde("Ce PC n'a pas de carte Wi-Fi.")
            }
            "Bluetooth" if !m.bluetooth => {
                c.inutile = true;
                garde("Ce PC n'a pas de Bluetooth.")
            }
            "Bluetooth" if m.associes > 1 => active(tf("Tu y as associé %1 appareils.", &[&m.associes])),
            "Bluetooth" if m.associes == 1 => active(t("Tu y as associé un appareil.")),
            "Impression" => match m.imprimantes.first() {
                Some(n) => active(tf("Tu as une imprimante : %1.", &[n])),
                None => garde("Ce PC n'a pas d'imprimante."),
            },
            "PartageReseau" if m.lecteurs_reseau > 0 => active(t("Tu as un lecteur réseau.")),
            "BureauDistance" if m.edition.starts_with("Core") => garde("Windows Famille ne peut pas être contrôlé de cette façon."),
            "BureauDistance" if m.distance => (None, t("Tu as autorisé le contrôle de ce PC à distance.")),
            "Virtualisation" if !m.machines.is_empty() => active(tf("%1 en %2 besoin sur ce PC.", &[&m.machines.join(&t(" et ")), &t(if m.machines.len() > 1 { "ont" } else { "a" })])),
            "SysMain" if m.disque == "HDD" => active(t("Ton Windows est sur un disque dur : garde-le.")),
            "PilotesWindowsUpdate" if portable => (None, t("Sur un portable, les pilotes du fabricant arrivent par là.")),
            "AccelerationSouris" if portable => garde("Avec le pavé tactile, elle aide plutôt."),
            _ => (c.etat, String::new()),
        };
        (c.etat, c.raison) = (etat, raison);
    }
    c.coche = if c.etat == Some(Voulu::Desactive) { !(portable && r.id == "AccelerationSouris") } else { matches!(r.id.as_str(), "ModeJeuWindows" | "RapportsPlantage") };
    c
}
/// La souris en jeu : 4000 et 8000 Hz demandent plus au processeur, et un petit peut y perdre des FPS.
pub fn plafond_souris() -> i64 {
    if std::thread::available_parallelism().map_or(1, |n| n.get()) >= 12 { i64::MAX } else { 2000 }
}
impl Etat {
    /// Les réglages de Windows qui ne suivent pas le conseil donné pour ce PC. Ce qui touche à la vie privée se choisit dans son onglet.
    pub fn proposees(&self) -> Vec<(Reglage, Conseil)> {
        let Some(r) = self.lu::<Reglages>() else { return vec![] };
        let m = self.lu::<Materiel>();
        r.catalogue.tous().filter(|x| x.page != Page::Confidentialite && !r.redemarrer.contains(&x.id)).filter_map(|x| {
            let c = conseil(x, m);
            let lu = r.lu(&x.id);
            let utile = c.etat.is_some_and(|e| e.cle() != lu.cle()) && !matches!(lu, Lu::Absent | Lu::Verrouille | Lu::Inconnu);
            // Coupé ailleurs : c'est là-bas qu'il se rallume.
            (utile && !(c.etat == Some(Voulu::Active) && coupe_ailleurs(x))).then(|| (x.clone(), c))
        }).collect()
    }
}

// ------------------------------------------------- Un autre PC, un autre compte ------

/// Les numéros de Windows et du compte, brouillés : les vrais ne sont écrits nulle part.
fn identites() -> Option<(String, String)> {
    let numero = pc::lire_texte("HKLM:\\SOFTWARE\\Microsoft\\Cryptography", "MachineGuid");
    let compte = pc::sid();
    (!numero.is_empty() && !compte.is_empty()).then(|| (brouille(&numero), brouille(&compte)))
}
/// Les deux dossiers ont servi au même Windows et au même compte.
pub fn meme_pc(a: &Dossier, b: &Dossier) -> bool {
    let qui = |d: &Dossier| { let v = d.lire("pc.json"); (mot(&v["Windows"]), mot(&v["Compte"])) };
    let (a, b) = (qui(a), qui(b));
    a == b && !a.0.is_empty() && !a.1.is_empty()
}
fn brouille(s: &str) -> String {
    sha256(format!("Opti Monor {s}").as_bytes())[..8].iter().map(|b| format!("{b:02X}")).collect()
}
pub fn sha256(o: &[u8]) -> [u8; 32] {
    use windows::Win32::Security::Cryptography::*;
    let mut r = [0; 32];
    let _ = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, o, &mut r) };
    r
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ailleurs {
    /// Ce Windows et ce compte reviennent : leur état d'origine est remis en place.
    Repris,
    Compte,
    Pc,
}
impl Ailleurs {
    pub fn dire(self) -> String {
        t(match self {
            Ailleurs::Repris => "Ce dossier a servi ailleurs entre-temps : l'état d'origine de tes réglages, noté ici la dernière fois, est repris.",
            Ailleurs::Compte => "Ce dossier sert aussi à un autre compte de ce PC : l'état d'origine de tes réglages sera noté à part, pour toi.",
            Ailleurs::Pc => "Nouveau PC, ou Windows réinstallé : tes profils sont gardés, et l'état d'origine de tes réglages sera noté à nouveau ici.",
        })
    }
}
/// Dossier copié depuis un autre PC, partagé avec lui ou avec un autre compte, ou Windows réinstallé : l'état d'origine noté là-bas serait faux ici.
/// Il est mis de côté, à la marque de son propriétaire, et remis en place quand ce Windows et ce compte reviennent. Le reste est commun.
pub fn autre_pc(d: &Dossier) -> std::io::Result<Option<Ailleurs>> {
    match identites() {
        Some((ici, moi)) => autre_pc_de(d, &ici, &moi),
        None => Ok(None),
    }
}
fn autre_pc_de(d: &Dossier, ici: &str, moi: &str) -> std::io::Result<Option<Ailleurs>> {
    let connu = d.lire("pc.json");
    let (windows, compte) = (mot(&connu["Windows"]), mot(&connu["Compte"]));
    let change = !windows.is_empty() && (windows != ici || (!compte.is_empty() && compte != moi));
    let noms = ["suivi.json", "peripheriques.json", "services.json", "departs.json", "partie.json"].map(|n| d.donnee(n)).into_iter().chain([d.0.join("etat.json")]);
    let etats: Vec<_> = noms.flat_map(|f| { let b = std::path::PathBuf::from(format!("{}.bak", f.display())); [f, b] }).collect();
    let tics = || format!("{}", maintenant());
    let dedans = |dossier: &Path, f: &Path| dossier.join(f.file_name().unwrap_or_default());
    if change {
        let cote = d.donnee(&format!("autre-pc-{windows}{}", if compte.is_empty() { String::new() } else { format!("-{compte}") }));
        std::fs::create_dir_all(&cote)?;
        let avant = d.lire("profils.json")["Avant"].clone();
        if vrai(&avant) {
            std::fs::write(cote.join("avant.json"), serde_json::to_string(&avant)?)?;
        }
        for x in etats.iter().filter(|x| x.is_file()) {
            let mut vers = dedans(&cote, x);
            if vers.exists() {
                vers = format!("{}.{}", vers.display(), tics()).into();
            }
            std::fs::rename(x, vers)?;
        }
    }
    if windows != ici || compte != moi {
        d.ecrire("pc.json", &json!({ "Windows": ici, "Compte": moi }))?;
    }
    let mut repris = false;
    for nom in [format!("autre-pc-{ici}-{moi}"), format!("autre-pc-{ici}")] {
        // Sans compte : mis de côté pour un dossier d'avant la 1.11.3.
        let mien = d.donnee(&nom);
        if !mien.is_dir() {
            continue;
        }
        for x in etats.iter().cloned().chain([d.donnee("avant.json")]) {
            let de = dedans(&mien, &x);
            if de.is_file() && !x.exists() {
                std::fs::rename(de, x)?;
                repris = true;
            }
        }
        if std::fs::read_dir(&mien)?.next().is_some() { std::fs::rename(&mien, format!("{}-{}", mien.display(), tics()))? } else { std::fs::remove_dir(&mien)? }
    }
    let quoi = if repris { Some(Ailleurs::Repris) } else if !change { None } else if windows == ici { Some(Ailleurs::Compte) } else { Some(Ailleurs::Pc) };
    if quoi.is_some() {
        // Les valeurs d'avant le jeu vont avec le PC où elles ont été lues.
        let f = d.donnee("avant.json");
        let mut p = d.lire("profils.json");
        if p.is_object() {
            p["Avant"] = lire_json(&f).filter(|v| v.is_object()).unwrap_or(json!({}));
            d.ecrire("profils.json", &p)?;
        }
        let _ = std::fs::remove_file(f);
    }
    Ok(quoi)
}

// ------------------------------------------------------- Où le dossier est rangé ------

/// Un dossier où rien ne peut être gardé, ou que les administrateurs ne voient pas : mieux vaut le dire en s'ouvrant que rester coincé au milieu d'un changement.
pub fn refus_dossier(d: &Dossier) -> Option<String> {
    let ou = d.0.display().to_string();
    if !ecriture_possible(&d.donnee("")) {
        let chez_moi = std::env::var("USERPROFILE").is_ok_and(|p| ou.to_lowercase().starts_with(&format!("{}\\", p.to_lowercase())));
        return Some(if chez_moi {
            tf("Windows ou ton antivirus empêche Opti Monor d'écrire dans son dossier :\n%1\n\nIl ne pourrait ni garder tes choix, ni remettre tes réglages comme avant.\n\nDéplace le dossier entier ailleurs, par exemple directement dans %2\\, puis rouvre-le de là.", &[&ou, &std::env::var("SystemDrive").unwrap_or_default()])
        } else {
            tf("Windows empêche Opti Monor d'écrire dans son dossier :\n%1\n\nIl ne pourrait ni garder tes choix, ni remettre tes réglages comme avant.\n\nDéplace le dossier entier dans tes Documents, par exemple, puis rouvre-le de là.", &[&ou])
        });
    }
    (!pc::administrateur() && lecteur_reseau(&ou)).then(|| tf("Opti Monor est rangé sur un lecteur réseau :\n%1\n\nWindows ne montre pas ce lecteur aux administrateurs : le Mode Jeu et beaucoup de réglages ne marcheraient pas.\n\nCopie le dossier entier sur ce PC, dans tes Documents par exemple, puis ouvre-le de là.", &[&ou]))
}
/// Deux essais : un antivirus peut retenir le premier.
fn ecriture_possible(dossier: &Path) -> bool {
    let f = dossier.join(format!("essai-{}.tmp", std::process::id()));
    (0..2).any(|n| {
        if n > 0 {
            std::thread::sleep(std::time::Duration::from_millis(300));
        }
        std::fs::create_dir_all(dossier).and_then(|_| std::fs::write(&f, "")).and_then(|_| std::fs::remove_file(&f)).is_ok()
    })
}
fn lecteur_reseau(ou: &str) -> bool {
    use windows::Win32::Storage::FileSystem::GetDriveTypeW;
    if ou.as_bytes().get(1) != Some(&b':') {
        return false;
    }
    let reseau = unsafe { GetDriveTypeW(&windows::core::HSTRING::from(format!("{}\\", &ou[..2]))) } == 4;
    // Réglé exprès pour que les administrateurs le voient.
    reseau && pc::lire_nombre("HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\System", "EnableLinkedConnections") != Some(1)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn les_ryzen() {
        let r = |s: &str| { let x = ryzen(s); (x.serie, x.x3d, x.bride) };
        assert_eq!(r("AMD Ryzen 7 9800X3D 8-Core Processor"), (9, true, false));
        assert_eq!(r("AMD Ryzen 7 7800X3D 8-Core Processor"), (7, true, true));
        assert_eq!(r("AMD Ryzen 5 PRO 5650G with Radeon Graphics"), (5, false, false));
        assert_eq!((r("AMD Ryzen 5 3600 6-Core Processor").0, r("AMD Ryzen AI 9 HX 370").0, r("Intel(R) Core(TM) i7-9700K").0), (0, 0, 0));
    }
    #[test]
    fn le_conseil_suit_le_pc() {
        crate::langue::forcer(None);
        let r = |id: &str, c: &str| Reglage::nouveau(json!({ "Id": id, "Nom": id, "Conseil": c }), Page::Reglages);
        let m = Materiel { bluetooth: true, associes: 2, machines: vec!["WSL".into(), "Docker".into()], portable: true, ..Default::default() };
        let c = conseil(&r("Bluetooth", "Desactive"), Some(&m));
        assert_eq!((c.etat, c.raison.as_str(), c.coche), (Some(Voulu::Active), "Tu y as associé 2 appareils.", false));
        assert_eq!(conseil(&r("Virtualisation", "Desactive"), Some(&m)).raison, "WSL et Docker en ont besoin sur ce PC.");
        assert!(conseil(&r("WiFi", "Desactive"), Some(&m)).inutile && !conseil(&r("WiFi", "Desactive"), None).inutile);
        assert_eq!(conseil(&r("PilotesWindowsUpdate", "Desactive"), Some(&m)).dire(), "Selon ton usage");
        let c = conseil(&r("AccelerationSouris", "Desactive"), Some(&m));
        assert!(!c.coche && c.etat == Some(Voulu::Desactive) && conseil(&r("Autre", "Desactive"), Some(&m)).coche);
    }
    #[test]
    fn le_dossier_change_de_pc() {
        let racine = std::env::temp_dir().join(format!("opti-autre-{}", std::process::id()));
        let d = Dossier(racine.clone());
        std::fs::create_dir_all(d.donnee("")).unwrap();
        assert_eq!(brouille("x").len(), 16);
        assert_eq!(autre_pc_de(&d, "A", "moi").unwrap(), None);
        std::fs::write(d.donnee("suivi.json"), "{\"a\":1}").unwrap();
        d.ecrire("profils.json", &json!({ "Liste": [], "Avant": { "Souris": 500 } })).unwrap();
        assert_eq!(autre_pc_de(&d, "A", "moi").unwrap(), None);
        assert_eq!(autre_pc_de(&d, "B", "moi").unwrap(), Some(Ailleurs::Pc));
        assert!(!d.donnee("suivi.json").exists() && d.lire("profils.json")["Avant"] == json!({}), "l'état d'un autre PC ne sert pas ici");
        std::fs::write(d.donnee("suivi.json"), "{\"b\":1}").unwrap();
        assert_eq!(autre_pc_de(&d, "A", "moi").unwrap(), Some(Ailleurs::Repris));
        assert_eq!((d.lire("suivi.json"), d.lire("profils.json")["Avant"].clone()), (json!({ "a": 1 }), json!({ "Souris": 500 })));
        assert_eq!(autre_pc_de(&d, "A", "toi").unwrap(), Some(Ailleurs::Compte));
        std::fs::remove_dir_all(racine).unwrap();
    }
}
