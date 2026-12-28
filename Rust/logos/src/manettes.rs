//! Déconnecter une manette, la remettre, et la garder déconnectée si on le veut.
//!   Bluetooth   la liaison est coupée : la manette s'éteint, un appui sur son bouton la ramène
//!   Xbox        avec l'adaptateur sans fil, XInput sait l'éteindre
//!   Câble       seule sa partie « jeu » est désactivée, avec l'autorisation de Windows : la manette reste alimentée et se recharge.
//!               Éjectée tout entière, elle reste allumée sur sa batterie : une DualSense Edge est passée de 100 à 45 % en quelques heures, câble branché.
//!               Une manette d'un seul tenant n'a pas de partie à couper : elle, elle est éjectée comme une clé USB
//! Jamais autre chose qu'une manette : un appareil qui est aussi une souris ou un clavier n'est pas proposé.
//!   Batteries.exe manettes                    « revient », puis une ligne par manette : id, nom, lien, là ou coupée ou débranchée, gardée coupée, se recharge une fois déconnectée
//!   Batteries.exe manette couper <id>         forcer <id> : la même chose, avec l'autorisation. remettre <id>. revient 0 ou 1
//! Ce qui est coupé est noté dans ..\Donnees\manettes.tsv. Seul ce programme y écrit.
use crate::appareils::{adresse_de, nom_manette};
use crate::base::{etroit, large, p, plusieurs, poser};
use crate::hid::{self, identifier, Fichier};
use crate::systeme::{attendre, avec_droits, fonction, Reveil};
use std::collections::HashMap;
use std::io::{Error, ErrorKind};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::{s, GUID, PCSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Foundation::DEVPROPKEY;
use windows::Win32::Foundation::{CloseHandle, GetLastError, HANDLE};
use windows::Win32::System::IO::DeviceIoControl;
use windows::Win32::UI::Shell::IsUserAnAdmin;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Manette {
    pub id: String,
    pub nom: String,
    /// « usb », « bluetooth » ou « xbox ».
    pub lien: &'static str,
    /// « la », « coupee » ou « debranchee ».
    pub etat: &'static str,
    /// Coupée jusqu'à ce qu'on la remette dans l'application.
    pub garder: bool,
    /// Déconnectée d'ici, elle se recharge quand même.
    pub recharge: bool,
    pub vendeur: u16,
}
/// Le résultat d'une demande ; sa place dans la liste est aussi le code de sortie du programme.
pub const MOTS: [&str; 7] = ["fait", "occupee", "droits", "refus", "introuvable", "impossible", "rate"];

/// Windows écrit le même identifiant tantôt en majuscules, tantôt en minuscules.
fn meme(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b)
}
fn commence(s: &str, debut: &str) -> bool {
    s.get(..debut.len()).is_some_and(|d| meme(d, debut))
}
fn contient(s: &str, quoi: &str) -> bool {
    s.to_ascii_uppercase().contains(quoi)
}

// ---------------------------------------------------------------------- Les trouver ------

