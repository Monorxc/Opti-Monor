//! Un faux Soloist, pour les essais : il parle comme la documentation de Spotify le dit, sans compte, sans Internet et sans un son. Jamais livré.
//! Ce que la personne ferait dans l'application Spotify s'écrit dans `telephone.txt`, à côté de ses données ; tout ce qu'il reçoit va dans `journal.txt`.
#[allow(dead_code)]
#[path = "../src/prise.rs"]
mod prise;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

fn maintenant() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64
}
/// Un réglage du faux, écrit à côté du programme : « nom=valeur ».
fn reglage(nom: &str) -> Option<String> {
    let f = std::env::current_exe().unwrap().with_file_name("faux.txt");
    std::fs::read_to_string(f).ok()?.lines().find_map(|l| l.strip_prefix(nom)?.strip_prefix('=').map(str::to_string))
}
fn noter(d: &Path, s: &str) {
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(d.join("journal.txt")).unwrap();
    writeln!(f, "{s}").unwrap();
}
/// « spotify:track:nom2500 » dure 2,5 secondes.
fn duree(uri: &str) -> u64 {
    let n = uri.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    uri[n..].parse().unwrap_or(200_000)
}
struct Faux {
    d: PathBuf,
    client: Option<TcpStream>,
    connecte: bool,
    actif: bool,
    uri: String,
    file: Vec<String>,
    statut: &'static str,
    pos: u64,
    depuis: Instant,
    charge: Option<Instant>,
    volume: u64,
    repete: bool,
}
impl Faux {
    fn dire(&mut self, v: Value) {
        let t = v.to_string().into_bytes();
        let mut o = vec![0x81u8];
        if t.len() < 126 { o.push(t.len() as u8) } else { o.push(126); o.extend((t.len() as u16).to_be_bytes()) }
        o.extend(t);
        if let Some(c) = &mut self.client {
            c.set_nonblocking(false).unwrap();
            let _ = c.write_all(&o);
        }
    }
    fn position(&self) -> u64 {
        (self.pos + if self.statut == "playing" { self.depuis.elapsed().as_millis() as u64 } else { 0 }).min(duree(&self.uri))
    }
    fn place(&self) -> Value {
        // Son horloge a une heure d'avance : l'heure du PC ne doit pas compter.
        json!({"position_ms": self.position(), "timestamp_ms": maintenant() + 3_600_000, "speed": if self.statut == "playing" { 1.0 } else { 0.0 }})
    }
    fn titre(&self) -> Value {
        if self.uri.is_empty() {
            return json!({"uri": "", "entity_type": ""});
        }
        // Certains titres ont une autre adresse dans ce pays.
        let uri = self.uri.replace("relie", "ici");
        let nom = |n: &str| json!({"identity": {"name": n}});
        json!({"uri": uri, "entity_type": "track", "decorations": {
            "identity": {"name": format!("Titre {uri}")},
            "visual_identity": {"cover": [{"url": "https://i.scdn.co/image/ab67616d00001e02", "size": "default"}, {"url": "https://ailleurs.example/x", "size": "large"}]},
            "parent": {"entity": {"uri": "spotify:album:a", "entity_type": "album", "decorations": nom("Album")}},
            "creators": [{"entity": {"uri": "spotify:artist:z", "entity_type": "artist", "decorations": nom("Zoé")}}, {"entity": {"entity_type": "artist", "decorations": nom("Max")}}],
            "playback": {"duration_ms": duree(&self.uri), "content_ratings": []}}})
    }
    fn tableau(&mut self) {
        let v = json!({"type": "playback_state", "status": self.statut, "audio_quality": {"tier": "very_high", "source_bit_depth": null}, "item": self.titre(), "context": {"uri": ""}, "position": self.place(),
            "volume": self.volume, "is_active": self.actif, "options": {"shuffle": false, "repeat": if self.repete { "track" } else { "off" }, "playback_speed": 1.0, "modes": {}}, "available_actions": {"pause": {}}});
        self.dire(v);
    }
    fn compte(&mut self) {
        self.dire(json!({"type": "auth_state", "logged_in": self.connecte, "is_active": self.actif, "device_name": "Opti Monor"}));
    }
    fn etat(&mut self, s: &'static str) {
        (self.pos, self.depuis, self.statut) = (self.position(), Instant::now(), s);
        self.dire(json!({"type": "playback_changed", "status": s}));
        self.tableau();
    }
    fn passer(&mut self, uri: String) {
        (self.uri, self.pos, self.depuis, self.statut) = (uri, 0, Instant::now(), "buffering");
        self.actif = true;
        let v = json!({"type": "track_changed", "item": self.titre()});
        self.dire(v);
        self.tableau();
        self.charge = Some(Instant::now() + Duration::from_millis(60));
    }
    /// La file d'abord, puis ce que Spotify choisit tout seul.
    fn suite(&mut self) -> String {
        if self.file.is_empty() { "spotify:track:auto90000".into() } else { self.file.remove(0) }
    }
    fn commande(&mut self, t: &str) {
        let v: Value = serde_json::from_str(t).unwrap();
        noter(&self.d, t);
        let c = v["command"].as_str().unwrap().to_string();
        if !self.connecte && c != "get_auth_state" {
            return self.dire(json!({"type": "error", "message": "command requires authentication"}));
        }
        let uri = v["uri"].as_str().unwrap_or("").to_string();
        if uri.contains("refus") {
            return self.dire(json!({"type": "error", "message": "play failed"}));
        }
        match c.as_str() {
            "get_state" => return self.tableau(),
            "get_auth_state" => return self.compte(),
            _ => self.dire(json!({"type": "command_result", "command": c})),
        }
        match c.as_str() {
            "play" if !uri.is_empty() => self.passer(uri),
            "play" => self.etat("playing"),
            "pause" => self.etat("paused"),
            "seek" => {
                (self.pos, self.depuis) = (v["position_ms"].as_u64().unwrap(), Instant::now());
                let p = self.place();
                self.dire(json!({"type": "position_sync", "position": p}));
            }
            "skip_next" => { let u = self.suite(); self.passer(u) }
            "skip_prev" => self.passer("spotify:track:avant80000".into()),
            "add_to_queue" => self.file.push(uri),
            "set_volume" => {
                self.volume = v["volume"].as_u64().unwrap();
                self.dire(json!({"type": "volume_changed", "volume": self.volume}));
            }
            "set_repeat_track" => self.repete = false,
            _ => {}
        }
    }
    /// L'application Spotify de la personne.
    fn telephone(&mut self, l: &str) {
        let (c, x) = l.split_once(' ').unwrap_or((l, ""));
        match c {
            "choisir" => {
                std::fs::write(self.d.join("connexion.txt"), "1").unwrap();
                (self.connecte, self.actif) = (true, true);
                self.compte();
                self.tableau();
            }
            "deconnecter" => { self.connecte = false; self.compte() }
            "joue" => self.passer(x.into()),
            "pause" => self.etat("paused"),
            "lecture" => self.etat("playing"),
            "suivant" => { let u = self.suite(); self.passer(u) }
            "volume" => {
                self.volume = x.parse().unwrap();
                self.dire(json!({"type": "volume_changed", "volume": self.volume}));
            }
            "repete" => { self.repete = true; self.tableau() }
            "autre" => {
                self.actif = false;
                self.dire(json!({"type": "device_changed", "is_active": false, "device_name": "Salon"}));
                self.etat("paused");
            }
            "tombe" => std::process::exit(1),
            _ => panic!("{l}"),
        }
    }
    fn avancer(&mut self) {
        if self.charge.take_if(|q| *q <= Instant::now()).is_some() {
            self.etat("playing");
        }
        if self.statut == "playing" && self.position() >= duree(&self.uri) {
            let u = if self.repete { self.uri.clone() } else { self.suite() };
            self.passer(u);
        }
    }
}
fn accueillir(s: &mut TcpStream) {
    let (mut o, mut c) = (vec![], [0u8]);
    while !o.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut c).unwrap();
        o.push(c[0]);
    }
    let t = String::from_utf8(o).unwrap();
    let cle = t.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap();
    write!(s, "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n", prise::reponse(cle).unwrap()).unwrap();
}
/// Le message suivant, s'il y en a un. Une erreur : parti.
fn lire(s: &mut TcpStream) -> std::io::Result<Option<String>> {
    s.set_nonblocking(true)?;
    let mut e = [0u8; 1];
    match s.peek(&mut e) {
        Ok(0) => return Err(std::io::ErrorKind::UnexpectedEof.into()),
        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => return Ok(None),
        Err(e) => return Err(e),
        Ok(_) => {}
    }
    s.set_nonblocking(false)?;
    let mut e = [0u8; 2];
    s.read_exact(&mut e)?;
    let mut n = (e[1] & 0x7f) as usize;
    if n == 126 {
        let mut o = [0u8; 2];
        s.read_exact(&mut o)?;
        n = u16::from_be_bytes(o) as usize;
    }
    let mut m = [0u8; 4];
    s.read_exact(&mut m)?;
    let mut o = vec![0u8; n];
    s.read_exact(&mut o)?;
    o.iter_mut().enumerate().for_each(|(i, c)| *c ^= m[i % 4]);
    Ok(Some(String::from_utf8(o).unwrap()))
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let apres = |n: &str| a.iter().position(|x| x == n).and_then(|i| a.get(i + 1)).cloned();
    if a.first().is_some_and(|x| x == "--version") {
        println!("soloist 2.1.0 build {} (faux) windows x86_64", reglage("faite").unwrap_or((maintenant() / 1000).to_string()));
        std::process::exit(reglage("code_version").map_or(0, |c| c.parse().unwrap()));
    }
    let d = PathBuf::from(apres("-D").unwrap());
    noter(&d, &format!("lance {} {}", std::process::id(), a.join(" ")));
    if a[0] == "setup-api-key" {
        let mut s = String::new();
        std::io::stdin().read_line(&mut s).unwrap();
        let s = s.trim_end();
        if s.is_empty() || s.len() > 4096 || !s.bytes().all(|c| c.is_ascii_graphic()) || s.starts_with("REFUSE") {
            std::process::exit(1);
        }
        std::fs::write(d.join("cle-du-faux.txt"), s).unwrap();
        return;
    }
    if let Some(c) = reglage("sortie") {
        std::process::exit(c.parse().unwrap());
    }
    if !d.join("cle-du-faux.txt").exists() {
        std::process::exit(1);
    }
    std::fs::create_dir_all(apres("-C").unwrap()).unwrap();
    let porte = TcpListener::bind(apres("-w").unwrap()).unwrap();
    porte.set_nonblocking(true).unwrap();
    std::fs::write(d.join("ws.addr"), "127.0.0.1").unwrap();
    std::fs::write(d.join("ws.port"), porte.local_addr().unwrap().port().to_string()).unwrap();
    let connecte = d.join("connexion.txt").exists();
    let mut f = Faux { d: d.clone(), client: None, connecte, actif: false, uri: String::new(), file: vec![], statut: "idle", pos: 0, depuis: Instant::now(), charge: None, volume: apres("-i").unwrap().parse().unwrap(), repete: false };
    loop {
        if let Ok((mut s, _)) = porte.accept() {
            s.set_nonblocking(false).unwrap();
            accueillir(&mut s);
            f.client = Some(s);
            f.compte();
            if f.connecte {
                f.tableau();
            }
        }
        match f.client.as_mut().map(lire) {
            Some(Ok(Some(t))) => {
                f.commande(&t);
                continue;
            }
            Some(Err(_)) => f.client = None,
            _ => {}
        }
        let (de, pris) = (d.join("telephone.txt"), d.join("telephone.pris"));
        if std::fs::rename(&de, &pris).is_ok() {
            for l in std::fs::read_to_string(&pris).unwrap().lines() {
                f.telephone(l);
            }
        }
        f.avancer();
        std::thread::sleep(Duration::from_millis(8));
    }
}
