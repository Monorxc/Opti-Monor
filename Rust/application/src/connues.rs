//! Les programmes qui gardent une icône près de l'heure : ce que le mode Jeu peut fermer, et ce qui sert peut-être encore en jeu.
//! `Config.psd1` passe toujours avant : un programme qui s'y trouve déjà n'est pas repris d'ici, et une ligne qu'on y a changée garde son choix.
use crate::donnees::*;
use crate::jeux::comme;
use crate::pc;
use serde_json::json;
use std::path::Path;

/// Les notes et les mots nouveaux du mode Jeu.
pub const TEXTES: &[(&str, &str)] = &[
    ("Icônes près de l'heure", "Icons near the clock"),
    ("Fermer le maximum", "Close as much as possible"),
    ("Tout ce qui est ouvert, icônes près de l'heure comprises. Restent ouverts : ce qui a une fenêtre, le lanceur de ton profil, ton VPN, ton antivirus, et ce qui s'occupe du son, de tes manettes, des ventilateurs ou d'un enregistrement.", "Everything that is open, including the icons near the clock. These stay open: anything with a window, your profile's launcher, your VPN, your antivirus, and what handles your sound, your controllers, your fans or a recording."),
    ("Resté ouvert près de l'heure. Laissé tranquille si sa fenêtre est ouverte.", "Left open near the clock. Left alone if its window is open."),
    ("Ta barre des tâches reprend son aspect normal pendant le jeu.", "Your taskbar goes back to its normal look while you play."),
    ("Le clavier garde ses réglages : ils sont dedans.", "The keyboard keeps its settings: they are stored inside it."),
    ("Garde-la pour un jeu du Game Pass.", "Keep it for a Game Pass game."),
    ("Garde-le si tu lances tes jeux avec lui.", "Keep it if you start your games with it."),
    ("La synchronisation reprend en Bureautique.", "Syncing starts again in Office mode."),
    ("Mise à jour de Java", "Java updater"),
    ("Ce qui tourne dedans s'arrêterait.", "What runs inside it would stop."),
    ("Il libère aussi la mémoire de la carte graphique.", "It also frees graphics card memory."),
    ("Figma (polices)", "Figma (fonts)"),
    ("Ses réglages généraux restent sans elle, mais ses réglages par jeu, ses raccourcis et son enregistrement s'arrêtent.", "Its general settings stay without it, but its per-game settings, shortcuts and recording stop."),
    ("Les réglages de la carte restent sans elle, mais son overlay et son enregistrement s'arrêtent.", "The card's settings stay without it, but its overlay and recording stop."),
    ("Garde-le s'il règle tes ventilateurs ou affiche tes FPS.", "Keep it if it controls your fans or shows your FPS."),
    ("Il affiche tes FPS et peut les limiter.", "It shows your FPS and can limit them."),
    ("Seulement sa fenêtre et son icône : ce qui règle ta souris reste ouvert.", "Only its window and icon: the part that controls your mouse stays open."),
    ("Garde-le s'il règle tes ventilateurs.", "Keep it if it controls your fans."),
    ("Seulement son icône : sa protection reste en marche.", "Only its icon: its protection keeps running."),
    ("Il règle le volume de chaque appli.", "It sets the volume of each app."),
    ("Une prise en main à distance se couperait.", "A remote session would be cut."),
    ("Il s'occupe du son ou du micro.", "It handles your sound or microphone."),
    ("Il s'occupe d'une manette, du clavier ou de la souris.", "It handles a controller, the keyboard or the mouse."),
    ("Il s'occupe des ventilateurs ou surveille le PC.", "It controls the fans or monitors the PC."),
    ("Il change l'image du jeu ou l'enregistre.", "It changes the game's picture or records it."),
    ("On peut t'y parler pendant une partie.", "People can talk to you there during a game."),
    ("Sans lui, Internet ou une connexion à distance peut se couper.", "Without it, the Internet or a remote connection may be cut."),
    ("Il garde tes mots de passe.", "It keeps your passwords."),
    ("Quelqu'un s'en sert peut-être pour utiliser le PC.", "Someone may need it to use this PC."),
    ("Il va avec un de tes appareils.", "It goes with one of your devices."),
];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Avis {
    /// Se ferme, et se rouvre en Bureautique.
    Ferme,
    /// Se ferme pour de bon : il revient tout seul quand on en a besoin.
    Fond,
    /// Reste ouvert, sauf si on choisit le contraire : il peut servir en jeu.
    Garde,
}
use Avis::*;