const POSSIBLES: u32 = 0x10;
const REGLAGES: u32 = 0x0B;
const ADRESSE: u32 = 0x1D;
fn noeud(id: &str, meme_absent: bool) -> Option<u32> {
    let mut n = 0;
    let options = if meme_absent { CM_LOCATE_DEVNODE_PHANTOM } else { CM_LOCATE_DEVNODE_NORMAL };
    (unsafe { CM_Locate_DevNodeW(&mut n, p(&large(id)), options) } == CR_SUCCESS).then_some(n)
}
fn parent(noeud: u32) -> Option<u32> {
    let mut n = 0;
    (unsafe { CM_Get_Parent(&mut n, noeud, 0) } == CR_SUCCESS).then_some(n)
}
fn id_de(noeud: u32) -> String {
    let mut b = [0u16; 260];
    if unsafe { CM_Get_Device_IDW(noeud, &mut b, 0) } == CR_SUCCESS { etroit(&b) } else { String::new() }
}
fn propriete(noeud: u32, quoi: u32) -> u32 {
    let (mut v, mut taille) = (0u32, 4u32);
    let r = unsafe { CM_Get_DevNode_Registry_PropertyW(noeud, quoi, None, Some(&mut v as *mut u32 as _), &mut taille, 0) };
    if r == CR_SUCCESS { v } else { 0 }
}
/// Les appareils au-dessus d'un autre, du plus proche au plus lointain : identifiant, puis s'il se débranche.
fn lignee(chemin: &str) -> Vec<(String, bool)> {
    let m: Vec<&str> = chemin.split('#').collect();
    let premier = if m.len() < 3 { None } else { noeud(&format!("HID\\{}\\{}", m[1], m[2]), false) };
    std::iter::successors(premier, |n| parent(*n)).take(8).map(|n| (id_de(n), propriete(n, POSSIBLES) & 4 != 0)).collect()
}
/// Les adaptateurs sans fil Xbox : ce sont eux qui sont branchés en USB, pas la manette.
fn adaptateur(id: &str) -> bool {
    commence(id, "USB\\VID_045E&PID_") && id.get(17..21).is_some_and(|p| ["0291", "0719", "02A9", "02E6", "02FE", "02F9", "091E"].iter().any(|x| meme(x, p))) && !id[21..].starts_with(|c: char| c.is_alphanumeric() || c == '_')
}
/// L'appareil à couper : la liaison Bluetooth, ou ce qui est branché à la prise USB. Rien : une fausse manette créée par un programme, ou rien de sûr.
/// Jamais plus haut que le premier appareil USB : au-dessus, c'est un concentrateur, avec tout ce qui y est branché.
fn racine(lignee: &[(String, bool)]) -> Option<(&'static str, String)> {
    for (i, (id, se_debranche)) in lignee.iter().enumerate() {
        if commence(id, "BTHENUM\\") || commence(id, "BTHLE\\") {
            return Some(("bluetooth", id.clone()));
        }
        if !commence(id, "USB\\") || contient(id, "&MI_") || contient(id, "&IG_") {
            continue;
        }
        let dessus = lignee.get(i + 1).is_some_and(|d| commence(&d.0, "USB\\"));
        return (*se_debranche && !adaptateur(id) && dessus).then(|| ("usb", id.clone()));
    }
    None
}
/// La partie « jeu » d'un appareil composé, qui a aussi un micro ou une prise casque.
fn partie_jeu(lignee: &[(String, bool)]) -> Option<&str> {
    lignee.iter().map(|l| l.0.as_str()).find(|id| commence(id, "USB\\")).filter(|id| contient(id, "&MI_") && !contient(id, "&IG_"))
}
struct Vue {
    usage: u16,
    vendeur: u16,
    nom: String,
    racine: Option<(&'static str, String)>,
    en_parties: bool,
}
/// `xbox` : les places XInput des manettes Xbox sans fil. Elles s'éteignent par là : leur adaptateur USB, lui, reste en place.
fn choisir(vues: &[Vue], xbox: &[u32]) -> Vec<Manette> {
    let autre = |id: &str| vues.iter().any(|v| v.usage != 5 && v.racine.as_ref().is_some_and(|r| meme(&r.1, id))); // aussi souris ou clavier
    let mut liste: Vec<Manette> = vec![];
    for v in vues.iter().filter(|v| v.usage == 5) {
        let Some((lien, id)) = &v.racine else { continue };
        if autre(id) || liste.iter().any(|m| meme(&m.id, id)) || v.vendeur == 0x045E && *lien == "usb" && !xbox.is_empty() {
            continue;
        }
        liste.push(Manette { id: id.clone(), nom: if v.nom.is_empty() { "Manette".into() } else { v.nom.clone() }, lien, etat: "la", vendeur: v.vendeur, garder: false, recharge: v.en_parties });
    }
    if !liste.iter().any(|m| m.lien == "bluetooth" && m.vendeur == 0x045E) {
        liste.extend(xbox.iter().map(|i| Manette { id: format!("xinput:{i}"), nom: "Manette Xbox".into(), lien: "xbox", etat: "la", vendeur: 0x045E, ..Default::default() }));
    }
    let noms: Vec<String> = liste.iter().map(|m| m.nom.clone()).collect();
    for (i, m) in liste.iter_mut().enumerate() {
        let n = 1 + noms[..i].iter().filter(|n| **n == noms[i]).count();
        if n > 1 {
            m.nom += &format!(" {n}");
        }
    }
    liste
}

// -------------------------------------------------------------------- Dans Windows ------

/// Tout ce qui touche Windows passe par là : les essais le remplacent.
trait Monde {
    fn presentes(&mut self) -> Vec<Manette>;
    fn perdues(&mut self) -> Vec<Manette>;
    /// 0 : elle marche. -1 : pas branchée. Sinon le numéro de Windows : 22 désactivée, 47 éjectée.
    fn souci(&mut self, id: &str) -> i32;
    fn retenue(&mut self, id: &str) -> bool;
    /// Sans autorisation. « occupee » : un programme s'en sert.
    fn couper(&mut self, m: &Manette) -> &'static str;
    /// Coupée, sa prise l'alimente-t-elle encore ?
    fn alimentee(&mut self, _id: &str) -> bool {
        false
    }
    /// Revenue alors qu'elle doit rester coupée : personne n'est là pour donner l'autorisation.
    fn recouper(&mut self, m: &Manette) -> &'static str {
        self.couper(m)
    }
    fn forcer(&mut self, id: &str) -> &'static str;
    fn remettre(&mut self, id: &str) -> &'static str;
    fn administrateur(&mut self) -> bool;
}
/// Le vrai. `detail` : ce que Windows a répondu, pour comprendre un échec.
#[derive(Default)]
pub struct Windows {
    pub detail: String,
}
fn xinput<F: Copy>(nom: PCSTR) -> Option<F> {
    // Toutes les fonctions demandées ici ont la taille d'un pointeur : la leur.
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    fonction("xinput1_4.dll", nom).map(|f| unsafe { std::mem::transmute_copy(&f) })
}
fn sans_fil_xbox() -> Vec<u32> {
    let Some(pile) = xinput::<unsafe extern "system" fn(u32, u8, *mut [u8; 2]) -> u32>(s!("XInputGetBatteryInformation")) else { return vec![] };
    (0..4)
        .filter(|i| {
            let mut b = [0u8; 2];
            unsafe { pile(*i, 0, &mut b) == 0 && matches!(b[0], 2 | 3) }
        })
        .collect()
}
fn eteindre_xbox(place: u32) -> i64 {
    // Cette fonction n'a pas de nom dans Windows, seulement un numéro.
    xinput::<unsafe extern "system" fn(u32) -> u32>(PCSTR(103 as _)).map_or(-1, |f| unsafe { f(place) } as i64)
}
fn branchee_xbox(id: &str) -> bool {
    let mut etat = [0u32; 8];
    xinput::<unsafe extern "system" fn(u32, *mut [u32; 8]) -> u32>(s!("XInputGetState")).is_some_and(|f| unsafe { f(place_xbox(id), &mut etat) } == 0)
}
fn place_xbox(id: &str) -> u32 {
    id.chars().last().and_then(|c| c.to_digit(10)).unwrap_or(0)
}
const DESACTIVEE: i32 = 22;
fn souci_du(noeud: u32) -> i32 {
    let (mut etat, mut probleme) = (CM_DEVNODE_STATUS_FLAGS::default(), CM_PROB::default());
    match unsafe { CM_Get_DevNode_Status(&mut etat, &mut probleme, noeud, 0) } {
        CR_SUCCESS => if etat.0 & 0x400 != 0 { probleme.0 as i32 } else { 0 },
        _ => -1,
    }
}
/// Les parties d'un appareil composé qui peuvent être une manette : ni son micro, ni sa prise casque.
fn parties(noeud: u32) -> Vec<u32> {
    const CLASSE: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 9 };
    let mut premier = 0;
    let premier = (unsafe { CM_Get_Child(&mut premier, noeud, 0) } == CR_SUCCESS).then_some(premier);
    let suivant = |n: &u32| {
        let mut s = 0;
        (unsafe { CM_Get_Sibling(&mut s, *n, 0) } == CR_SUCCESS).then_some(s)
    };
    let hid = |n: &u32| contient(&id_de(*n), "&MI_") && hid::propriete(*n, &CLASSE).is_some_and(|c| meme(&crate::appareils::texte_de(&c), "HIDClass"));
    std::iter::successors(premier, suivant).take(32).filter(hid).collect()
}
fn parties_coupees(noeud: u32) -> Vec<u32> {
    parties(noeud).into_iter().filter(|p| souci_du(*p) == DESACTIVEE).collect()
}
/// L'appareil entier, ou sa partie « jeu » si c'est elle qui est coupée.
fn souci(id: &str) -> i32 {
    match noeud(id, false).map(|n| (n, souci_du(n))) {
        Some((n, 0)) if !parties_coupees(n).is_empty() => DESACTIVEE,
        Some((_, s)) => s,
        None => -1,
    }
}
/// La prise donne-t-elle encore tout son courant ? Un appareil arrêté n'en reçoit presque plus.
fn alimentee(id: &str) -> Option<bool> {
    const COURANT: DEVPROPKEY = DEVPROPKEY { fmtid: GUID::from_u128(0xA45C254E_DF1C_4EFD_8020_67D146A850E0), pid: 32 };
    const PLEIN: i32 = 1;
    let c = hid::propriete(noeud(id, false)?, &COURANT)?;
    Some(i32::from_le_bytes(c.get(4..8)?.try_into().ok()?) == PLEIN)
}
fn manettes_hid() -> impl Iterator<Item = hid::Fiche> {
    hid::chercher(|_, _| true).into_iter().filter(|h| h.page == 1 && h.usage == 5)
}
fn lister() -> Vec<Manette> {
    let tous: Vec<hid::Fiche> = hid::chercher(|_, _| true).into_iter().filter(|h| h.page == 1 && matches!(h.usage, 2 | 5 | 6)).collect();
    if !tous.iter().any(|h| h.usage == 5) {
        return vec![];
    }
    let xbox = if tous.iter().any(|h| h.vendeur == 0x045E) { sans_fil_xbox() } else { vec![] };
    let vues: Vec<Vue> = tous
        .iter()
        .map(|h| {
            let nom = nom_manette(h.vendeur, h.produit).unwrap_or(if h.vendeur == 0x045E { "Manette Xbox" } else { &h.nom });
            let l = lignee(&h.chemin);
            Vue { usage: h.usage, vendeur: h.vendeur, nom: nom.into(), racine: racine(&l), en_parties: partie_jeu(&l).is_some() }
        })
        .collect();
    choisir(&vues, &xbox)
}
fn partie(m: &Manette) -> bool {
    match m.lien {
        "usb" => souci(&m.id) != 0,
        "xbox" => !branchee_xbox(&m.id),
        _ => !lister().iter().any(|x| meme(&x.id, &m.id)),
    }
}
/// Le chemin d'un concentrateur USB. Rien : ce n'en est pas un.
fn concentrateur(id: &str, meme_coupe: bool) -> Option<String> {
    const CLASSE: GUID = GUID::from_u128(0xf18a0e88_c30c_11d0_8815_00a0c906bed8);
    let options = if meme_coupe { CM_GET_DEVICE_INTERFACE_LIST_ALL_DEVICES } else { CM_GET_DEVICE_INTERFACE_LIST_PRESENT };
    let (id, mut n) = (large(id), 0);
    unsafe {
        if CM_Get_Device_Interface_List_SizeW(&mut n, &CLASSE, p(&id), options) != CR_SUCCESS || n < 2 {
            return None;
        }
        let mut b = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(&CLASSE, p(&id), &mut b, options) != CR_SUCCESS {
            return None;
        }
        plusieurs(&b).into_iter().next()
    }
}
/// ConfigFlags : le premier bit garde un appareil désactivé, même rebranché, après un redémarrage, ou sans Opti Monor. Il n'est posé que le temps de redémarrer la prise.
fn marquee(id: &str) -> bool {
    noeud(id, true).is_some_and(|n| propriete(n, REGLAGES) & 1 != 0 || parties(n).iter().any(|p| propriete(*p, REGLAGES) & 1 != 0))
}
fn marquer(noeud: u32, coupe: bool) {
    let avant = propriete(noeud, REGLAGES);
    let v = if coupe { avant | 1 } else { avant & !1 };
    if v != avant {
        unsafe { CM_Set_DevNode_Registry_PropertyW(noeud, REGLAGES, Some(&v as *const u32 as _), 4, 0) };
    }
}
/// « USB\VID_xxxx&PID_xxxx\... », l'appareil entier, pas une de ses parties.
fn appareil_entier(id: &str) -> bool {
    let hexa = |s: Option<&str>| s.is_some_and(|s| s.bytes().all(|c| c.is_ascii_hexdigit()));
    commence(id, "USB\\VID_") && hexa(id.get(8..12)) && id.get(12..17).is_some_and(|s| meme(s, "&PID_")) && hexa(id.get(17..21)) && id.get(21..22) == Some("\\") && id.len() > 22 && !id[22..].contains('\\')
}
/// Avant de remettre avec les droits : la liste vient d'un fichier que n'importe quel programme peut écrire. Un appareil USB branché à un concentrateur, et pas un concentrateur.
fn sure(id: &str) -> bool {
    let Some(n) = noeud(id, true) else { return false };
    // Débranché, il n'a plus de parent.
    appareil_entier(id) && concentrateur(id, true).is_none() && parent(n).is_none_or(|p| concentrateur(&id_de(p), true).is_some())
}
fn erreur() -> u32 {
    unsafe { GetLastError() }.0
}
impl Windows {
    fn couper_usb(&mut self, id: &str) -> &'static str {
        let (mut r, mut veto, mut qui) = (CR_SUCCESS, PNP_VETO_TYPE::default(), [0u16; 260]);
        for i in 0..4 {
            // Une lecture de batterie dure moins d'une seconde : elle ne doit pas compter comme un programme qui s'en sert.
            if i > 0 {
                std::thread::sleep(Duration::from_millis(350));
            }
            let Some(n) = noeud(id, false) else { return "introuvable" };
            r = unsafe { CM_Request_Device_EjectW(n, Some(&mut veto), Some(&mut qui), 0) };
            if r != CR_REMOVE_VETOED {
                break;
            }
        }
        self.detail = format!("éjection {}, refus {} {}", r.0, veto.0, etroit(&qui));
        match r {
            CR_REMOVE_VETOED => "occupee",
            CR_ACCESS_DENIED => "droits",
            CR_SUCCESS if attendre(3000, || souci(id) != 0) => "fait",
            _ => "rate",
        }
    }
    fn couper_bluetooth(&mut self, m: &Manette) -> &'static str {
        let apres_dev = m.id.to_ascii_uppercase().split_once("DEV_").and_then(|(_, f)| f.get(..12).map(str::to_string));
        let Some(mut adresse) = [adresse_de(&m.id), apres_dev].into_iter().flatten().find_map(|a| u64::from_str_radix(&a, 16).ok()) else { return "introuvable" };
        if m.vendeur == 0x045E {
            if let [seule] = sans_fil_xbox()[..] {
                eteindre_xbox(seule);
            }
        }
        // Les radios Bluetooth du PC : la première, la suivante, fini.
        let f = |nom| fonction("bthprops.cpl", nom);
        let (Some(premiere), Some(suivante), Some(finir)) = (f(s!("BluetoothFindFirstRadio")), f(s!("BluetoothFindNextRadio")), f(s!("BluetoothFindRadioClose"))) else { return "impossible" };
        unsafe {
            let premiere: unsafe extern "system" fn(*mut u32, *mut HANDLE) -> isize = std::mem::transmute(premiere);
            let suivante: unsafe extern "system" fn(isize, *mut HANDLE) -> i32 = std::mem::transmute(suivante);
            let finir: unsafe extern "system" fn(isize) -> i32 = std::mem::transmute(finir);
            let (mut taille, mut radio, mut fait) = (4u32, HANDLE::default(), false);
            let suite = premiere(&mut taille, &mut radio);
            if suite == 0 {
                self.detail = format!("pas de Bluetooth {}", erreur());
                return "impossible";
            }
            loop {
                const COUPER_LIAISON: u32 = 0x41000C;
                let mut rendu = 0;
                let oui = DeviceIoControl(radio, COUPER_LIAISON, Some(&mut adresse as *mut u64 as _), 8, None, 0, Some(&mut rendu), None).is_ok();
                self.detail = format!("Bluetooth {}", if oui { 0 } else { erreur() });
                fait |= oui;
                let _ = CloseHandle(radio);
                if fait || suivante(suite, &mut radio) == 0 {
                    break;
                }
            }
            finir(suite);
        }
        if attendre(5000, || partie(m)) { "fait" } else { "impossible" }
    }
    /// Désactivée sans rien de définitif. Tenue par un programme : marquée, puis sa prise est redémarrée.
    fn desactiver(&mut self, id: &str, quoi: &[String]) -> &'static str {
        let mut codes = vec![];
        for q in quoi {
            let Some(n) = noeud(q, false) else { return "introuvable" };
            codes.push(unsafe { CM_Disable_DevNode(n, CM_DISABLE_UI_NOT_OK) }.0);
        }
        self.detail = format!("désactivation {codes:?}");
        if codes.iter().all(|c| *c == 0) && attendre(2000, || souci(id) > 0) {
            return "fait";
        }
        /// La marque est enlevée quoi qu'il arrive.
        struct Demarquer<'a>(&'a [String]);
        impl Drop for Demarquer<'_> {
            fn drop(&mut self) {
                self.0.iter().filter_map(|q| noeud(q, true)).for_each(|n| marquer(n, false));
            }
        }
        let _demarquer = Demarquer(quoi);
        quoi.iter().filter_map(|q| noeud(q, true)).for_each(|n| marquer(n, true));
        if noeud(id, false).is_some_and(|n| self.redemarrer(n)) && attendre(6000, || souci(id) == DESACTIVEE) { "fait" } else { "rate" }
    }
    /// Comme si on débranchait et rebranchait le câble : plus aucun programme ne la tient.
    fn redemarrer(&mut self, noeud: u32) -> bool {
        let prise = propriete(noeud, ADRESSE);
        let Some(chemin) = parent(noeud).filter(|_| prise != 0).and_then(|c| concentrateur(&id_de(c), false)) else { return false };
        const ECRIRE: u32 = 0x4000_0000;
        const REDEMARRER_PRISE: u32 = 0x220444;
        let Some(h) = Fichier::ouvrir(&chemin, ECRIRE, false) else {
            self.detail += &format!(", prise {}", erreur());
            return false;
        };
        let (mut port, mut rendu) = ([prise, 0u32], 0);
        let ou = port.as_mut_ptr().cast();
        let fait = unsafe { DeviceIoControl(h.0, REDEMARRER_PRISE, Some(ou as *const _), 8, Some(ou), 8, Some(&mut rendu), None) }.is_ok();
        self.detail += &format!(", prise {}/{}", if fait { 0 } else { erreur() }, port[1]);
        fait
    }
}
impl Monde for Windows {
    fn presentes(&mut self) -> Vec<Manette> {
        lister()
    }
    /// Coupée par câble sans être notée (fichier perdu, application déplacée) : retrouvée ici, pour pouvoir la remettre.
    fn perdues(&mut self) -> Vec<Manette> {
        let une = |id: String| {
            let (v, produit) = identifier(&id).filter(|_| !contient(&id, "&MI_"))?;
            let nom = nom_manette(v, produit)?;
            matches!(souci(&id), DESACTIVEE | 47).then(|| Manette { id, nom: nom.into(), lien: "usb", etat: "coupee", ..Default::default() })
        };
        crate::appareils::presents("USB").into_iter().filter_map(une).collect()
    }
    fn souci(&mut self, id: &str) -> i32 {
        souci(id)
    }
    fn retenue(&mut self, id: &str) -> bool {
        marquee(id)
    }
    fn alimentee(&mut self, id: &str) -> bool {
        alimentee(id) == Some(true)
    }
    fn couper(&mut self, m: &Manette) -> &'static str {
        match m.lien {
            // Sans autorisation, il faudrait l'éjecter tout entière : elle ne se rechargerait plus.
            "usb" if m.recharge => if self.administrateur() { self.forcer(&m.id) } else { "droits" },
            "usb" => self.couper_usb(&m.id),
            "bluetooth" => self.couper_bluetooth(m),
            _ => {
                self.detail = format!("XInput {}", eteindre_xbox(place_xbox(&m.id)));
                if attendre(5000, || partie(m)) { "fait" } else { "impossible" }
            }
        }
    }
    /// Avec l'autorisation de Windows. Rien de définitif : rebranchée, ou une fois le PC redémarré, elle remarche. Si elle doit rester coupée, c'est la surveillance
    /// qui recommence : sans Opti Monor, plus personne ne saurait la remettre.
    fn forcer(&mut self, id: &str) -> &'static str {
        let jeu = |h: hid::Fiche| {
            let l = lignee(&h.chemin);
            racine(&l).filter(|r| meme(&r.1, id)).and_then(|_| partie_jeu(&l).map(str::to_string))
        };
        let mut quoi: Vec<String> = manettes_hid().filter_map(jeu).collect();
        quoi.dedup();
        if quoi.is_empty() {
            quoi.push(id.into());
        }
        self.desactiver(id, &quoi)
    }
    fn recouper(&mut self, m: &Manette) -> &'static str {
        if m.lien == "usb" { self.couper_usb(&m.id) } else { self.couper(m) }
    }
    fn remettre(&mut self, id: &str) -> &'static str {
        if !sure(id) {
            return "introuvable";
        }
        if let Some(n) = noeud(id, true) {
            marquer(n, false);
        }
        let Some(n) = noeud(id, false) else { return if marquee(id) { "rate" } else { "fait" } }; // pas branchée : plus rien ne la retient
        let revenue = || attendre(1500, || souci(id) <= 0);
        let codes: Vec<u32> = parties_coupees(n).into_iter().map(|p| {
            marquer(p, false);
            unsafe { CM_Enable_DevNode(p, 0) }.0
        }).collect();
        self.detail = format!("parties {codes:?}, ");
        if !codes.is_empty() && revenue() {
            return "fait";
        }
        self.detail += &format!("activation {}", unsafe { CM_Enable_DevNode(n, 0) }.0);
        if revenue() {
            return "fait";
        }
        // Éjectée : Windows ne la reprend qu'après l'avoir désactivée.
        let (a, b) = unsafe { (CM_Disable_DevNode(n, CM_DISABLE_UI_NOT_OK), CM_Enable_DevNode(n, 0)) };
        self.detail += &format!(", {}, {}", a.0, b.0);
        if revenue() || self.redemarrer(n) && attendre(6000, || souci(id) == 0) { "fait" } else { "rate" }
    }
    fn administrateur(&mut self) -> bool {
        unsafe { IsUserAnAdmin() }.as_bool()
    }
}

