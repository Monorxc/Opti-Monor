//! Parler à G HUB sur ce PC (ws://127.0.0.1:9010), par la même interface locale que sa propre fenêtre.
use serde_json::{json, Value};
use std::io::{Error, Read, Result, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::time::{Duration, Instant};

pub struct Prise(TcpStream);
impl Prise {
    pub fn ouvrir() -> Option<Prise> {
        Self::frapper(9010).ok()
    }
    fn frapper(port: u16) -> Result<Prise> {
        let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], port).into(), Duration::from_secs(2))?;
        s.set_read_timeout(Some(Duration::from_secs(3)))?;
        s.set_write_timeout(Some(Duration::from_secs(2)))?;
        s.write_all(format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: b3B0aW1vbm9yLWxvZ29zMQ==\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Protocol: json\r\nOrigin: file://\r\n\r\n").as_bytes())?;
        let mut tete = vec![];
        let mut o = [0u8];
        while !tete.ends_with(b"\r\n\r\n") && tete.len() < 4096 {
            s.read_exact(&mut o)?;
            tete.push(o[0]);
        }
        if tete.starts_with(b"HTTP/1.1 101") { Ok(Prise(s)) } else { Err(Error::other("refus")) }
    }
    /// `None` : pas de réponse.
    pub fn lire(&mut self, chemin: &str) -> Option<Value> {
        self.demander("GET", chemin, &Value::Null)
    }
    pub fn lire_avec(&mut self, chemin: &str, question: &Value) -> Option<Value> {
        self.demander("GET", chemin, question)
    }
    /// `None` : pas de réponse, ou un changement refusé.
    pub fn ecrire(&mut self, chemin: &str, contenu: &Value) -> Option<Value> {
        self.demander("SET", chemin, contenu)
    }
    /// G HUB envoie aussi des notifications : on attend la réponse à notre message.
    fn demander(&mut self, verbe: &str, chemin: &str, contenu: &Value) -> Option<Value> {
        static NUMERO: AtomicU32 = AtomicU32::new(0);
        let id = format!("batteries-{}", NUMERO.fetch_add(1, Relaxed) + 1);
        let mut m = json!({ "msgId": id, "verb": verbe, "path": chemin });
        if !contenu.is_null() {
            m["payload"] = contenu.clone();
        }
        self.0.write_all(&trame(1, m.to_string().as_bytes())).ok()?;
        let fin = Instant::now() + Duration::from_secs(3);
        while Instant::now() < fin {
            let v: Value = serde_json::from_slice(&self.message().ok()?).unwrap_or_default();
            if v["msgId"] == *id {
                return if verbe != "GET" && v["result"]["code"] != "SUCCESS" { None } else { Some(v.get("payload").filter(|p| p.is_object()).cloned().unwrap_or_else(|| json!({}))) };
            }
        }
        None
    }
    fn message(&mut self) -> Result<Vec<u8>> {
        let mut tout = vec![];
        loop {
            let mut t = [0u8; 2];
            self.0.read_exact(&mut t)?;
            let n = match t[1] & 0x7f {
                126 => {
                    let mut l = [0u8; 2];
                    self.0.read_exact(&mut l)?;
                    u16::from_be_bytes(l) as u64
                }
                127 => {
                    let mut l = [0u8; 8];
                    self.0.read_exact(&mut l)?;
                    u64::from_be_bytes(l)
                }
                n => n as u64,
            };
            if n > 16 << 20 {
                return Err(Error::other("trop long"));
            }
            let mut c = vec![0u8; n as usize];
            self.0.read_exact(&mut c)?;
            match t[0] & 0x0f {
                8 => return Err(Error::other("fermé")),
                9 => self.0.write_all(&trame(10, &c))?,
                10 => {}
                _ => {
                    tout.extend(c);
                    if t[0] & 0x80 != 0 {
                        return Ok(tout);
                    }
                }
            }
        }
    }
}
impl Drop for Prise {
    fn drop(&mut self) {
        let _ = self.0.write_all(&trame(8, &[]));
    }
}
/// Un message comme le veut le protocole : ce qui part d'un client est toujours brouillé.
fn trame(genre: u8, c: &[u8]) -> Vec<u8> {
    const CLE: [u8; 4] = [0x4f, 0x70, 0x74, 0x69];
    let mut v = vec![0x80 | genre];
    match c.len() {
        n @ 0..=125 => v.push(0x80 | n as u8),
        n @ 126..=65535 => {
            v.push(0x80 | 126);
            v.extend((n as u16).to_be_bytes());
        }
        n => {
            v.push(0x80 | 127);
            v.extend((n as u64).to_be_bytes());
        }
    }
    v.extend(CLE);
    v.extend(c.iter().enumerate().map(|(i, o)| o ^ CLE[i % 4]));
    v
}