struct Connue(&'static str, &'static [&'static str], Avis, &'static str);

const CONNUES: &[Connue] = &[
    // Fermés : rien n'en dépend pendant une partie.
    Connue("Roblox", &["RobloxPlayerBeta", "RobloxCrashHandler"], Fond, "Resté ouvert près de l'heure. Laissé tranquille si sa fenêtre est ouverte."),
    Connue("TranslucentTB", &["TranslucentTB"], Ferme, "Ta barre des tâches reprend son aspect normal pendant le jeu."),
    Connue("Wootility", &["Wootility", "wootility-lekker"], Ferme, "Le clavier garde ses réglages : ils sont dedans."),
    Connue("Xbox", &["XboxPcApp", "XboxPcTray", "XboxPcAppFT"], Garde, "Garde-la pour un jeu du Game Pass."),
    Connue("Playnite", &["Playnite.DesktopApp", "Playnite.FullscreenApp"], Garde, "Garde-le si tu lances tes jeux avec lui."),
    Connue("CurseForge", &["CurseForge"], Ferme, ""),
    Connue("Lively Wallpaper", &["Lively", "Livelywpf"], Ferme, ""),
    Connue("Rainmeter", &["Rainmeter"], Ferme, ""),
    Connue("Dropbox", &["Dropbox"], Ferme, "La synchronisation reprend en Bureautique."),
    Connue("iCloud", &["iCloudHome", "iCloudServices", "iCloudDrive", "iCloudPhotos"], Ferme, "La synchronisation reprend en Bureautique."),
    Connue("Adobe Creative Cloud", &["Creative Cloud", "CCXProcess", "CCLibrary", "CoreSync", "AdobeIPCBroker", "Adobe Desktop Service"], Ferme, "La synchronisation reprend en Bureautique."),
    Connue("Mise à jour de Java", &["jusched", "jucheck"], Fond, ""),
    Connue("CCleaner", &["CCleaner64", "CCleaner"], Ferme, ""),
    Connue("Samsung Magician", &["SamsungMagician"], Ferme, ""),
    Connue("Docker Desktop", &["Docker Desktop"], Garde, "Ce qui tourne dedans s'arrêterait."),
    Connue("Ollama", &["ollama app", "ollama"], Ferme, "Il libère aussi la mémoire de la carte graphique."),
    Connue("Figma (polices)", &["figma_agent"], Ferme, ""),
    Connue("Everything", &["Everything"], Ferme, ""),
    // Gardés d'habitude.
    Connue("AMD Adrenalin", &["RadeonSoftware", "AMDRSServ", "AMDRSSrcExt"], Garde, "Ses réglages généraux restent sans elle, mais ses réglages par jeu, ses raccourcis et son enregistrement s'arrêtent."),
    Connue("NVIDIA App", &["NVIDIA App", "NVIDIA Overlay", "NVIDIA Share"], Garde, "Les réglages de la carte restent sans elle, mais son overlay et son enregistrement s'arrêtent."),
    Connue("MSI Afterburner", &["MSIAfterburner"], Garde, "Garde-le s'il règle tes ventilateurs ou affiche tes FPS."),
    Connue("RivaTuner (RTSS)", &["RTSS", "RTSSHooksLoader64", "EncoderServer", "EncoderServer64"], Garde, "Il affiche tes FPS et peut les limiter."),
    Connue("Logitech G HUB", &["lghub", "lghub_system_tray"], Garde, "Seulement sa fenêtre et son icône : ce qui règle ta souris reste ouvert."),
    Connue("GIGABYTE Control Center", &["GCC", "GraphicsCardEngine"], Garde, "Garde-le s'il règle tes ventilateurs."),
    Connue("Malwarebytes", &["Malwarebytes", "mbamtray"], Garde, "Seulement son icône : sa protection reste en marche."),
    Connue("EarTrumpet", &["EarTrumpet"], Garde, "Il règle le volume de chaque appli."),
    Connue("AnyDesk", &["AnyDesk"], Garde, "Une prise en main à distance se couperait."),
    Connue("TeamViewer", &["TeamViewer"], Garde, "Une prise en main à distance se couperait."),
    Connue("RustDesk", &["rustdesk"], Garde, "Une prise en main à distance se couperait."),
];
/// « Fermer le maximum » n'y touche pas : une personne connectée à distance, un travail en cours, un antivirus. Chacun se choisit encore un par un.
const PRUDENCE: &[&str] = &["Docker Desktop", "Malwarebytes", "AnyDesk", "TeamViewer", "RustDesk"];
/// Les autres programmes qui restent ouverts sans qu'on le demande : le son, les manettes, les ventilateurs, l'image. Leur nom ou celui de leur fichier.
const UTILES: &[(&str, &[&str])] = &[
    ("Quelqu'un s'en sert peut-être pour utiliser le PC.", &["nvda*", "NonVisual*", "jfw*", "JAWS*", "ZoomText*", "SuperNova*", "Dragon Naturally*", "natspeak*", "dragonbar*", "Talon*", "VoiceAttack*", "Tobii*", "Eye*Tracker*", "Synergy*", "Barrier*", "Deskflow*", "InputLeap*", "Input Leap*", "Input Director*", "ShareMouse*", "MouseWithoutBorders*", "Mouse Without Borders*", "espanso*"]),
    ("Il s'occupe du son ou du micro.", &["Voicemeeter*", "FxSound*", "*Wave Link*", "WaveLink*", "*Sonar*", "Krisp*", "*NVIDIA Broadcast*", "EqualizerAPO*", "Peace*", "*Equalizer*", "Soundpad*", "Voicemod*", "Nahimic*", "*Dolby*", "SoundSwitch*", "AudioSwitcher*", "fifine*", "*GoXLR*", "RODE*", "*Audient*"]),
    ("Il s'occupe d'une manette, du clavier ou de la souris.", &["DS4Windows*", "DSX*", "reWASD*", "BetterJoy*", "JoyToKey*", "Xpadder*", "AntiMicro*", "InputMapper*", "AutoHotkey*", "X-Mouse*", "XMouse*", "Razer*", "iCUE*", "SteelSeries*", "Armoury*", "PowerToys*", "NGENUITY*", "VIA*", "*Lightspeed*", "OpenRGB*", "SignalRgb*", "Huion*", "XP-Pen*", "XPPen*", "PenTablet*", "Pentablet*", "Wacom*", "OpenTabletDriver*", "Gaomon*", "VEIKK*", "StreamDeck*", "Stream Deck*", "Elgato*", "Touch Portal*", "TouchPortal*", "LogiOptions*", "Logi Options*", "SetPoint*", "Corsair*", "HyperX*", "Turtle Beach*", "ROCCAT*", "Glorious*", "Pulsar*", "opentrack*", "TrackIR*", "SimHub*", "SimPro*", "Simucube*", "Fanatec*", "Moza*", "Thrustmaster*", "CrewChief*", "vJoy*", "HidHide*", "Kanata*"]),
    ("Il s'occupe des ventilateurs ou surveille le PC.", &["FanControl*", "Fan Control*", "ArgusMonitor*", "Argus Monitor*", "*NZXT*", "CAM", "L-Connect*", "HWiNFO*", "AIDA64*", "ThrottleStop*", "MSI Center*", "Dragon*Center*", "TRCC*", "CapFrameX*", "ProcessLasso*", "Process Lasso*", "ProcessGovernor*", "*ISLC*", "Intelligent standby*"]),
    ("Il change l'image du jeu ou l'enregistre.", &["Lossless*Scaling*", "LosslessScaling*", "obs64", "obs32", "OBS Studio*", "Streamlabs*", "XSplit*", "Bandicam*", "Action*Mirillis*", "NVIDIA Share*", "Medal*", "Outplayed*", "Overwolf*", "*Moments*", "ShareX*", "f.lux*", "flux", "*Lightshot*"]),
    ("On peut t'y parler pendant une partie.", &["TeamSpeak*", "ts3client*", "Guilded*", "Mumble*", "Skype*", "Slack*", "Zoom*", "Signal*", "Element*", "Messenger*"]),
    ("Sans lui, Internet ou une connexion à distance peut se couper.", &["*VPN*", "Mullvad*", "Surfshark*", "Windscribe*", "TunnelBear*", "CyberGhost*", "Private Internet*", "pia-client*", "Hamachi*", "LogMeIn*", "Radmin*", "WireGuard*", "Tailscale*", "ZeroTier*", "Cloudflare*", "Parsec*", "Sunshine*", "*Virtual Desktop*", "NetLimiter*", "NLClientApp*"]),
    ("Il garde tes mots de passe.", &["KeePass*", "Bitwarden*", "1Password*", "ProtonPass*", "Proton Pass*"]),
];
/// Fermer un antivirus n'est jamais proposé.
const ANTIVIRUS: &[&str] = &["Avast*", "AVG*", "Avira*", "Bitdefender*", "ESET*", "Kaspersky*", "AO Kaspersky*", "Norton*", "Gen Digital*", "Symantec*", "McAfee*", "Malwarebytes*", "Trend Micro*", "Sophos*", "F-Secure*", "WithSecure*", "Panda*", "G DATA*", "CrowdStrike*", "Sentinel*", "Webroot*", "Check Point*", "Comodo*", "Emsisoft*", "*Anti-Cheat*", "*AntiCheat*", "vgtray", "Riot Vanguard*"];

fn un_de(motifs: &[&str], quoi: &[&str]) -> bool {
    motifs.iter().any(|m| quoi.iter().any(|q| comme(q, m)))
}
/// Pourquoi un programme inconnu de la liste reste ouvert d'habitude. `None` : rien ne le demande.
pub fn utile(quoi: &[&str]) -> Option<&'static str> {
    UTILES.iter().find(|(_, m)| un_de(m, quoi)).map(|x| x.0)
}
pub fn antivirus(quoi: &[&str]) -> bool {
    un_de(ANTIVIRUS, quoi)
}
/// `Config.psd1`, avec en plus les programmes connus d'ici qu'elle n'a pas.
pub fn completer(mut config: Value) -> Value {
    let Some(applis) = config["Applis"].as_array() else { return config };
    let deja = |nom: &str| applis.iter().chain(config["Lanceurs"].as_array().into_iter().flatten()).flat_map(|a| liste(&a["Processus"])).any(|m| comme(nom, &mot(m)));
    let ajouts: Vec<Value> = CONNUES.iter().filter(|c| !c.1.iter().any(|p| deja(p))).map(|c| {
        json!({ "Nom": c.0, "Processus": c.1, "Note": c.3, "Garder": c.2 == Garde, "Prudence": PRUDENCE.contains(&c.0), "Relancer": c.2 != Fond, "Fenetre": c.0 == "Roblox", "Chemin": if c.0.starts_with("GIGABYTE") { json!(["*\\GIGABYTE*"]) } else { Value::Null } })
    }).collect();
    if let Some(v) = config["Applis"].as_array_mut() {
        v.extend(ajouts);
    }
    config
}
pub fn config(d: &Dossier) -> Value {
    completer(lire_psd1(&d.0.join("Config.psd1")))
}