// ------------------------------------------------------------------ Ce qui est coupé ------

#[derive(Clone, Debug, PartialEq)]
struct Notes {
    revient: bool,
    coupees: Vec<Manette>,
}
/// Occupé un instant par un antivirus ou une sauvegarde en ligne : on attend. Toujours occupé : une erreur, jamais une liste vide qui prendrait la place de la vraie.
fn insister<T>(fois: u32, mut quoi: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..fois {
        match quoi() {
            Err(e) if e.kind() != ErrorKind::NotFound => std::thread::sleep(Duration::from_millis(100)),
            r => return r,
        }
    }
    quoi()
}
fn lire_notes(donnees: &Path, fois: u32) -> std::io::Result<Notes> {
    let texte = match insister(fois, || std::fs::read(donnees.join("manettes.tsv"))) {
        Err(e) if e.kind() == ErrorKind::NotFound => vec![],
        r => r?,
    };
    let mut n = Notes { revient: true, coupees: vec![] };
    for l in String::from_utf8_lossy(&texte).trim_start_matches('\u{feff}').lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c[0] == "revient" && c.len() > 1 {
            n.revient = c[1] != "0";
        } else if let Some(lien) = ["usb", "bluetooth", "xbox"].into_iter().find(|x| c.len() >= 4 && *x == c[2]) {
            if !n.coupees.iter().any(|m| meme(&m.id, c[0])) {
                n.coupees.push(Manette { id: c[0].into(), nom: c[1].into(), lien, etat: "coupee", garder: c[3] == "1", ..Default::default() });
            }
        }
    }
    Ok(n)
}
fn changer(donnees: &Path, quoi: impl Fn(&mut Notes)) -> std::io::Result<()> {
    let mut faire = || {
        let mut n = lire_notes(donnees, 20)?;
        quoi(&mut n);
        let mut texte = format!("revient\t{}\n", n.revient as u8);
        for m in &n.coupees {
            texte += &format!("{}\t{}\t{}\t{}\n", m.id, m.nom.replace('\t', " "), m.lien, m.garder as u8);
        }
        insister(20, || poser(&donnees.join("manettes.tsv"), texte.as_bytes()))
    };
    // L'autre ne rend pas son tour : une note en retard vaut mieux qu'aucune.
    crate::verrou::tour("OptiMonor.Manettes", 3000, &mut faire).unwrap_or_else(faire)
}
fn oublier(donnees: &Path, id: &str) -> std::io::Result<()> {
    changer(donnees, |n| n.coupees.retain(|m| !meme(&m.id, id)))
}
pub fn revient(donnees: &Path) -> std::io::Result<bool> {
    Ok(lire_notes(donnees, 20)?.revient)
}
/// Demandé par le fil des fenêtres : il n'attend pas. Illisible à cet instant : comme s'il y en avait une, le programme reste ouvert.
pub fn a_garder(donnees: &Path) -> bool {
    lire_notes(donnees, 0).map_or(true, |n| n.coupees.iter().any(|m| m.garder))
}
/// Branchées ou coupées, avec leur état.
fn toutes_dans(monde: &mut impl Monde, donnees: &Path) -> std::io::Result<Vec<Manette>> {
    let mut liste = monde.presentes();
    let mut autres = lire_notes(donnees, 20)?.coupees;
    autres.extend(monde.perdues());
    for mut c in autres {
        if liste.iter().any(|m| meme(&m.id, &c.id)) {
            continue;
        }
        let souci = if c.lien == "usb" { monde.souci(&c.id) } else { 1 };
        if souci == 0 || souci < 0 && !c.garder && !monde.retenue(&c.id) {
            continue; // elle revient, ou elle est débranchée et rien ne la retient
        }
        c.etat = if souci < 0 { "debranchee" } else { "coupee" };
        c.recharge = c.lien == "usb" && souci > 0 && monde.alimentee(&c.id);
        liste.push(c);
    }
    Ok(liste)
}
pub fn toutes(donnees: &Path) -> std::io::Result<Vec<Manette>> {
    toutes_dans(&mut Windows::default(), donnees)
}

