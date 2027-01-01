//! Onglet Périphériques : désactiver ou réactiver un appareil, comme dans le Gestionnaire de périphériques. Même contenu que Peripheriques.ps1 et la partie « peripheriques » de Lecture.cs.
//!   - les « contrôleurs audio, vidéo et jeu » branchés, pour éviter les doublons dans la liste des sons ;
//!   - six périphériques système dont beaucoup de PC n'ont pas besoin. Les autres ne sont jamais proposés.
use super::*;
use crate::choix::Ligne as Resume;
use crate::donnees::{liste, mot};
use crate::moteur::dire_etat;
use crate::pc;
use crate::reseau::{self, Carte};
use serde_json::json;
use std::collections::HashMap;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::*;

pub const TEXTES: &[(&str, &str)] = &[
    ("Fait d'un clic ce qui se règle d'habitude à la main dans l'onglet « Avancé » de la carte : moins d'économies d'énergie et moins d'attente. L'effet dépend du PC et de la connexion. Si c'est moins bien, un clic remet tout.", "Does in one click what is usually set by hand in the card's \"Advanced\" tab: less power saving and less waiting. The effect depends on the PC and the connection. If it is worse, one click puts everything back."),
    ("Aucune carte réseau reliée en ce moment.", "No network card connected right now."),
    ("Par câble, à %1.", "Wired, at %1."),
    ("En Wi-Fi, à %1.", "Wi-Fi, at %1."),
    ("Réglée pour le jeu", "Set for gaming"),
    ("1 réglage à changer", "1 setting to change"),
    ("%1 réglages à changer", "%1 settings to change"),
    ("Régler pour le jeu", "Set for gaming"),
    ("Remettre comme avant", "Put back as before"),
    ("Régler la carte réseau ?", "Set the network card?"),
    ("Remettre la carte réseau comme avant ?", "Put the network card back as before?"),
    ("Internet va se couper quelques secondes : pas pendant une partie ni un téléchargement. S'il ne revient pas, tout est remis comme avant.", "The internet will drop for a few seconds: not during a game or a download. If it does not come back, everything is put back as before."),
    ("\n\nLe PC ne pourra plus être allumé à distance par le réseau.", "\n\nThe PC can no longer be turned on remotely over the network."),
    ("Réglage de la carte réseau...", "Setting the network card..."),
    ("La connexion ne revenait pas : la carte réseau est remise comme avant.", "The connection was not coming back: the network card is as it was before."),
    ("Carte réseau réglée.", "Network card set."),
    ("Carte réseau remise comme avant.", "Network card put back as before."),
    ("La carte réseau n'a pas pu être réglée : %1", "The network card could not be set: %1"),
    ("Windows n'a pas gardé ce réglage.", "Windows did not keep this setting."),
    ("Oui", "Yes"),
    ("Windows peut éteindre la carte pour économiser", "Windows can turn off the card to save power"),
];
pub const ADMIN: &[(&str, crate::admin::Travail)] = &[("peripheriques", changer)];

/// Service Windows de l'appareil, et à qui il sert. L'ordre est celui de l'affichage.
const SYSTEME: [(&str, &str); 6] = [
    ("rdpbus", "Sert quand tu te connectes à ce PC depuis un autre, avec le Bureau à distance : disques et imprimantes partagés."),
    ("CompositeBus", "Relie certains appareils virtuels. Rarement utile : si l'un d'eux ne marche plus, réactive-le."),
    ("umbus", "Certains appareils passent par lui, par exemple des imprimantes ou des téléphones."),
    ("NdisVirtualBus", "Cartes réseau virtuelles : machines virtuelles, parfois un VPN ou le partage de connexion."),
    ("vdrvroot", "Sans lui, Windows ne peut plus ouvrir les fichiers ISO ni les disques virtuels (VHD)."),
    ("Vid", "Nécessaire aux machines virtuelles : Hyper-V, WSL2, Docker, Bac à sable Windows."),
];
/// L'état de chaque appareil avant le premier changement : son identifiant, « Active » ou « Desactive ».
const FICHIER: &str = "peripheriques.json";

// ------------------------------------------------------------------- Lecture ------

/// Un appareil branché, comme Windows le donne.
#[derive(Clone, Debug, Default)]
struct Brut {
    id: String,
    nom: String,
    fabricant: String,
    service: String,
    parent: String,
    probleme: u32,
    /// Désactivé, même si ça attend un redémarrage.
    coupe: bool,
    bus: i32,
    adresse: i32,
}
/// Tout ce que Windows dit des appareils qui nous intéressent.
#[derive(Clone, Debug, Default)]
struct Brutes {
    audio: Vec<Brut>,
    systeme: Vec<Brut>,
    /// Les sorties et les micros de la liste des sons.
    sons: Vec<Brut>,
    cartes: Vec<Brut>,
    /// La sortie et le micro choisis dans Windows.
    actuels: [String; 2],
}