// ------------------------------------------------- Les icônes près de l'heure ------

/// Les programmes qui ont une icône près de l'heure, d'après Windows 11 : la fin de leur chemin, en minuscules. Il se souvient aussi des anciens : à croiser avec ce qui tourne.
pub struct Icones(Vec<String>);
impl Icones {
    pub fn lire() -> Icones {
        const CLE: &str = "HKCU:\\Control Panel\\NotifyIconSettings";
        Icones::de(pc::cles(CLE).iter().map(|c| pc::lire_texte(&format!("{CLE}\\{c}"), "ExecutablePath")))
    }
    /// « {6D809377-…}\Dossier\x.exe » : un dossier de Windows écrit par son numéro. Le reste suffit à reconnaître le programme.
    fn de(v: impl Iterator<Item = String>) -> Icones {
        Icones(v.map(|s| s.strip_prefix('{').and_then(|r| r.split_once('}')).map_or(s.as_str(), |x| x.1).to_lowercase()).filter(|s| s.contains('\\')).collect())
    }
    pub fn a(&self, chemin: &str) -> bool {
        let c = chemin.to_lowercase();
        // Une appli mise à jour change de dossier : « app-1.0.9275 », « version-52ce6b… ». Son nom et le début de son dossier suffisent alors.
        self.0.iter().any(|i| c.ends_with(i.as_str()) || (i.len() > 3 && sans_version(i) == sans_version(&c)))
    }
}
fn sans_version(c: &str) -> String {
    Path::new(c).iter().map(|x| x.to_string_lossy()).filter(|x| !x.bytes().any(|o| o.is_ascii_digit()) || x.ends_with(".exe")).collect::<Vec<_>>().join("\\")
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn la_liste_de_la_personne_passe_avant() {
        let c = completer(json!({ "Applis": [{ "Nom": "Mon Roblox", "Processus": ["roblox*"], "Garder": true }], "Lanceurs": [{ "Processus": ["curseforge"] }] }));
        let noms: Vec<String> = liste(&c["Applis"]).into_iter().map(|a| mot(&a["Nom"])).collect();
        assert!(noms[0] == "Mon Roblox" && !noms.contains(&"Roblox".into()) && !noms.contains(&"CurseForge".into()) && noms.contains(&"TranslucentTB".into()), "{noms:?}");
        assert!(completer(Value::Null).is_null(), "une liste illisible reste une erreur");
        let vraie = completer(lire_psd1(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../Config.psd1"))));
        let mut noms: Vec<String> = liste(&vraie["Applis"]).into_iter().map(|a| mot(&a["Nom"])).collect();
        let n = noms.len();
        noms.sort();
        noms.dedup();
        assert!(n == noms.len() && n > 40, "{n}");
    }
    #[test]
    fn a_laisser() {
        assert_eq!(utile(&["DSX", "DSX"]), Some("Il s'occupe d'une manette, du clavier ou de la souris."));
        assert_eq!(utile(&["voicemeeterpro", "VoiceMeeter Banana"]), Some("Il s'occupe du son ou du micro."));
        assert!(["nvda", "Huion", "StreamDeck", "synergy-core", "OpenVPN GUI", "ProtonVPN", "FanControl", "obs64"].iter().all(|n| utile(&[n]).is_some()));
        assert!(utile(&["utweb", "µTorrent Web"]).is_none() && utile(&["Camtasia"]).is_none());
        assert!(antivirus(&["x", "Avast Software"]) && antivirus(&["vgtray"]) && !antivirus(&["RadeonSoftware", "Advanced Micro Devices"]));
    }
    #[test]
    fn icones() {
        let i = Icones::de(["{6D809377-6AF0-444B-8957-A3773F02200E}\\AMD\\CNext\\RadeonSoftware.exe", "C:\\Users\\A\\AppData\\Local\\Discord\\app-1.0.9275\\Discord.exe", "", "{F38B}"].map(String::from).into_iter());
        assert!(i.a("C:\\Program Files\\AMD\\CNext\\RadeonSoftware.exe") && i.a("c:\\users\\a\\appdata\\local\\discord\\app-1.0.9300\\discord.exe"));
        assert!(!i.a("C:\\Program Files\\AMD\\CNext\\cncmd.exe") && !i.a("C:\\x\\explorer.exe"));
    }
}
