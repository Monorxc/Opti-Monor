//! La carte réseau dont la personne se sert, réglée pour le jeu : ce qui se fait d'habitude à la main dans l'onglet « Avancé » du Gestionnaire de périphériques.
//! Chaque carte dit elle-même ce qu'elle sait faire (`Ndi\Params`) : un réglage qu'elle n'a pas, ou une valeur qu'elle refuse, n'est jamais écrit.
use crate::donnees::{effet, mot, Dossier, Value};
use crate::langue::t;
use crate::pc::{self, Reg, Rendu};
use serde_json::json;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;

pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("reseau", changer)];
/// L'état de chaque carte avant le premier changement : son identifiant, puis chaque réglage et sa valeur (`null` : il n'était pas écrit).
pub const FICHIER: &str = "reseau.json";
const CLASSE: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Class\\{4d36e972-e325-11ce-bfc1-08002be10318}";
const RESEAU: &str = "HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Network\\{4d36e972-e325-11ce-bfc1-08002be10318}";
/// La case « Autoriser l'ordinateur à éteindre ce périphérique ». 24 : décochée.
const VEILLE: &str = "PnPCapabilities";

/// Le nom du réglage pour Windows, et sa valeur. Ceux qui commencent par « * » sont les mêmes chez tous les fabricants ; les autres sont ceux de Realtek, puis d'Intel.
/// Les calculs de contrôle IPv4 et TCP restent faits par la carte : coupés, c'est le processeur qui s'en charge.
const VOULUS: &[(&str, i64)] = &[
    ("*EEE", 0), ("AdvancedEEE", 0), ("EnableGreenEthernet", 0), ("GigaLite", 0), ("PowerSavingMode", 0), ("AutoDisableGigabit", 0),
    ("EEELinkAdvertisement", 0), ("ULPMode", 0), ("ReduceSpeedOnPowerDown", 0),
    ("*FlowControl", 0), ("*InterruptModeration", 0),
    ("*IPChecksumOffloadIPv4", 3), ("*TCPChecksumOffloadIPv4", 3), ("*TCPChecksumOffloadIPv6", 3), ("*UDPChecksumOffloadIPv4", 0), ("*UDPChecksumOffloadIPv6", 0),
    ("*LsoV2IPv4", 0), ("*LsoV2IPv6", 0), ("*RSS", 0), ("*PriorityVLANTag", 1),
    // Au plus : ramené à ce que la carte accepte.
    ("*ReceiveBuffers", 1024), ("*TransmitBuffers", 512),
    // Négociation automatique.
    ("*SpeedDuplex", 0),
    ("S5WakeOnLan", 0), ("*WakeOnMagicPacket", 0), ("*WakeOnPattern", 0), ("*ModernStandbyWoLMagicPacket", 0), ("WolShutdownLinkSpeed", 2),
];
/// Coupés, le PC ne s'allume plus à distance par le réseau.
const REVEILS: [&str; 3] = ["S5WakeOnLan", "*WakeOnMagicPacket", "*WakeOnPattern"];

// ------------------------------------------------------------------- Lecture ------