const GENERAL: u128 = 0xa45c254e_df1c_4efd_8020_67d146a850e0;
unsafe fn propriete(liste: HDEVINFO, info: &SP_DEVINFO_DATA, famille: u128, numero: u32) -> Vec<u8> {
    let cle = windows::Win32::Foundation::DEVPROPKEY { fmtid: GUID::from_u128(famille), pid: numero };
    let (mut genre, mut utile) = (DEVPROPTYPE(0), 0);
    unsafe {
        let _ = SetupDiGetDevicePropertyW(liste, info, &cle, &mut genre, None, Some(&mut utile), 0);
        let mut b = vec![0u8; utile as usize];
        if utile == 0 || SetupDiGetDevicePropertyW(liste, info, &cle, &mut genre, Some(&mut b), None, 0).is_err() {
            return vec![];
        }
        b
    }
}
/// Les appareils branchés de cette classe.
fn classe(genre: u128) -> Vec<Brut> {
    let mut v = vec![];
    unsafe {
        let genre = GUID::from_u128(genre);
        let Ok(l) = SetupDiGetClassDevsW(Some(&genre), None, None, DIGCF_PRESENT) else { return v };
        let mut info = SP_DEVINFO_DATA { cbSize: size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
        for i in 0.. {
            if SetupDiEnumDeviceInfo(l, i, &mut info).is_err() {
                break;
            }
            let mut id = [0u16; 400];
            if SetupDiGetDeviceInstanceIdW(l, &info, Some(&mut id), None).is_err() {
                continue;
            }
            let texte = |famille, n| {
                let u: Vec<u16> = propriete(l, &info, famille, n).chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                pc::u16z(&u)
            };
            let nombre = |n| propriete(l, &info, GENERAL, n).first_chunk::<4>().map_or(-1, |b| i32::from_le_bytes(*b));
            let (mut etat, mut probleme) = (CM_DEVNODE_STATUS_FLAGS(0), CM_PROB(0));
            let _ = CM_Get_DevNode_Status(&mut etat, &mut probleme, info.DevInst, 0);
            let joli = texte(GENERAL, 14);
            v.push(Brut {
                id: pc::u16z(&id),
                nom: if joli.is_empty() { texte(GENERAL, 2) } else { joli },
                fabricant: texte(GENERAL, 13),
                service: texte(GENERAL, 6),
                parent: texte(0x4340a6c5_93fa_4706_972c_7b648008a5a7, 8),
                probleme: probleme.0,
                coupe: nombre(12).max(0) & 1 != 0,
                bus: nombre(23),
                adresse: nombre(30),
            });
        }
        let _ = SetupDiDestroyDeviceInfoList(l);
    }
    v
}
/// La sortie (0) ou le micro (1) choisi dans Windows, sous la forme `SWD\MMDEVAPI\{...}`. L'interface est appelée par le rang de ses fonctions.
fn son_actuel(sens: i32) -> String {
    use std::ffi::c_void;
    use windows::Win32::System::Com::*;
    pc::com();
    let f = || -> Result<String> {
        unsafe {
            let liste: IUnknown = CoCreateInstance(&GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e), None, CLSCTX_ALL)?;
            let mut o: *mut c_void = std::ptr::null_mut();
            liste.query(&GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6), &mut o).ok()?;
            let liste = IUnknown::from_raw(o);
            let rang = |x: &IUnknown, n: usize| *(*(x.as_raw() as *const *const *const c_void)).add(n);
            // IMMDeviceEnumerator::GetDefaultAudioEndpoint, pour le rôle « multimédia ».
            let trouver: unsafe extern "system" fn(*mut c_void, i32, i32, *mut *mut c_void) -> HRESULT = std::mem::transmute(rang(&liste, 4));
            let mut a: *mut c_void = std::ptr::null_mut();
            trouver(liste.as_raw(), sens, 1, &mut a).ok()?;
            let a = IUnknown::from_raw(a);
            // IMMDevice::GetId
            let nommer: unsafe extern "system" fn(*mut c_void, *mut PWSTR) -> HRESULT = std::mem::transmute(rang(&a, 5));
            let mut id = PWSTR::null();
            nommer(a.as_raw(), &mut id).ok()?;
            let s = id.to_string().unwrap_or_default();
            CoTaskMemFree(Some(id.0 as _));
            Ok(format!("SWD\\MMDEVAPI\\{s}"))
        }
    };
    f().unwrap_or_default()
}
/// Pendant un essai, ce qui a été changé « pour de faux ».
static FAUX: Mutex<Option<HashMap<String, bool>>> = Mutex::new(None);
fn lire_windows() -> Brutes {
    let mut b = Brutes {
        audio: classe(0x4d36e96c_e325_11ce_bfc1_08002be10318),
        systeme: classe(0x4d36e97d_e325_11ce_bfc1_08002be10318),
        sons: classe(0xc166523c_fe0c_4a94_a586_f1a80cfbbf3e),
        cartes: classe(0x4d36e968_e325_11ce_bfc1_08002be10318),
        actuels: [son_actuel(0), son_actuel(1)],
    };
    if pc::a_blanc() {
        let f = FAUX.lock().unwrap_or_else(|e| e.into_inner());
        for (id, oui) in f.iter().flatten() {
            for a in b.audio.iter_mut().chain(&mut b.systeme).filter(|a| a.id == *id) {
                (a.coupe, a.probleme) = (!oui, if *oui { 0 } else { 22 });
            }
        }
    }
    b
}