// ---------------------------------------------------------------------- Les demandes ------

/// Avec l'adaptateur Xbox, Windows ne connaît que des places de 1 à 4 : gardée coupée, ce serait aussi la manette de quelqu'un d'autre.
fn gardable(m: &Manette) -> bool {
    m.lien != "xbox"
}
fn demander_dans(monde: &mut impl Monde, donnees: &Path, quoi: &str, id: &str) -> std::io::Result<&'static str> {
    match quoi {
        "revient" => {
            let oui = id != "0";
            changer(donnees, |n| {
                n.revient = oui;
                for m in &mut n.coupees {
                    m.garder = !oui && gardable(m);
                }
            })?;
            Ok("fait")
        }
        "remettre" => {
            let c = toutes_dans(monde, donnees)?.into_iter().find(|m| meme(&m.id, id));
            // Sans fil : c'est son bouton qui la ramène.
            if c.is_none_or(|c| c.lien != "usb" || c.etat != "coupee" && !monde.retenue(id)) {
                oublier(donnees, id)?;
                return Ok("fait");
            }
            if !monde.administrateur() {
                return Ok("droits");
            }
            let r = monde.remettre(id);
            if r == "fait" {
                oublier(donnees, id)?;
            }
            Ok(r)
        }
        "couper" | "forcer" => {
            let Some(mut la) = monde.presentes().into_iter().find(|m| meme(&m.id, id)) else { return Ok("introuvable") };
            la.garder = !revient(donnees)? && gardable(&la);
            let fort = quoi == "forcer" && la.lien == "usb";
            if fort && !monde.administrateur() {
                return Ok("droits");
            }
            changer(donnees, |_| ())?; // si elle ne peut pas être notée, elle n'est pas coupée
            let mot = if fort { monde.forcer(id) } else { monde.couper(&la) };
            if mot == "fait" {
                changer(donnees, |n| {
                    n.coupees.retain(|m| !meme(&m.id, id));
                    n.coupees.push(la.clone());
                })?;
            }
            Ok(mot)
        }
        _ => Ok("impossible"),
    }
}
/// Le mot, et ce que Windows a répondu.
pub fn demander(donnees: &Path, quoi: &str, id: &str) -> (&'static str, String) {
    let mut w = Windows::default();
    match demander_dans(&mut w, donnees, quoi, id) {
        Ok(mot) => (mot, w.detail),
        Err(e) => ("rate", e.to_string()),
    }
}
pub fn ecrire(donnees: &Path) -> std::io::Result<String> {
    let mut s = format!("revient\t{}\r\n", revient(donnees)? as u8);
    for m in toutes(donnees)? {
        s += &format!("{}\t{}\t{}\t{}\t{}\t{}\r\n", m.id, m.nom.replace('\t', " "), m.lien, m.etat, m.garder as u8, m.recharge as u8);
    }
    Ok(s)
}
/// Pose la question de Windows, puis fait le travail dans un autre Batteries.exe.
pub fn avec_autorisation(quoi: &str, id: &str) -> &'static str {
    const NON_MERCI: u32 = 1223;
    if id.contains('"') {
        return "rate";
    }
    match avec_droits(&format!("manette {quoi} \"{id}\""), 40_000) {
        Ok(code) => MOTS.get(code as usize).copied().unwrap_or("rate"),
        Err(NON_MERCI) => "refus",
        Err(_) => "rate",
    }
}