/// Un réglage, comme la carte le décrit.
#[derive(Clone, Debug, Default)]
struct Param {
    mot: String,
    nom: String,
    actuel: Option<Reg>,
    defaut: String,
    /// Les valeurs permises et leur nom ; vide pour un nombre.
    choix: Vec<(String, String)>,
    /// Le plus petit, le plus grand, le pas.
    bornes: Option<(i64, i64, i64)>,
}
/// Un réglage que la carte a, et ce qu'il devrait valoir.
#[derive(Clone, Debug, PartialEq)]
pub struct Reglage {
    pub mot: String,
    pub nom: String,
    /// `None` : pas écrit, la carte prend sa valeur à elle.
    pub actuel: Option<Reg>,
    voulu: Reg,
    pub avant: String,
    pub apres: String,
    pub bon: bool,
    defaut: String,
    noms: Vec<(String, String)>,
}
impl Reglage {
    /// Une de ses valeurs, comme la carte la nomme.
    pub fn dire(&self, v: Option<&Reg>) -> String {
        if self.mot == VEILLE {
            return t(if v.and_then(Reg::nombre).unwrap_or(0) & 0x10 == 0 { "Oui" } else { "Non" });
        }
        let v = v.map(Reg::texte).unwrap_or_else(|| self.defaut.clone());
        nommer(&self.noms, &v)
    }
}
fn nommer(noms: &[(String, String)], v: &str) -> String {
    noms.iter().find(|c| pareil(&c.0, v)).map(|c| c.1.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| if v.is_empty() { t("État inconnu") } else { v.to_string() })
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carte {
    pub id: String,
    pub nom: String,
    pub sans_fil: bool,
    /// En bits par seconde.
    pub vitesse: u64,
    pub reliee: bool,
    pub reglages: Vec<Reglage>,
    cle: String,
    guid: String,
}
impl Carte {
    pub fn a_changer(&self) -> Vec<&Reglage> {
        self.reglages.iter().filter(|r| !r.bon).collect()
    }
    /// Ceux qui ne sont plus comme avant le premier changement, et leur valeur d'alors.
    pub fn a_rendre(&self, origine: &Value) -> Vec<(&Reglage, Option<Reg>)> {
        let o = &origine[&self.id];
        self.reglages.iter().filter_map(|r| {
            let v = o.get(&r.mot)?;
            let avant = (!v.is_null()).then(|| Reg::de(&mot(&v["genre"]), &v["valeur"]));
            (avant.as_ref().map(Reg::texte) != r.actuel.as_ref().map(Reg::texte)).then_some((r, avant))
        }).collect()
    }
    /// Note l'état d'avant, une seule fois par réglage.
    pub fn noter(&self, origine: &mut Value) {
        if !origine.is_object() {
            *origine = json!({});
        }
        if !origine[&self.id].is_object() {
            origine[&self.id] = json!({});
        }
        for r in self.a_changer() {
            if origine[&self.id].get(&r.mot).is_none() {
                origine[&self.id][&r.mot] = r.actuel.as_ref().map_or(Value::Null, |v| json!({ "genre": v.genre(), "valeur": v.json() }));
            }
        }
    }
    pub fn coupe_le_reveil(&self) -> bool {
        self.a_changer().iter().any(|r| REVEILS.contains(&r.mot.as_str()))
    }
}
/// « @oem3.inf,%nom%;Contrôle de flux » : ce qui suit le point-virgule.
fn propre(s: String) -> String {
    if s.starts_with('@') { s.rsplit(';').next().unwrap_or_default().trim().into() } else { s.trim().into() }
}
fn pareil(a: &str, b: &str) -> bool {
    match (a.trim().parse::<i64>(), b.trim().parse::<i64>()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a.trim().eq_ignore_ascii_case(b.trim()),
    }
}
fn comparer(p: &Param, voulu: i64) -> Option<Reglage> {
    let voulu = match p.bornes {
        Some((mini, maxi, pas)) if p.choix.is_empty() => {
            let n = voulu.min(maxi);
            // Un nombre que la carte n'accepterait pas tel quel : elle garde le sien.
            if n < mini || (n - mini) % pas.max(1) != 0 && n != maxi {
                return None;
            }
            n.to_string()
        }
        // Écrit comme la carte l'écrit : « 0 » chez l'un, « 00 » chez l'autre.
        _ => p.choix.iter().find(|c| pareil(&c.0, &voulu.to_string()))?.0.clone(),
    };
    let actuel = p.actuel.as_ref().map(Reg::texte).unwrap_or_else(|| p.defaut.clone());
    let dire = |v: &str| nommer(&p.choix, v);
    let genre = p.actuel.as_ref().map_or("String", Reg::genre);
    Some(Reglage { mot: p.mot.clone(), nom: if p.nom.is_empty() { p.mot.trim_start_matches('*').into() } else { p.nom.clone() }, bon: pareil(&actuel, &voulu), avant: dire(&actuel), apres: dire(&voulu), voulu: Reg::de(genre, &json!(voulu)), actuel: p.actuel.clone(), defaut: p.defaut.clone(), noms: p.choix.clone() })
}
fn lire_param(cle: &str, m: &str) -> Option<Param> {
    let k = format!("{cle}\\Ndi\\Params\\{m}");
    if !pc::existe(&k) {
        return None;
    }
    let e = format!("{k}\\enum");
    let choix = pc::noms(&e).into_iter().filter(|n| !n.is_empty()).map(|n| (n.clone(), propre(pc::lire_texte(&e, &n)))).collect();
    let n = |x: &str| pc::lire_nombre(&k, x);
    let bornes = n("Min").zip(n("Max")).map(|(a, b)| (a, b, n("Step").unwrap_or(1)));
    Some(Param { mot: m.into(), nom: propre(pc::lire_texte(&k, "ParamDesc")), actuel: pc::lire(cle, m), defaut: pc::lire_texte(&k, "Default"), choix, bornes })
}
/// La case de l'onglet « Gestion de l'alimentation ».
fn veille(actuel: Option<Reg>) -> Reglage {
    let permise = actuel.as_ref().and_then(Reg::nombre).unwrap_or(0) & 0x10 == 0;
    let dire = |oui| t(if oui { "Oui" } else { "Non" });
    Reglage { mot: VEILLE.into(), nom: t("Windows peut éteindre la carte pour économiser"), actuel, voulu: Reg::Mot(24), avant: dire(permise), apres: dire(false), bon: !permise, defaut: String::new(), noms: vec![] }
}

#[derive(Clone, Debug)]
struct Liaison {
    guid: String,
    debout: bool,
    passerelle: bool,
    vitesse: u64,
    metrique: u32,
}
/// Ce que Windows dit des liaisons en ce moment. Ne parle à personne sur le réseau.
fn liaisons() -> Vec<Liaison> {
    use windows::Win32::NetworkManagement::IpHelper::*;
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let (mut n, mut v) = (32 * 1024u32, vec![]);
    for _ in 0..3 {
        let mut o = vec![0u64; n as usize / 8 + 1];
        let premier = o.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let r = unsafe { GetAdaptersAddresses(0, GAA_FLAG_INCLUDE_GATEWAYS, None, Some(premier), &mut n) };
        if r == 111 {
            continue; // trop petit : `n` dit maintenant combien il faut
        }
        let mut a = if r == 0 { premier } else { std::ptr::null_mut() };
        while !a.is_null() {
            let x = unsafe { &*a };
            v.push(Liaison { guid: unsafe { x.AdapterName.to_string() }.unwrap_or_default(), debout: x.OperStatus == IfOperStatusUp, passerelle: !x.FirstGatewayAddress.is_null(), vitesse: x.TransmitLinkSpeed, metrique: x.Ipv4Metric });
            a = x.Next;
        }
        break;
    }
    v
}
/// Les vraies cartes, pas celles d'un VPN ni d'une machine virtuelle. La principale d'abord : celle qui mène à Internet.
fn cartes() -> Vec<Carte> {
    let l = liaisons();
    let mut v: Vec<(bool, u32, Carte)> = pc::cles(CLASSE).into_iter().filter(|n| n.len() == 4 && n.bytes().all(|c| c.is_ascii_digit())).filter_map(|n| {
        let cle = format!("{CLASSE}\\{n}");
        // 4 : une carte que l'on peut toucher.
        if pc::lire_nombre(&cle, "Characteristics")? & 4 == 0 {
            return None;
        }
        let sans_fil = match (pc::lire_nombre(&cle, "*IfType"), pc::lire_nombre(&cle, "*PhysicalMediaType")) {
            (Some(71), _) | (_, Some(9)) => true,
            (Some(6), Some(0 | 14) | None) => false,
            _ => return None,
        };
        let guid = pc::lire_texte(&cle, "NetCfgInstanceId");
        let id = pc::lire_texte(&format!("{RESEAU}\\{guid}\\Connection"), "PnPInstanceId");
        // Une carte retirée laisse sa fiche derrière elle.
        let x = l.iter().find(|x| x.guid.eq_ignore_ascii_case(&guid)).filter(|_| !id.is_empty())?;
        let mut reglages: Vec<Reglage> = VOULUS.iter().filter_map(|(m, w)| comparer(&lire_param(&cle, m)?, *w)).collect();
        reglages.push(veille(pc::lire(&cle, VEILLE)));
        let c = Carte { id, nom: pc::lire_texte(&cle, "DriverDesc"), sans_fil, vitesse: if x.debout { x.vitesse } else { 0 }, reliee: x.debout, reglages, cle, guid };
        Some((x.debout && x.passerelle, x.metrique, c))
    }).collect();
    v.sort_by_key(|(mene, metrique, c)| (!mene, !c.reliee, c.sans_fil, *metrique));
    v.into_iter().map(|x| x.2).collect()
}
/// Celle dont la personne se sert, ou rien. Quelques millièmes de seconde : à lire à part.
pub fn lire() -> Option<Carte> {
    cartes().into_iter().find(|c| c.reliee)
}
/// Toutes celles réglées ici qui ne sont plus comme avant : leur identifiant et leur nom.
pub fn restees(d: &Dossier) -> Vec<(String, String)> {
    let o = d.lire(FICHIER);
    if !o.is_object() {
        return vec![];
    }
    cartes().into_iter().filter(|c| !c.a_rendre(&o).is_empty()).map(|c| (c.id, c.nom)).collect()
}

// ---------------------------------------------------------------- Changement ------

/// Avec l'autorisation de Windows. Ne reçoit que la carte et le sens : tout le reste est relu ici.
pub fn changer(v: &Value, d: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    faire(v, d, &mut |guid, etait| pc::a_blanc() || revenue(guid, etait, Duration::from_secs(40)))
}
/// `revenue` : la connexion est-elle de nouveau là ?
fn faire(v: &Value, d: &Dossier, revenue: &mut dyn FnMut(&str, (bool, bool)) -> bool) -> Rendu<Value> {
    let id = mot(&v["carte"]);
    let c = cartes().into_iter().find(|c| c.id.eq_ignore_ascii_case(&id)).ok_or_else(|| t("Cet appareil n'est plus branché."))?;
    let quoi: Vec<(String, Option<Reg>)> = if v["origine"] == true {
        c.a_rendre(&d.lire(FICHIER)).into_iter().filter(|(r, v)| permis(&c, r, v.as_ref())).map(|(r, v)| (r.mot.clone(), v)).collect()
    } else {
        c.a_changer().into_iter().map(|r| (r.mot.clone(), Some(r.voulu.clone()))).collect()
    };
    if quoi.is_empty() {
        return Ok(json!({}));
    }
    let avant: Vec<(String, Option<Reg>)> = quoi.iter().map(|(m, _)| (m.clone(), pc::lire(&c.cle, m))).collect();
    let etait = etat(&c.guid);
    if let Err(e) = ecrire(&c.cle, &quoi) {
        let _ = ecrire(&c.cle, &avant);
        return Err(e);
    }
    let relancee = relancer(&c.id);
    if revenue(&c.guid, etait) {
        return Ok(json!({ "Redemarrer": !relancee.unwrap_or(false) }));
    }
    // Plus de connexion : tout redevient comme avant, sans attendre que la personne s'en charge.
    ecrire(&c.cle, &avant)?;
    let _ = relancer(&c.id);
    let ok = revenue(&c.guid, etait);
    Ok(json!({ "Repris": true, "Redemarrer": !ok }))
}
/// Une valeur notée avant un changement de pilote peut ne plus exister.
fn permis(c: &Carte, r: &Reglage, v: Option<&Reg>) -> bool {
    let Some(v) = v else { return true };
    if r.mot == VEILLE {
        return matches!(v, Reg::Mot(_));
    }
    let Some(p) = lire_param(&c.cle, &r.mot) else { return false };
    match p.bornes {
        Some((a, b, _)) if p.choix.is_empty() => v.nombre().is_some_and(|n| (a..=b).contains(&n)),
        _ => p.choix.iter().any(|x| pareil(&x.0, &v.texte())),
    }
}
fn ecrire(cle: &str, v: &[(String, Option<Reg>)]) -> Rendu<()> {
    for (m, x) in v {
        match x {
            Some(x) => pc::ecrire(cle, m, x)?,
            None => pc::enlever(cle, m)?,
        }
    }
    Ok(())
}
/// Reliée, et une passerelle.
fn etat(guid: &str) -> (bool, bool) {
    liaisons().iter().find(|x| x.guid.eq_ignore_ascii_case(guid)).map_or((false, false), |x| (x.debout, x.debout && x.passerelle))
}
/// Là, et toujours là trois secondes plus tard : juste après un changement, elle peut paraître encore debout avant de tomber.
fn revenue(guid: &str, etait: (bool, bool), temps: Duration) -> bool {
    let fin = Instant::now() + temps;
    let mut depuis = None;
    loop {
        let e = etat(guid);
        depuis = (e.0 >= etait.0 && e.1 >= etait.1).then(|| depuis.unwrap_or_else(Instant::now));
        if depuis.is_some_and(|d| d.elapsed().as_secs() >= 3) {
            return true;
        }
        if depuis.is_none() && Instant::now() > fin {
            return false;
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}
/// Comme « OK » dans le Gestionnaire de périphériques : Windows arrête la carte et la relance d'un seul geste, elle ne peut pas rester coupée. Faux : il faudra redémarrer le PC.
fn relancer(id: &str) -> Rendu<bool> {
    effet(&format!("carte réseau relancée {id}"), || -> Result<bool> {
        unsafe {
            let l = SetupDiCreateDeviceInfoList(None, None)?;
            let r = (|| {
                let mut i = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
                SetupDiOpenDeviceInfoW(l, &HSTRING::from(id), None, 0, Some(&mut i))?;
                let p = SP_PROPCHANGE_PARAMS {
                    ClassInstallHeader: SP_CLASSINSTALL_HEADER { cbSize: size_of::<SP_CLASSINSTALL_HEADER>() as u32, InstallFunction: DIF_PROPERTYCHANGE },
                    StateChange: DICS_PROPCHANGE,
                    Scope: DICS_FLAG_CONFIGSPECIFIC,
                    HwProfile: 0,
                };
                SetupDiSetClassInstallParamsW(l, Some(&i), Some(&p.ClassInstallHeader), size_of::<SP_PROPCHANGE_PARAMS>() as u32)?;
                SetupDiCallClassInstaller(DIF_PROPERTYCHANGE, l, Some(&i))?;
                let mut q = SP_DEVINSTALL_PARAMS_W { cbSize: size_of::<SP_DEVINSTALL_PARAMS_W>() as u32, ..Default::default() };
                SetupDiGetDeviceInstallParamsW(l, Some(&i), &mut q)?;
                Ok(q.Flags.0 & (DI_NEEDREBOOT.0 | DI_NEEDRESTART.0) == 0)
            })();
            let _ = SetupDiDestroyDeviceInfoList(l);
            r
        }
    })
}

#[cfg(test)]
pub mod essais {
    use super::*;
    fn oui_non(m: &str, v: &str) -> Param {
        Param { mot: m.into(), nom: format!("N {m}"), actuel: Some(Reg::Texte(v.into())), choix: vec![("0".into(), "Désactivé".into()), ("1".into(), "Activé".into())], ..Default::default() }
    }
    pub fn fausse() -> Carte {
        let tampon = Param { mot: "*ReceiveBuffers".into(), nom: "Réception".into(), actuel: Some(Reg::Texte("256".into())), bornes: Some((32, 512, 8)), ..Default::default() };
        let reglages = vec![comparer(&oui_non("*EEE", "1"), 0).unwrap(), comparer(&oui_non("*FlowControl", "0"), 0).unwrap(), comparer(&tampon, 1024).unwrap(), veille(None)];
        Carte { id: "PCI\\VEN_10EC\\1".into(), nom: "Carte Test 2.5G".into(), reliee: true, vitesse: 2_500_000_000, reglages, ..Default::default() }
    }
    #[test]
    fn ce_que_la_carte_accepte() {
        crate::langue::forcer(None);
        let c = fausse();
        let dit: Vec<String> = c.a_changer().iter().map(|r| format!("{} {} > {}", r.nom, r.avant, r.apres)).collect();
        // Le contrôle de flux est déjà bon ; 1024 est ramené au maximum de cette carte.
        assert_eq!(dit, ["N *EEE Activé > Désactivé", "Réception 256 > 512", "Windows peut éteindre la carte pour économiser Oui > Non"]);
        // Une valeur que la carte n'a pas n'est jamais écrite.
        assert!(comparer(&oui_non("*IPChecksumOffloadIPv4", "0"), 3).is_none());
        // Pas écrit : la valeur d'usine compte.
        let usine = Param { actuel: None, defaut: "1".into(), ..oui_non("*EEE", "") };
        let r = comparer(&usine, 0).unwrap();
        assert!(!r.bon && r.actuel.is_none() && r.voulu == Reg::Texte("0".into()));
        assert_eq!(propre("@oem3.inf,%x%;Contrôle de flux".into()), "Contrôle de flux");
    }
    #[test]
    fn le_controle_ipv4_reste_a_la_carte() {
        assert!(VOULUS.contains(&("*IPChecksumOffloadIPv4", 3)));
    }
    #[test]
    fn noter_puis_rendre() {
        let mut c = fausse();
        let mut o = Value::Null;
        c.noter(&mut o);
        assert!(c.a_rendre(&o).is_empty(), "rien n'a encore changé");
        // Le premier état est gardé, même après un deuxième passage.
        c.reglages[0].actuel = Some(Reg::Texte("0".into()));
        c.reglages[3].actuel = Some(Reg::Mot(24));
        c.noter(&mut o);
        let r: Vec<_> = c.a_rendre(&o).into_iter().map(|(r, v)| (r.mot.clone(), v)).collect();
        assert_eq!(r, [("*EEE".to_string(), Some(Reg::Texte("1".into()))), (VEILLE.to_string(), None)]);
        assert!(c.a_rendre(&Value::Null).is_empty());
    }
    /// Règle vraiment la carte, puis la remet : coupe la connexion quelques secondes. Seulement sur une machine d'essai.
    #[test]
    #[ignore]
    fn pour_de_vrai() {
        assert!(std::env::var_os("OPTI_ESSAI_RESEAU").is_some());
        let d = Dossier(std::env::temp_dir().join(format!("opti-reseau-{}", std::process::id())));
        std::fs::create_dir_all(d.donnee("")).unwrap();
        let dire = |quand: &str, c: &Carte| c.reglages.iter().for_each(|r| println!("{quand} {} {} : {} > {}", if r.bon { "=" } else { "!" }, r.nom, r.avant, r.apres));
        let c = lire().unwrap();
        dire("avant", &c);
        assert!(!c.a_changer().is_empty());
        let mut o = Value::Null;
        c.noter(&mut o);
        d.ecrire(FICHIER, &o).unwrap();
        // La connexion ne revient pas : tout est remis.
        let mut fois = 0;
        let r = faire(&json!({ "carte": c.id }), &d, &mut |g, e| { fois += 1; revenue(g, e, Duration::from_secs(40)) && fois > 1 }).unwrap();
        println!("reprise {r}");
        assert_eq!((&r["Repris"], fois), (&json!(true), 2));
        assert!(lire().unwrap().a_rendre(&o).is_empty());
        let t = Instant::now();
        let r = changer(&json!({ "carte": c.id }), &d, &mut |_| {}).unwrap();
        println!("réglée en {:?} {r}", t.elapsed());
        let n = lire().unwrap();
        dire("après", &n);
        assert!(r["Repris"].is_null() && n.id == c.id && n.a_changer().is_empty() && restees(&d).len() == 1);
        let t = Instant::now();
        let r = changer(&json!({ "carte": c.id, "origine": true }), &d, &mut |_| {}).unwrap();
        println!("remise en {:?} {r}", t.elapsed());
        let n = lire().unwrap();
        assert!(n.a_rendre(&o).is_empty() && restees(&d).is_empty() && n.reglages == c.reglages);
        std::fs::remove_dir_all(&d.0).unwrap();
    }
    /// La vraie carte de ce PC, en lecture seule.
    #[test]
    fn lecture_reelle() {
        for c in cartes() {
            println!("{} | {} | reliée {} | {} | sans fil {}", c.id, c.nom, c.reliee, c.vitesse, c.sans_fil);
            for r in &c.reglages {
                println!("   {} {} : {} > {}", if r.bon { "=" } else { "!" }, r.nom, r.avant, r.apres);
                assert!(!r.nom.is_empty() && permis(&c, r, Some(&r.voulu)), "{}", r.mot);
            }
        }
    }
}