/// Un appareil que l'onglet propose.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Appareil {
    pub id: String,
    pub nom: String,
    pub detail: String,
    pub audio: bool,
    pub actif: bool,
    /// Coupé pour Windows mais encore en marche, ou l'inverse : ce sera fait au prochain redémarrage.
    pub attente: bool,
    pub probleme: u32,
    /// Il sert en ce moment : « Sortie son actuelle », « Micro actuel ».
    pub usages: Vec<&'static str>,
}
fn cle(actif: bool) -> &'static str {
    if actif { "Active" } else { "Desactive" }
}
fn debut(s: &str, d: &str) -> bool {
    s.get(..d.len()).is_some_and(|x| x.eq_ignore_ascii_case(d))
}
/// `PCI\VEN_1002&DEV_744C…` ou `HDAUDIO\FUNC_01&VEN_1002…` : 1002
fn marque(id: &str) -> Option<String> {
    let id = id.to_uppercase();
    id.split("VEN_").nth(1)?.get(..4).map(String::from)
}
/// Le son d'une carte graphique vient du même fabricant qu'elle. S'il y en a deux, on compare l'emplacement PCI.
fn carte_du_son<'a>(a: &Brut, b: &'a Brutes) -> Option<&'a Brut> {
    let m = marque(&a.id).filter(|_| debut(&a.id, "HDAUDIO"))?;
    let cartes: Vec<&Brut> = b.cartes.iter().filter(|c| marque(&c.id).as_ref() == Some(&m)).collect();
    if let [seule] = cartes.as_slice() {
        return Some(seule);
    }
    let controleur = b.systeme.iter().find(|s| s.id.eq_ignore_ascii_case(&a.parent))?;
    cartes.into_iter().find(|c| c.bus == controleur.bus && c.adresse >> 16 == controleur.adresse >> 16)
}
fn origine(a: &Brut, carte: Option<&Brut>) -> String {
    if let Some(c) = carte.filter(|c| !c.nom.is_empty()) {
        return tf("Son envoyé à l'écran par le câble HDMI ou DisplayPort, depuis %1.", &[&c.nom]);
    }
    // DualSense et DualSense Edge.
    if debut(&a.id, "USB\\VID_054C&PID_0CE6") || debut(&a.id, "USB\\VID_054C&PID_0DF2") {
        return t("Son de la manette, en USB. Certains jeux passent par lui pour les vibrations fines.");
    }
    match () {
        _ if debut(&a.id, "USB\\") => t("Appareil USB."),
        _ if debut(&a.id, "BTH") => t("Appareil Bluetooth."),
        _ if debut(&a.id, "HDAUDIO\\") => t("Prises casque, micro et enceintes de la carte mère."),
        _ if debut(&a.id, "ROOT\\") => tf("Appareil virtuel, ajouté par un logiciel (%1).", &[&a.fabricant]),
        _ => tf("Audio du PC (%1).", &[&a.fabricant]),
    }
}
/// « Haut-parleurs (HyperX (USB)) » : « Haut-parleurs »
fn sans_parenthese(s: &str) -> &str {
    let mut n = 0;
    if s.ends_with(')') {
        for (i, c) in s.char_indices().rev() {
            n += match c {
                ')' => 1,
                '(' => -1,
                _ => 0,
            };
            if n == 0 {
                return s[..i].trim_end();
            }
        }
    }
    s
}
/// Seulement les appareils que l'onglet propose, dans l'ordre où il les montre.
fn proposer(b: &Brutes) -> Vec<Appareil> {
    let un = |a: &Brut, audio: bool, detail: String, usages| Appareil {
        id: a.id.clone(),
        nom: a.nom.clone(),
        detail,
        audio,
        actif: !a.coupe && a.probleme != 22,
        attente: a.probleme == 14 || (a.coupe && a.probleme != 22),
        probleme: a.probleme,
        usages,
    };
    let mut v: Vec<Appareil> = vec![];
    // « SW\ » : des morceaux de Windows, pas des appareils.
    for a in b.audio.iter().filter(|a| !debut(&a.id, "SW\\")) {
        let siens: Vec<&Brut> = b.sons.iter().filter(|s| s.parent.eq_ignore_ascii_case(&a.id)).collect();
        let mut noms: Vec<&str> = siens.iter().map(|s| sans_parenthese(&s.nom)).collect();
        noms.sort_by_key(|n| n.to_lowercase());
        noms.dedup_by_key(|n| n.to_lowercase());
        let sert = |n: usize| !b.actuels[n].is_empty() && siens.iter().any(|s| s.id.eq_ignore_ascii_case(&b.actuels[n]));
        let usages = ["Sortie son actuelle", "Micro actuel"].into_iter().enumerate().filter(|(n, _)| sert(*n)).map(|x| x.1).collect();
        let liste = if noms.is_empty() { String::new() } else { tf(" Dans la liste des sons : %1.", &[&noms.join(", ")]) };
        v.push(un(a, true, origine(a, carte_du_son(a, b)) + &liste, usages));
    }
    v.sort_by_key(|a| (a.nom.to_lowercase(), a.id.to_lowercase()));
    for (service, utilite) in SYSTEME {
        v.extend(b.systeme.iter().filter(|a| debut(&a.id, "ROOT\\") && a.service.eq_ignore_ascii_case(service)).map(|a| un(a, false, t(utilite), vec![])));
    }
    v
}
/// Ce que l'onglet propose sur ce PC. Un dixième de seconde : à lire à part.
pub fn lire() -> Vec<Appareil> {
    proposer(&lire_windows())
}

// ---------------------------------------------------------------- Changement ------

/// Avec l'autorisation de Windows. Un appareil que l'onglet ne propose pas est ignoré, même s'il est demandé.
fn changer(v: &Value, _: &Dossier, _: &mut dyn FnMut(Value)) -> Rendu<Value> {
    let proposes = lire();
    for (demandes, oui) in [(&v["coupes"], false), (&v["remis"], true)] {
        for id in liste(demandes).into_iter().map(mot).filter(|id| proposes.iter().any(|a| a.id == *id)) {
            regler(&id, oui);
        }
    }
    Ok(Value::Null)
}
/// Pas pnputil en premier : pour lui, un périphérique système désactivé est « déconnecté », et il refuse d'y toucher. Une erreur n'arrête pas la suite : la relecture dira ce qui n'a pas changé.
fn regler(id: &str, oui: bool) {
    let objet = format!("Win32_PnPEntity.DeviceID=\"{}\"", id.replace('\\', "\\\\").replace('"', "\\\""));
    let r = pc::wmi_appeler("ROOT\\CIMV2", &objet, if oui { "Enable" } else { "Disable" }, &[]);
    if pc::a_blanc() {
        FAUX.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(id.into(), oui);
    } else if !r.is_ok_and(|m| m.get("ReturnValue").and_then(|v| v.as_i64()) == Some(0)) {
        let _ = pc::faire_commande(&pc::systeme32("pnputil.exe"), &[if oui { "/enable-device" } else { "/disable-device" }, id], 60);
    }
}

// -------------------------------------------------------------------- Onglet ------