// ------------------------------------------------------------------ Pendant ce temps ------

/// Les manettes coupées, sauf si une autre du même nom marche encore.
static NOMS: Mutex<Vec<String>> = Mutex::new(vec![]);
pub static VITE: Reveil = Reveil::neuf();
/// Le même nom, à un numéro près (« Manette DualSense 2 ») : une DualSense Edge n'est pas une DualSense.
pub fn pareil(logo: &str, nom: &str) -> bool {
    let (l, n) = (logo.to_lowercase(), nom.to_lowercase());
    let numero = |s: &str| s.strip_prefix(' ').is_some_and(|c| !c.is_empty() && c.bytes().all(|x| x.is_ascii_digit()));
    n.strip_prefix(&l).is_some_and(|s| s.is_empty() || numero(s)) || l.contains("xbox") && n.contains("xbox")
}
pub fn est_coupee(logo: &str) -> bool {
    NOMS.lock().unwrap_or_else(|e| e.into_inner()).iter().any(|n| pareil(logo, n))
}
fn nommer(coupees: &[Manette], presentes: &[Manette]) {
    let noms = coupees.iter().filter(|c| !presentes.iter().any(|p| pareil(&c.nom, &p.nom))).map(|c| c.nom.clone()).collect();
    *NOMS.lock().unwrap_or_else(|e| e.into_inner()) = noms;
}
/// Pour une seule lecture, sans rien couper.
pub fn relever(donnees: &Path) {
    if let Ok(n) = lire_notes(donnees, 20) {
        if !n.coupees.is_empty() {
            nommer(&n.coupees, &lister());
        }
    }
}
#[derive(Default)]
struct Garde {
    essais: HashMap<String, u32>,
    tour: u32,
    suivies: String,
}
impl Garde {
    /// Toutes les deux secondes s'il y en a une de coupée : revenue, elle est oubliée, ou coupée encore si c'est ce qui a été demandé.
    /// Rend ce qu'il faut dire : une manette qui n'a pas pu rester coupée.
    fn passer(&mut self, monde: &mut impl Monde, donnees: &Path) -> Result<Option<String>, Error> {
        let mut coupees = vec![];
        for c in lire_notes(donnees, 20)?.coupees {
            // Par câble et débranchée : elle remarchera en la rebranchant, il n'y a plus rien à suivre.
            if c.lien == "usb" && !c.garder && monde.souci(&c.id) < 0 && !monde.retenue(&c.id) { oublier(donnees, &c.id)? } else { coupees.push(c) }
        }
        if coupees.is_empty() {
            nommer(&[], &[]);
            *self = Garde::default();
            return Ok(None);
        }
        let ids = coupees.iter().map(|c| c.id.as_str()).collect::<Vec<_>>().join("\n");
        if ids != self.suivies {
            (self.suivies, self.tour) = (ids, 0);
        }
        // Chercher les manettes interroge tous les appareils : à chaque fois seulement s'il y en a peut-être une à recouper, sinon toutes les dix secondes.
        self.tour += 1;
        if self.tour % 5 != 1 && !coupees.iter().any(|c| if c.lien == "usb" { monde.souci(&c.id) == 0 } else { c.garder }) {
            return Ok(None);
        }
        let mut dire = None;
        let mut presentes = monde.presentes();
        for c in &coupees {
            let Some(i) = presentes.iter().position(|m| meme(&m.id, &c.id)) else { continue };
            let cle = c.id.to_ascii_uppercase();
            if !c.garder {
                oublier(donnees, &c.id)?;
            } else if !lire_notes(donnees, 20)?.coupees.iter().any(|x| meme(&x.id, &c.id) && x.garder) {
                continue; // remise pendant ce temps
            } else if monde.recouper(&presentes[i]) == "fait" {
                self.essais.remove(&cle);
                presentes.remove(i);
            } else {
                let n = self.essais.entry(cle.clone()).or_default();
                *n += 1;
                if *n >= 5 {
                    self.essais.remove(&cle);
                    oublier(donnees, &c.id)?;
                    dire = Some(c.nom.clone());
                }
            }
        }
        nommer(&coupees, &presentes);
        Ok(dire)
    }
}
fn perimee(m: &Manette) -> bool {
    m.lien == "xbox" || m.lien == "bluetooth" && !m.garder
}
/// Une manette sans fil qui revient par son bouton n'a pas à être suivie d'un jour sur l'autre. Une place Xbox, encore moins.
fn commencer(donnees: &Path) {
    if lire_notes(donnees, 20).is_ok_and(|n| n.coupees.iter().any(perimee)) {
        let _ = changer(donnees, |n| n.coupees.retain(|m| !perimee(m)));
    }
}
pub fn surveiller(donnees: &Path, revenue: impl Fn(String)) {
    commencer(donnees);
    let mut g = Garde::default();
    loop {
        if let Ok(Some(nom)) = g.passer(&mut Windows::default(), donnees) {
            revenue(nom);
        }
        VITE.attendre(Duration::from_secs(2));
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    fn l(v: &[(&str, bool)]) -> String {
        racine(&v.iter().map(|x| (x.0.to_string(), x.1)).collect::<Vec<_>>()).map_or("rien".into(), |r| format!("{} {}", r.0, r.1))
    }
    #[test]
    fn racines() {
        assert_eq!(l(&[(r"HID\VID_054C&PID_0DF2&MI_03\9&1", false), (r"USB\VID_054C&PID_0DF2&MI_03\8&1", false), (r"USB\VID_054C&PID_0DF2\7&1", true), (r"USB\VID_05E3&PID_0610\6&1", true)]), r"usb USB\VID_054C&PID_0DF2\7&1");
        let bt = r"BTHENUM\{00001124}_VID&0002054C_PID&0CE6\8&1&0&A0AB51112233_C00000000";
        assert_eq!(l(&[(r"HID\{00001124}_VID&0002054C_PID&0CE6\8&1", false), (bt, false), (r"BTH\MS_BTHBRB\7&1", false), (r"USB\VID_8087&PID_0032\5", true)]), format!("bluetooth {bt}"));
        assert_eq!(l(&[(r"HID\VID_045E&PID_028E&IG_00\3&1", false), (r"USB\VID_045E&PID_028E\01", true), (r"ROOT\SYSTEM\0001", false)]), "rien", "fausse manette créée par un programme");
        assert_eq!(l(&[(r"HID\VID_1234&PID_0001\1", false), (r"ACPI\X\1", false)]), "rien");
        assert_eq!(l(&[(r"HID\VID_1234&PID_0001&MI_00\1", false), (r"USB\VID_1234&PID_0001&MI_00\2", true), (r"USB\VID_1234&PID_0001\3", false), (r"USB\VID_05E3&PID_0610\6&1", true), (r"USB\ROOT_HUB30\5", false)]), "rien", "jamais le concentrateur");
        let xbox = |p: &str| l(&[(r"HID\VID_045E&PID_02FF&IG_00\1", false), (r"USB\VID_045E&PID_02FF&IG_00\2", true), (p, true), (r"USB\ROOT_HUB30\5", false)]);
        assert_eq!((xbox(r"USB\VID_045E&PID_02FE\3").as_str(), xbox(r"USB\VID_045E&PID_0B12\3").as_str()), ("rien", r"usb USB\VID_045E&PID_0B12\3"), "l'adaptateur, puis le câble");
        assert!(appareil_entier(r"usb\vid_054c&pid_0df2\7&1") && !appareil_entier(r"USB\VID_054C&PID_0DF2&MI_03\8&1") && !appareil_entier(r"USB\ROOT_HUB30\5") && !appareil_entier(r"USB\VID_054C&PID_0DF2\") && !appareil_entier(r"USB\VID_054C&PID_0DF2\a\b"));
    }
    #[test]
    fn partie_seule() {
        let p = |v: &[&str]| partie_jeu(&v.iter().map(|x| (x.to_string(), false)).collect::<Vec<_>>()).map(str::to_string);
        // Une DualSense Edge : sa partie « jeu » est à côté de son micro et de sa prise casque.
        assert_eq!(p(&[r"HID\VID_054C&PID_0DF2&MI_03\9&1", r"USB\VID_054C&PID_0DF2&MI_03\8&1", r"USB\VID_054C&PID_0DF2\7&1"]).as_deref(), Some(r"USB\VID_054C&PID_0DF2&MI_03\8&1"));
        assert_eq!(p(&[r"HID\VID_054C&PID_0BA0\9&1", r"USB\VID_054C&PID_0BA0\7&1"]), None, "d'un seul tenant");
        assert_eq!(p(&[r"HID\VID_045E&PID_02FF&IG_00\1", r"USB\VID_045E&PID_02FF&IG_00\2", r"USB\VID_045E&PID_0B12\3"]), None, "une manette Xbox");
        assert_eq!(p(&[r"HID\{00001124}_VID&0002054C_PID&0CE6\8&1", r"BTHENUM\{1}\2"]), None, "sans fil");
        let v = |oui| Vue { usage: 5, vendeur: 1, nom: "Pad".into(), racine: Some(("usb", r"USB\A".into())), en_parties: oui };
        assert!(choisir(&[v(true)], &[])[0].recharge && !choisir(&[v(false)], &[])[0].recharge);
    }
    /// Seulement regarder : rien n'est coupé.
    #[test]
    #[ignore]
    fn vraies_manettes() {
        for m in lister() {
            let n = noeud(&m.id, false).unwrap_or_default();
            println!("{} {} se recharge {} ; souci {} ; alimentée {:?} ; parties {:?}", m.nom, m.lien, m.recharge, souci(&m.id), alimentee(&m.id), parties(n).into_iter().map(id_de).map(|i| i.split('\\').nth(1).unwrap_or_default().to_string()).collect::<Vec<_>>());
        }
    }
    #[test]
    fn choix() {
        let v = |usage, vendeur, nom: &str, r: Option<(&'static str, &str)>| Vue { usage, vendeur, nom: nom.into(), racine: r.map(|r| (r.0, r.1.into())), en_parties: false };
        let dire = |vues: &[Vue], xbox: &[u32]| choisir(vues, xbox).iter().map(|m| format!("{} [{} {}]", m.nom, m.lien, m.id)).collect::<Vec<_>>().join(", ");
        let u = |id| Some(("usb", id));
        assert_eq!(dire(&[v(5, 1, "Clavier", u(r"USB\A")), v(6, 1, "Clavier", u(r"USB\a")), v(2, 2, "Souris", u(r"USB\B")), v(5, 2, "Souris", u(r"USB\B")), v(5, 3, "Pad", u(r"USB\C")), v(5, 3, "Pad", u(r"USB\C"))], &[]), r"Pad [usb USB\C]");
        assert_eq!(dire(&[v(5, 1, "Manette DualSense", u(r"USB\A")), v(5, 1, "Manette DualSense", u(r"USB\B")), v(5, 1, "", u(r"USB\C")), v(5, 1, "Fausse", None)], &[]), r"Manette DualSense [usb USB\A], Manette DualSense 2 [usb USB\B], Manette [usb USB\C]");
        assert_eq!(dire(&[v(5, 0x45E, "Manette Xbox", u(r"USB\ADAPTATEUR"))], &[0, 2]), "Manette Xbox [xbox xinput:0], Manette Xbox 2 [xbox xinput:2]");
        assert_eq!(dire(&[v(5, 0x45E, "Manette Xbox", u(r"USB\CABLE"))], &[]), r"Manette Xbox [usb USB\CABLE]");
        let bt = r"BTHENUM\{1}_VID&0002045E_PID&02E0\1&A0AB51112233_C0";
        assert_eq!(dire(&[v(5, 0x45E, "Manette Xbox", Some(("bluetooth", bt)))], &[0]), format!("Manette Xbox [bluetooth {bt}]"));
    }
    #[test]
    fn noms() {
        assert!(pareil("Manette DualSense", "manette dualsense 2") && !pareil("Manette DualSense", "Manette DualSense Edge") && !pareil("Manette DualSense", "Manette DualSense ") && pareil("Xbox Wireless", "Manette Xbox 3"));
    }

    /// Aucune vraie manette n'est touchée : tout ce qui parle à Windows est remplacé ici.
    #[derive(Default)]
    struct Faux {
        la: Vec<(&'static str, &'static str, &'static str)>,
        perdues: Vec<(&'static str, &'static str, &'static str)>,
        soucis: HashMap<String, i32>,
        retenues: Vec<&'static str>,
        mot: &'static str,
        admin: bool,
        /// Faites de plusieurs parties : elles se rechargent même coupées.
        en_parties: bool,
        gestes: Vec<String>,
    }
    fn faite(m: &(&'static str, &'static str, &'static str)) -> Manette {
        Manette { id: m.0.into(), nom: m.1.into(), lien: m.2, etat: "la", ..Default::default() }
    }
    impl Faux {
        fn partir(&mut self, id: &str) {
            self.la.retain(|m| m.0 != id);
            self.soucis.insert(id.into(), 47);
        }
    }
    impl Monde for Faux {
        fn presentes(&mut self) -> Vec<Manette> {
            self.la.iter().map(|m| Manette { recharge: self.en_parties, ..faite(m) }).collect()
        }
        fn perdues(&mut self) -> Vec<Manette> {
            self.perdues.iter().map(faite).collect()
        }
        fn souci(&mut self, id: &str) -> i32 {
            self.soucis.iter().find(|s| meme(s.0, id)).map_or(-1, |s| *s.1)
        }
        fn retenue(&mut self, id: &str) -> bool {
            self.retenues.contains(&id)
        }
        fn alimentee(&mut self, _id: &str) -> bool {
            self.en_parties
        }
        fn couper(&mut self, m: &Manette) -> &'static str {
            if m.recharge {
                return "droits";
            }
            self.gestes.push(format!("coupe {}", m.lien));
            if self.mot == "fait" {
                self.partir(&m.id);
            }
            self.mot
        }
        fn recouper(&mut self, m: &Manette) -> &'static str {
            self.couper(&Manette { recharge: false, ..m.clone() })
        }
        fn forcer(&mut self, id: &str) -> &'static str {
            self.gestes.push("force".into());
            self.partir(id);
            "fait"
        }
        fn remettre(&mut self, id: &str) -> &'static str {
            self.gestes.push("rallume".into());
            self.soucis.insert(id.into(), 0);
            "fait"
        }
        fn administrateur(&mut self) -> bool {
            self.admin
        }
    }
    struct Scene {
        m: Faux,
        g: Garde,
        d: std::path::PathBuf,
    }
    impl Scene {
        fn demander(&mut self, quoi: &str, id: &str) -> String {
            self.m.gestes.clear();
            let r = demander_dans(&mut self.m, &self.d, quoi, id).unwrap_or("erreur");
            if self.m.gestes.is_empty() { r.into() } else { format!("{r} ({})", self.m.gestes.join(", ")) }
        }
        fn etat(&mut self) -> String {
            toutes_dans(&mut self.m, &self.d).unwrap().iter().map(|m| format!("{} {}{}", m.nom, m.etat, if m.garder { " gardée" } else { "" })).collect::<Vec<_>>().join(", ")
        }
        fn passer(&mut self) -> String {
            self.m.gestes.clear();
            let r = self.g.passer(&mut self.m, &self.d).unwrap().unwrap_or_default();
            r + &self.m.gestes.join(", ")
        }
        fn notes(&self) -> String {
            std::fs::read_to_string(self.d.join("manettes.tsv")).unwrap().trim().into()
        }
    }
    #[test]
    fn histoire() {
        const EDGE: (&str, &str, &str) = (r"USB\EDGE", "Manette DualSense Edge", "usb");
        const DS: (&str, &str, &str) = (r"BTHENUM\DS", "Manette DualSense", "bluetooth");
        let deux = || vec![EDGE, DS];
        let d = std::env::temp_dir().join(format!("opti-logos-manettes-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let mut s = Scene { m: Faux { la: deux(), mot: "fait", ..Default::default() }, g: Garde::default(), d: d.clone() };
        assert_eq!((s.etat().as_str(), revient(&d).unwrap(), a_garder(&d)), ("Manette DualSense Edge la, Manette DualSense la", true, false));
        // Vu pour de vrai : notée en majuscules, retrouvée par Windows en minuscules, elle était deux fois dans le menu.
        s.demander("couper", EDGE.0);
        s.m.perdues = vec![(r"USB\edge", EDGE.1, "usb")];
        assert_eq!(s.etat(), "Manette DualSense la, Manette DualSense Edge coupee");
        s.m.admin = true;
        assert_eq!((s.demander("remettre", r"USB\edge").as_str(), s.notes().as_str()), ("fait (rallume)", "revient\t1"));
        (s.m.perdues, s.m.admin, s.m.la) = (vec![], false, deux());
        s.m.soucis.clear();
        assert_eq!((s.demander("couper", r"USB\SOURIS").as_str(), s.demander("effacer", EDGE.0).as_str()), ("introuvable", "impossible"));
        s.m.mot = "occupee";
        assert_eq!((s.demander("couper", EDGE.0).as_str(), s.etat().as_str()), ("occupee (coupe usb)", "Manette DualSense Edge la, Manette DualSense la"), "un programme s'en sert : rien n'est noté");
        assert_eq!(s.demander("forcer", EDGE.0), "droits");
        s.m.admin = true;
        assert_eq!((s.demander("forcer", EDGE.0).as_str(), s.etat().as_str()), ("fait (force)", "Manette DualSense la, Manette DualSense Edge coupee"));
        s.passer();
        assert!(est_coupee(EDGE.1) && !est_coupee(DS.1), "son logo pâlit, pas celui de l'autre");
        s.m.admin = false;
        assert_eq!(s.demander("remettre", EDGE.0), "droits");
        s.m.admin = true;
        assert_eq!(s.demander("remettre", EDGE.0), "fait (rallume)");
        // Rebranchée : elle revient toute seule.
        (s.m.la, s.m.admin, s.m.mot) = (deux(), false, "fait");
        assert_eq!(s.demander("couper", EDGE.0), "fait (coupe usb)");
        s.m.la = deux();
        s.m.soucis.insert(EDGE.0.into(), 0);
        assert_eq!((s.passer().as_str(), s.etat().as_str()), ("", "Manette DualSense Edge la, Manette DualSense la"));
        assert_eq!(s.passer(), "");
        assert!(!est_coupee(EDGE.1));
        // Option coupée : revenue par son bouton, elle est recoupée.
        assert_eq!([s.demander("revient", "0"), s.demander("couper", DS.0)], ["fait", "fait (coupe bluetooth)"]);
        let gardee = "Manette DualSense Edge la, Manette DualSense coupee gardée";
        assert_eq!(s.etat(), gardee);
        s.m.la = deux();
        assert_eq!((s.passer().as_str(), s.etat().as_str()), ("coupe bluetooth", gardee));
        assert!(a_garder(&d));
        assert_eq!(s.demander("remettre", DS.0), "fait");
        assert!(!a_garder(&d));
        s.m.la = deux();
        assert_eq!(s.passer(), "", "remise : son bouton marche de nouveau");
        // Elle ne veut pas rester coupée : cinq essais, puis c'est dit.
        s.demander("couper", EDGE.0);
        (s.m.la, s.m.mot) = (deux(), "occupee");
        s.m.soucis.insert(EDGE.0.into(), 0);
        assert_eq!([0; 5].map(|_| s.passer()), ["coupe usb", "coupe usb", "coupe usb", "coupe usb", "Manette DualSense Edgecoupe usb"]);
        assert_eq!(s.etat(), "Manette DualSense Edge la, Manette DualSense la");
        // Gardée et débranchée ; l'option change ce qui est déjà coupé.
        s.m.mot = "fait";
        s.demander("couper", EDGE.0);
        s.m.soucis.clear();
        assert_eq!(s.etat(), "Manette DualSense la, Manette DualSense Edge debranchee gardée");
        assert_eq!((s.demander("revient", "1").as_str(), s.etat().as_str()), ("fait", "Manette DualSense la"));
        // Débranchée mais retenue par Windows : elle reste dans la liste, et se remet avec les droits.
        s.m.la = deux();
        s.demander("couper", EDGE.0);
        s.m.soucis.clear();
        s.m.retenues = vec![EDGE.0];
        assert_eq!((s.passer().as_str(), s.etat().as_str()), ("", "Manette DualSense la, Manette DualSense Edge debranchee"));
        assert_eq!(s.demander("remettre", EDGE.0), "droits");
        s.m.admin = true;
        assert_eq!(s.demander("remettre", EDGE.0), "fait (rallume)");
        s.m.la = deux();
        s.demander("couper", EDGE.0);
        s.m.soucis.clear();
        s.m.retenues.clear();
        s.passer();
        assert_eq!(s.notes(), "revient\t1", "débranchée et libre : oubliée");
        // Faite de plusieurs parties : seule celle du jeu est coupée, avec l'autorisation, et elle se recharge.
        s.m.la = deux();
        (s.m.admin, s.m.en_parties) = (false, true);
        assert_eq!((s.demander("couper", EDGE.0).as_str(), s.notes().as_str()), ("droits", "revient\t1"));
        s.m.admin = true;
        assert_eq!((s.demander("forcer", EDGE.0).as_str(), s.etat().as_str()), ("fait (force)", "Manette DualSense la, Manette DualSense Edge coupee"));
        assert!(toutes_dans(&mut s.m, &d).unwrap()[1].recharge);
        s.m.en_parties = false;
        assert!(!toutes_dans(&mut s.m, &d).unwrap()[1].recharge, "sa prise s'est endormie : c'est dit");
        assert_eq!(s.demander("remettre", EDGE.0), "fait (rallume)");
        // Gardée coupée puis rebranchée : personne n'est là pour l'autorisation, elle est éjectée.
        (s.m.la, s.m.admin, s.m.en_parties) = (deux(), true, true);
        s.demander("revient", "0");
        s.demander("forcer", EDGE.0);
        (s.m.la, s.m.admin) = (deux(), false);
        s.m.soucis.insert(EDGE.0.into(), 0);
        assert_eq!(s.passer(), "coupe usb");
        s.m.admin = true;
        assert_eq!([s.demander("remettre", EDGE.0), s.demander("revient", "1")], ["fait (rallume)", "fait"]);
        (s.m.admin, s.m.en_parties) = (false, false);
        s.m.soucis.clear();
        // Adaptateur Xbox : jamais gardée coupée, sa place peut servir à une autre.
        const XBOX: (&str, &str, &str) = ("xinput:0", "Manette Xbox", "xbox");
        s.m.la = vec![XBOX];
        s.demander("revient", "0");
        assert_eq!((s.demander("couper", XBOX.0).as_str(), a_garder(&d)), ("fait (coupe xbox)", false));
        s.m.la = vec![XBOX];
        assert_eq!(s.passer(), "");
        // Liste tenue par un autre programme : rien n'est coupé, rien n'est oublié.
        s.demander("revient", "1");
        s.m.la = deux();
        s.demander("couper", EDGE.0);
        let notes = s.notes();
        use std::os::windows::fs::OpenOptionsExt;
        let tenue = std::fs::OpenOptions::new().read(true).share_mode(0).open(d.join("manettes.tsv")).unwrap();
        assert_eq!((s.demander("couper", DS.0).as_str(), s.m.gestes.len(), a_garder(&d)), ("erreur", 0, true));
        drop(tenue);
        assert_eq!((s.notes(), std::fs::read_dir(&d).unwrap().count()), (notes, 1));
        // Notes abîmées.
        s.m.la = vec![DS];
        s.m.soucis.clear();
        std::fs::write(d.join("manettes.tsv"), "revient\t0\nx\n\t\t\t\nUSB\\Z\tPad\tdisque\t1\nUSB\\Y\tPad\tusb\t1\n").unwrap();
        assert_eq!(s.etat(), "Manette DualSense la, Pad debranchee gardée");
        // D'un jour sur l'autre : une manette sans fil qui revient par son bouton n'est plus suivie, une manette gardée coupée l'est.
        std::fs::write(d.join("manettes.tsv"), "revient\t1\nBTHENUM\\A\tA\tbluetooth\t0\nxinput:1\tB\txbox\t0\nBTHENUM\\C\tC\tbluetooth\t1\n").unwrap();
        commencer(&d);
        assert_eq!(s.notes(), "revient\t1\nBTHENUM\\C\tC\tbluetooth\t1");
        std::fs::remove_dir_all(d).unwrap();
    }
}