#[derive(Clone, Debug, PartialEq)]
struct Demande {
    id: String,
    nom: String,
    avant: bool,
    voulu: bool,
}
#[derive(Default)]
pub struct Ici {
    /// `None` : pas encore lus.
    appareils: Option<Vec<Appareil>>,
    /// Ce que les interrupteurs préparent. Gardé en changeant d'onglet.
    voulus: HashMap<String, bool>,
    /// Ce que dit le fichier des états d'origine.
    origine: Value,
    demandes: Vec<Demande>,
    /// `None` : pas encore lue. `Some(None)` : aucune n'est reliée.
    carte: Option<Option<Carte>>,
    /// Les réglages de chaque carte avant le premier changement.
    carte_avant: Value,
    /// Ce qui a été demandé à la carte : dans quel sens, et chaque ligne.
    carte_demande: (bool, Vec<Resume>),
}
type LueCarte = (Option<Carte>, Value);
type Lu = (Vec<Appareil>, Value);
impl Ici {
    fn tous(&self) -> &[Appareil] {
        self.appareils.as_deref().unwrap_or_default()
    }
    fn preparer(&mut self, id: &str, oui: bool) {
        match self.tous().iter().find(|a| a.id == id) {
            Some(a) if a.actif != oui => drop(self.voulus.insert(id.into(), oui)),
            _ => drop(self.voulus.remove(id)),
        }
    }
    /// Dans l'ordre de la page.
    fn prepares(&self) -> Vec<Demande> {
        self.tous().iter().filter_map(|a| Some(Demande { id: a.id.clone(), nom: a.nom.clone(), avant: a.actif, voulu: *self.voulus.get(&a.id)? })).collect()
    }
    /// Ceux qui ne sont plus comme avant le premier changement, et leur état d'alors.
    fn retours(&self) -> Vec<(String, bool)> {
        self.tous().iter().filter(|a| matches!(self.origine[&a.id].as_str(), Some(o) if o != cle(a.actif))).map(|a| (a.id.clone(), !a.actif)).collect()
    }
    fn poser(&mut self, (v, origine): Lu) {
        // Un appareil débranché, ou déjà dans l'état voulu, n'attend plus rien.
        self.voulus.retain(|id, oui| v.iter().any(|a| a.id == *id && a.actif != *oui));
        (self.appareils, self.origine) = (Some(v), origine);
    }
    fn lire(&self, cle: &str, c: &mut Ctx) {
        let d = c.dossier();
        c.faire(cle, move || (lire(), d.map(|d| d.lire(FICHIER)).unwrap_or_default()));
    }
    fn ligne(&self, a: &Appareil, libre: bool) -> Ligne {
        let voulu = self.voulus.get(&a.id).copied();
        let (etat, ton) = match voulu {
            Some(oui) => (if oui { "Sera activé" } else { "Sera désactivé" }, Ton::Accent),
            None if a.attente => ("Redémarre le PC pour finir", Ton::Alerte),
            None => (if a.actif { "Activé" } else { "Désactivé" }, Ton::Texte),
        };
        let (note, ton_note) = if !a.usages.is_empty() {
            (a.usages.iter().map(|u| t(u)).collect::<Vec<_>>().join(", "), Ton::Accent)
        } else if a.actif && a.probleme != 0 && !a.attente {
            (tf("En erreur (code %1)", &[&a.probleme]), Ton::Alerte)
        } else {
            Default::default()
        };
        let oui = voulu.unwrap_or(a.actif);
        let l = Ligne::nouvelle(&a.nom, &a.detail).note(note, ton_note).marque(voulu.is_some()).si(libre).droite(Droite::Etat(t(etat), ton));
        l.bascule(oui, Action::faire(Page::Peripheriques, "preparer", json!([a.id, !oui])))
    }
    fn lire_carte(&self, cle: &str, c: &mut Ctx) {
        let d = c.dossier();
        c.faire(cle, move || -> LueCarte { (reseau::lire(), d.map(|d| d.lire(reseau::FICHIER)).unwrap_or_default()) });
    }
    fn partie_carte(&self, libre: bool) -> Partie {
        let faire = |quoi: &str| Action::faire(Page::Peripheriques, quoi, Value::Null);
        let blocs = match &self.carte {
            None => vec![],
            Some(None) => vec![Bloc::Texte(t("Aucune carte réseau reliée en ce moment."), Ton::Texte)],
            Some(Some(x)) => {
                let (note, ton) = match x.a_changer().len() {
                    0 => (t("Réglée pour le jeu"), Ton::Bien),
                    1 => (t("1 réglage à changer"), Ton::Accent),
                    n => (tf("%1 réglages à changer", &[&n]), Ton::Accent),
                };
                let mut l = Ligne::nouvelle(&x.nom, tf(if x.sans_fil { "En Wi-Fi, à %1." } else { "Par câble, à %1." }, &[&debit(x.vitesse)])).note(note, ton).mots("ethernet internet ping realtek intel latence avancé").si(libre);
                if !x.a_rendre(&self.carte_avant).is_empty() {
                    l = l.bouton(B::simple(t("Remettre comme avant"), faire("carte-avant")).si(libre));
                }
                if !x.a_changer().is_empty() {
                    l = l.bouton(B::plein(t("Régler pour le jeu"), faire("carte")).si(libre));
                }
                vec![Bloc::Lignes(vec![l])]
            }
        };
        Partie::nouvelle(t("Carte réseau"), blocs).texte(t("Fait d'un clic ce qui se règle d'habitude à la main dans l'onglet « Avancé » de la carte : moins d'économies d'énergie et moins d'attente. L'effet dépend du PC et de la connexion. Si c'est moins bien, un clic remet tout."))
    }
    /// Ce qui va changer, ligne par ligne, avant de demander l'autorisation.
    fn demander_carte(&mut self, avant: bool, c: &mut Ctx) {
        let Some(Some(x)) = &self.carte else { return };
        let ligne = |nom: &str, a: &str, b: String| Resume { nom: nom.into(), avant: a.into(), apres: b, souci: String::new() };
        let lignes: Vec<Resume> = if avant { x.a_rendre(&self.carte_avant).into_iter().map(|(r, v)| ligne(&r.nom, &r.avant, r.dire(v.as_ref()))).collect() } else { x.a_changer().into_iter().map(|r| ligne(&r.nom, &r.avant, r.apres.clone())).collect() };
        if lignes.is_empty() {
            return;
        }
        let mut texte = t("Internet va se couper quelques secondes : pas pendant une partie ni un téléchargement. S'il ne revient pas, tout est remis comme avant.");
        if !avant && x.coupe_le_reveil() {
            texte += &t("\n\nLe PC ne pourra plus être allumé à distance par le réseau.");
        }
        self.carte_demande = (avant, lignes.clone());
        c.fiche(Fiche {
            titre: t(if avant { "Remettre la carte réseau comme avant ?" } else { "Régler la carte réseau ?" }),
            texte,
            lignes,
            boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t(if avant { "Remettre comme avant" } else { "Régler pour le jeu" }), true, Action::faire(Page::Peripheriques, "carte-oui", Value::Null))],
            ..Default::default()
        });
    }
    fn regler_carte(&mut self, c: &mut Ctx) {
        let (Some(d), Some(Some(x))) = (c.dossier(), &self.carte) else { return };
        let avant = self.carte_demande.0;
        if !avant {
            let mut o = d.lire(reseau::FICHIER);
            x.noter(&mut o);
            if let Err(e) = d.ecrire(reseau::FICHIER, &o) {
                // Sans cette note, « Remettre comme avant » mentirait.
                return c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e]));
            }
            self.carte_avant = o;
        }
        c.admin("carte-faite", &t("Réglage de la carte réseau..."), "reseau", json!({ "carte": x.id, "origine": avant }));
    }
    /// Après coup : ce que la carte dit maintenant fait foi.
    fn bilan_carte(&self, repris: bool, redemarrer: bool) -> (String, Fiche) {
        let (avant, demandees) = &self.carte_demande;
        let mut texte = t(if repris { "La connexion ne revenait pas : la carte réseau est remise comme avant." } else if *avant { "Carte réseau remise comme avant." } else { "Carte réseau réglée." });
        if redemarrer {
            texte += &t(" Redémarre le PC pour finir.");
        }
        let lignes = if repris { vec![] } else {
            let vus = self.carte.iter().flatten().flat_map(|x| &x.reglages).collect::<Vec<_>>();
            demandees.iter().map(|l| match vus.iter().find(|r| r.nom == l.nom) {
                Some(r) if r.avant != l.apres => Resume::souci(l.nom.clone(), t("Windows n'a pas gardé ce réglage.")),
                _ => l.clone(),
            }).collect()
        };
        (texte.clone(), Fiche { titre: t("Carte réseau"), texte, lignes, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], ..Default::default() })
    }
    /// Une seule autorisation pour tout ce qui attend.
    fn appliquer(&mut self, c: &mut Ctx) {
        let Some(d) = c.dossier() else { return };
        self.demandes = self.prepares();
        if self.demandes.is_empty() {
            return;
        }
        // L'état d'avant le premier changement n'est noté qu'une fois.
        let mut o = d.lire(FICHIER);
        if !o.is_object() {
            o = json!({});
        }
        for x in &self.demandes {
            if o[&x.id].as_str().is_none_or(str::is_empty) {
                o[&x.id] = json!(cle(x.avant));
            }
        }
        if let Err(e) = d.ecrire(FICHIER, &o) {
            // Sans cette note, « Revenir à mon état d'origine » mentirait.
            return c.dire(tf("Ce choix n'a pas pu être gardé : %1", &[&e]));
        }
        self.origine = o;
        let ids = |oui: bool| self.demandes.iter().filter(|x| x.voulu == oui).map(|x| x.id.clone()).collect::<Vec<_>>();
        c.admin("change", &t("Changement des périphériques..."), "peripheriques", json!({ "coupes": ids(false), "remis": ids(true) }));
    }
    /// Le résultat, c'est ce que Windows dit après coup.
    fn bilan(&self) -> (String, Fiche) {
        let (mut faits, mut attente) = (0, false);
        let mut un = |d: &Demande| {
            let Some(a) = self.tous().iter().find(|a| a.id == d.id) else { return Resume::souci(d.nom.clone(), t("Cet appareil n'est plus branché.")) };
            if a.actif != d.voulu {
                return Resume::souci(d.nom.clone(), t("Windows n'a pas fait ce changement. Essaie dans le Gestionnaire de périphériques."));
            }
            faits += 1;
            attente |= a.attente;
            Resume { nom: d.nom.clone(), avant: dire_etat(cle(d.avant)), apres: dire_etat(cle(a.actif)), souci: if a.attente { t("Au prochain redémarrage.") } else { String::new() } }
        };
        let lignes = self.demandes.iter().map(&mut un).collect();
        let mut texte = match faits {
            0 => t("Aucun périphérique changé."),
            1 => t("1 périphérique changé."),
            n => tf("%1 périphériques changés.", &[&n]),
        };
        if attente {
            texte += &t(" Redémarre le PC pour finir.");
        }
        (texte.clone(), Fiche { titre: t("Périphériques"), texte, lignes, boutons: vec![(t("Fermer"), false, Action::FermerVolet)], ..Default::default() })
    }
}

/// « 2,5 Gbit/s »
fn debit(bits: u64) -> String {
    let m = bits / 1_000_000;
    if m < 1000 {
        return format!("{m} Mbit/s");
    }
    let s = if m % 1000 == 0 { (m / 1000).to_string() } else { format!("{:.1}", m as f64 / 1000.0) };
    format!("{} Gbit/s", if crate::langue::anglais() { s } else { s.replace('.', ",") })
}

impl Onglet for Ici {
    fn ouvrir(&mut self, c: &mut Ctx) {
        self.lire("lu", c);
        self.lire_carte("carte-lue", c);
    }
    fn page(&self, e: &Etat) -> Contenu {
        let libre = e.libre();
        let faire = |quoi: &str| Action::faire(Page::Peripheriques, quoi, Value::Null);
        let boutons = vec![B::simple(t("Revenir à mon état d'origine"), faire("origine")).si(libre && !self.retours().is_empty()), B::simple(t("Ouvrir le Gestionnaire de périphériques"), faire("voir-gestionnaire"))];
        let lignes = |audio: bool| self.tous().iter().filter(|a| a.audio == audio).map(|a| self.ligne(a, libre)).collect::<Vec<_>>();
        let audio = lignes(true);
        let rien = self.appareils.is_some() && audio.is_empty();
        let audio = if rien { vec![Bloc::Texte(t("Aucun appareil audio détecté."), Ton::Texte)] } else { vec![Bloc::Lignes(audio)] };
        Contenu {
            intro: t("Comme dans le Gestionnaire de périphériques de Windows. Un interrupteur prépare le changement, « Appliquer » en bas le fait pour de vrai, avec une seule autorisation. Rien n'est désinstallé : tout se réactive ici."),
            filtre: true,
            parties: vec![
                Partie::nouvelle("", vec![Bloc::Boutons(boutons)]),
                self.partie_carte(libre),
                Partie::nouvelle(t("Contrôleurs audio, vidéo et jeu"), audio).texte(t("Chaque appareil ajoute ses sorties et ses micros à la liste des sons de Windows. Désactive ceux que tu n'utilises pas pour ne plus avoir de doublons.")),
                Partie::lignes(t("Périphériques système"), lignes(false)).texte(t("Beaucoup de PC peuvent s'en passer. C'est surtout pour garder un Windows épuré : n'en attends pas plus de FPS.")),
            ],
            ..Default::default()
        }
    }
    fn agir(&mut self, quoi: &str, v: &Value, c: &mut Ctx) {
        match quoi {
            "preparer" => self.preparer(&mot(&v[0]), v[1] == true),
            "annuler" => self.voulus.clear(),
            "origine" => {
                for (id, oui) in self.retours() {
                    self.preparer(&id, oui);
                }
                c.dire(t("Vérifie les lignes marquées, puis applique."));
            }
            "carte" => self.demander_carte(false, c),
            "carte-avant" => self.demander_carte(true, c),
            "carte-oui" => {
                c.fermer_fiche();
                self.regler_carte(c);
            }
            "voir-gestionnaire" => c.ouvrir(&t("Gestionnaire de périphériques"), &pc::systeme32("devmgmt.msc"), "", ""),
            // Ce dont la personne se sert en ce moment : on le dit avant.
            "appliquer" => {
                let sert = |a: &&Appareil| self.voulus.get(&a.id) == Some(&false) && !a.usages.is_empty();
                let alertes: Vec<String> = self.tous().iter().filter(sert).map(|a| tf("%1 : %2", &[&a.nom, &a.usages.iter().map(|u| t(u)).collect::<Vec<_>>().join(&t(" et ")).to_lowercase()])).collect();
                if alertes.is_empty() {
                    return self.appliquer(c);
                }
                c.fiche(Fiche {
                    titre: t("Périphériques"),
                    texte: tf("Tu te sers de ça en ce moment :\n\n%1\n\nUne fois désactivé, Windows prendra un autre appareil s'il y en a un. Continuer ?", &[&alertes.join("\n")]),
                    boutons: vec![(t("Annuler"), false, Action::FermerVolet), (t("Continuer quand même"), true, Action::faire(Page::Peripheriques, "confirmer", Value::Null))],
                    ..Default::default()
                });
            }
            "confirmer" => {
                c.fermer_fiche();
                self.appliquer(c);
            }
            _ => {}
        }
    }
    fn recevoir(&mut self, quoi: &str, r: Resultat, c: &mut Ctx) {
        match quoi {
            "lu" => {
                // Pendant un changement, la lecture qui le suit fera foi.
                if let Some(x) = prendre::<Lu>(r).filter(|_| !c.e.occupe) {
                    self.poser(x);
                }
            }
            "change" => match prendre::<Rendu<Value>>(r) {
                Some(Err(x)) if crate::admin::refuse(&x) => c.dire(x),
                _ => {
                    c.occuper(&t("Changement des périphériques..."));
                    self.lire("relu", c);
                }
            },
            "carte-lue" => {
                if let Some(x) = prendre::<LueCarte>(r).filter(|_| !c.e.occupe) {
                    (self.carte, self.carte_avant) = (Some(x.0), x.1);
                }
            }
            "carte-faite" => match prendre::<Rendu<Value>>(r) {
                Some(Ok(v)) => {
                    // La carte vient de repartir : ce qu'elle garde se relit tout de suite.
                    (self.carte, self.carte_avant) = (Some(reseau::lire().or_else(|| self.carte.take().flatten())), c.dossier().map(|d| d.lire(reseau::FICHIER)).unwrap_or_default());
                    let (dit, f) = self.bilan_carte(v["Repris"] == true, v["Redemarrer"] == true);
                    c.dire(dit);
                    c.fiche(f);
                }
                Some(Err(x)) if crate::admin::refuse(&x) => c.dire(x),
                x => {
                    c.dire(tf("La carte réseau n'a pas pu être réglée : %1", &[&x.and_then(|x| x.err()).unwrap_or_default()]));
                    self.lire_carte("carte-lue", c);
                }
            },
            "relu" => {
                c.liberer();
                self.voulus.clear();
                if let Some(x) = prendre::<Lu>(r) {
                    self.poser(x);
                }
                let (dit, f) = self.bilan();
                c.dire(dit);
                c.fiche(f);
            }
            _ => {}
        }
    }
    fn pied(&self, e: &Etat) -> Option<Pied> {
        let v = self.prepares();
        let [premier, ..] = v.as_slice() else { return None };
        let faire = |quoi: &str| Action::faire(Page::Peripheriques, quoi, Value::Null);
        let (texte, bouton) = if v.len() > 1 {
            (tf("%1 changements", &[&v.len()]) + &t(" pas encore appliqués") + ".", tf("Appliquer %1 changements", &[&v.len()]))
        } else {
            (tf("%1 : %2 → %3", &[&premier.nom, &dire_etat(cle(premier.avant)), &dire_etat(cle(premier.voulu))]) + ".", t("Appliquer 1 changement"))
        };
        Some(Pied { texte, detail: String::new(), boutons: vec![(t("Annuler"), false, faire("annuler")), (bouton, true, faire("appliquer"))], libre: e.libre() })
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    const CASQUE: &str = "USB\\VID_1&MI_00\\8&2B&0&0000";
    fn brut(id: &str, nom: &str, probleme: u32, fabricant: &str, service: &str) -> Brut {
        Brut { id: id.into(), nom: nom.into(), probleme, fabricant: fabricant.into(), service: service.into(), coupe: probleme == 22, ..Default::default() }
    }
    fn faux() -> Brutes {
        let son = |id: &str, nom: &str, parent: &str| Brut { parent: parent.into(), ..brut(id, nom, 0, "", "") };
        let carte = |bus, nom: &str| Brut { bus, adresse: 0, ..brut("PCI\\VEN_1002&DEV_1", nom, 0, "", "") };
        let chef = |bus, id: &str| Brut { bus, adresse: 1, ..brut(id, "Contrôleur", 0, "", "hdaudbus") };
        Brutes {
            audio: vec![
                brut("SW\\{1}\\{2}", "Proxy de service", 0, "Microsoft", "MSKSSRV"),
                Brut { parent: "PCI\\A".into(), ..brut("HDAUDIO\\FUNC_01&VEN_1002\\7&1", "Audio AMD", 0, "AMD", "Ati") },
                Brut { parent: "pci\\b".into(), ..brut("HDAUDIO\\FUNC_01&VEN_1002\\5&2", "Audio AMD", 22, "AMD", "Ati") },
                brut("HDAUDIO\\FUNC_01&VEN_10EC\\5&3", "Realtek", 0, "Realtek", "Hda"),
                brut(CASQUE, "Casque USB", 0, "(USB Audio générique)", "usbaudio"),
                brut("ROOT\\MEDIA\\0000", "Carte virtuelle", 10, "Marque ApS", "virt"),
            ],
            systeme: vec![
                chef(3, "PCI\\A"),
                chef(9, "PCI\\B"),
                brut("ROOT\\VOLMGR\\0000", "Gestionnaire de volumes", 0, "Microsoft", "volmgr"),
                brut("ROOT\\VID\\0000", "Virtualisation Hyper-V", 0, "Microsoft", "Vid"),
                brut("ROOT\\VDRVROOT\\0000", "Lecteur virtuel", 0, "Microsoft", "vdrvroot"),
                brut("ROOT\\RDPBUS\\0000", "Bureau à distance", 22, "Microsoft", "rdpbus"),
            ],
            sons: vec![son("SWD\\MMDEVAPI\\{0}.{AA}", "Haut-parleurs (Casque (USB))", &CASQUE.to_lowercase()), son("SWD\\MMDEVAPI\\{1}.{BB}", "Microphone (Casque (USB))", CASQUE)],
            cartes: vec![carte(3, "Carte Test 9000"), carte(9, "Puce du processeur")],
            actuels: ["SWD\\MMDEVAPI\\{0}.{aa}".into(), "SWD\\MMDEVAPI\\{1}.{bb}".into()],
        }
    }
    /// « nom=état/note/interrupteur », comme les tests de la 1.11.3.
    fn lignes(i: &Ici, audio: bool) -> String {
        let un = |a: &Appareil| {
            let l = i.ligne(a, true);
            let Droite::Etat(etat, _) = &l.droite[0] else { panic!() };
            let Droite::Bascule(oui, ..) = &l.droite[1] else { panic!() };
            format!("{}={etat}/{}/{}", l.titre, l.note, oui.unwrap())
        };
        i.tous().iter().filter(|a| a.audio == audio).map(un).collect::<Vec<_>>().join(", ")
    }
    fn ici(b: &Brutes) -> Ici {
        crate::langue::forcer(None);
        Ici { appareils: Some(proposer(b)), ..Default::default() }
    }
    #[test]
    fn ce_qui_est_propose() {
        let i = ici(&faux());
        assert_eq!(lignes(&i, true), "Audio AMD=Désactivé//false, Audio AMD=Activé//true, Carte virtuelle=Activé/En erreur (code 10)/true, Casque USB=Activé/Sortie son actuelle, Micro actuel/true, Realtek=Activé//true");
        assert_eq!(lignes(&i, false), "Bureau à distance=Désactivé//false, Lecteur virtuel=Activé//true, Virtualisation Hyper-V=Activé//true");
        let details: Vec<&str> = i.tous().iter().filter(|a| a.audio).map(|a| a.detail.as_str()).collect();
        assert_eq!(details.join(" | "), "Son envoyé à l'écran par le câble HDMI ou DisplayPort, depuis Puce du processeur. | Son envoyé à l'écran par le câble HDMI ou DisplayPort, depuis Carte Test 9000. | Appareil virtuel, ajouté par un logiciel (Marque ApS). | Appareil USB. Dans la liste des sons : Haut-parleurs, Microphone. | Prises casque, micro et enceintes de la carte mère.");
        assert_eq!(origine(&brut("USB\\VID_054C&PID_0DF2&MI_00\\8&1", "", 0, "x", ""), None), "Son de la manette, en USB. Certains jeux passent par lui pour les vibrations fines.");
        assert_eq!((sans_parenthese("Micro (a (b) c)"), sans_parenthese("Micro)"), sans_parenthese("Micro (a) b")), ("Micro", "Micro)", "Micro (a) b"));
    }
    #[test]
    fn preparer_appliquer_revenir() {
        let e = Etat::nouveau(None, std::env::temp_dir().join("opti-rust-sans"));
        let mut b = faux();
        let mut i = ici(&b);
        assert!(i.pied(&e).is_none() && i.retours().is_empty());
        i.preparer("ROOT\\VDRVROOT\\0000", false);
        assert_eq!(i.pied(&e).unwrap().texte, "Lecteur virtuel : activé → désactivé.");
        i.preparer("ROOT\\RDPBUS\\0000", true);
        i.preparer("ROOT\\VID\\0000", false);
        i.preparer("ROOT\\VID\\0000", true);
        i.preparer("ROOT\\VOLMGR\\0000", false);
        let p = i.pied(&e).unwrap();
        assert_eq!((p.texte.as_str(), p.boutons[1].0.as_str()), ("2 changements pas encore appliqués.", "Appliquer 2 changements"));
        i.demandes = i.prepares();
        i.origine = json!({ "ROOT\\VDRVROOT\\0000": "Active", "ROOT\\RDPBUS\\0000": "Desactive" });
        // Windows a changé les deux.
        for a in &mut b.systeme {
            match a.service.as_str() {
                "vdrvroot" => (a.probleme, a.coupe) = (22, true),
                "rdpbus" => (a.probleme, a.coupe) = (0, false),
                _ => {}
            }
        }
        i.poser((proposer(&b), i.origine.clone()));
        let (dit, f) = i.bilan();
        assert_eq!((dit.as_str(), f.lignes.iter().map(Resume::phrase).collect::<Vec<_>>().join(" | ")), ("2 périphériques changés.", "Bureau à distance : désactivé → activé | Lecteur virtuel : activé → désactivé".into()));
        assert!(i.pied(&e).is_none(), "plus rien n'attend");
        assert_eq!(i.retours(), [("ROOT\\RDPBUS\\0000".to_string(), false), ("ROOT\\VDRVROOT\\0000".to_string(), true)]);
    }
    #[test]
    fn ce_qui_rate() {
        let mut b = faux();
        let mut i = ici(&b);
        let d = |id: &str, nom: &str| Demande { id: id.into(), nom: nom.into(), avant: true, voulu: false };
        i.demandes = vec![d(CASQUE, "Casque USB")];
        b.audio[4].coupe = true; // coupé pour Windows, encore en marche
        i.poser((proposer(&b), Value::Null));
        let (dit, f) = i.bilan();
        assert_eq!((dit.as_str(), f.lignes[0].souci.as_str()), ("1 périphérique changé. Redémarre le PC pour finir.", "Au prochain redémarrage."));
        assert!(lignes(&i, true).contains("Casque USB=Redémarre le PC pour finir/"));
        i.demandes = vec![d("HDAUDIO\\FUNC_01&VEN_10EC\\5&3", "Realtek"), d("USB\\PARTI", "Parti")];
        let (dit, f) = i.bilan();
        assert_eq!((dit.as_str(), f.lignes[0].souci.as_str(), f.lignes[1].souci.as_str()), ("Aucun périphérique changé.", "Windows n'a pas fait ce changement. Essaie dans le Gestionnaire de périphériques.", "Cet appareil n'est plus branché."));
        // Débranché pendant qu'un choix attendait : la ligne part, le choix aussi.
        i.voulus.insert(CASQUE.into(), true);
        b.audio.remove(4);
        i.poser((proposer(&b), Value::Null));
        assert!(!lignes(&i, true).contains("Casque") && i.voulus.is_empty());
    }
    #[test]
    fn la_carte_reseau() {
        let mut i = ici(&faux());
        assert!(matches!(&i.partie_carte(true).blocs[..], []), "pas encore lue");
        i.carte = Some(Some(reseau::essais::fausse()));
        let une = |i: &Ici| match &i.partie_carte(true).blocs[0] {
            Bloc::Lignes(l) => (l[0].detail.clone(), l[0].note.clone(), l[0].droite.iter().map(|d| if let Droite::Bouton(b) = d { b.texte.clone() } else { String::new() }).collect::<Vec<_>>().join("/")),
            _ => panic!(),
        };
        assert_eq!(une(&i), ("Par câble, à 2,5 Gbit/s.".into(), "3 réglages à changer".into(), "Régler pour le jeu".into()));
        assert_eq!((debit(1_000_000_000), debit(866_700_000)), ("1 Gbit/s".into(), "866 Mbit/s".into()));
        // Une ligne tient, l'autre non.
        i.carte_demande = (false, vec![Resume { nom: "N *FlowControl".into(), apres: "Désactivé".into(), ..Default::default() }, Resume { nom: "Réception".into(), apres: "512".into(), ..Default::default() }]);
        let (dit, f) = i.bilan_carte(false, true);
        assert_eq!((dit.as_str(), f.lignes[0].souci.as_str(), f.lignes[1].souci.as_str()), ("Carte réseau réglée. Redémarre le PC pour finir.", "", "Windows n'a pas gardé ce réglage."));
        assert!(i.bilan_carte(true, false).1.lignes.is_empty());
    }
    /// Les vrais appareils de ce PC, en lecture seule.
    #[test]
    fn lecture_reelle() {
        let v = lire();
        for a in &v {
            println!("{} | {} | {} | {} | {:?} | {}", a.id, a.nom, cle(a.actif), a.attente, a.usages, a.detail);
        }
        assert!(v.iter().all(|a| !a.id.is_empty() && !a.nom.is_empty() && !a.detail.is_empty()));
    }
}
