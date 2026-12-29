//! Une prise WebSocket (RFC 6455), en client et sur ce PC seulement : pour parler à Soloist. Rien d'autre que des textes.
use std::io::{Error, ErrorKind, Read, Result, Write};
use std::net::{Ipv4Addr, Shutdown, TcpStream};
use std::time::Duration;
use windows::Win32::Security::Cryptography::*;

/// Au-delà, le message est refusé.
const MAX: usize = 8 << 20;

fn rate(s: &str) -> Error {
    Error::new(ErrorKind::InvalidData, s)
}
fn hasard<const N: usize>() -> Result<[u8; N]> {
    let mut o = [0u8; N];
    unsafe { BCryptGenRandom(None, &mut o, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().map_err(|e| rate(&e.message()))? };
    Ok(o)
}
fn base64(o: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::new();
    for m in o.chunks(3) {
        let n = m.iter().fold(0u32, |n, c| n << 8 | *c as u32) << (8 * (3 - m.len()));
        s.extend((0..4).map(|i| if i <= m.len() { A[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' }));
    }
    s
}
/// Ce que l'autre côté doit répondre à notre clé : la preuve que c'est bien une prise WebSocket.
pub fn reponse(cle: &str) -> Result<String> {
    let mut o = [0u8; 20];
    let s = format!("{cle}258EAFA5-E914-47DA-95CA-C5AB0DC85B11");
    unsafe { BCryptHash(BCRYPT_SHA1_ALG_HANDLE, None, s.as_bytes(), &mut o).ok().map_err(|e| rate(&e.message()))? };
    Ok(base64(&o))
}

/// Le côté qui parle. Le côté qui écoute est rendu à part, pour son propre fil.
pub struct Prise(TcpStream);
pub struct Ecoute(TcpStream);

pub fn ouvrir(port: u16) -> Result<(Prise, Ecoute)> {
    let mut s = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_secs(1))?;
    s.set_nodelay(true)?;
    s.set_read_timeout(Some(Duration::from_secs(3)))?;
    s.set_write_timeout(Some(Duration::from_secs(2)))?;
    let cle = base64(&hasard::<16>()?);
    write!(s, "GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {cle}\r\nSec-WebSocket-Version: 13\r\n\r\n")?;
    // Octet par octet : ce qui suit les entêtes est déjà le premier message.
    let (mut o, mut c) = (vec![], [0u8]);
    while !o.ends_with(b"\r\n\r\n") {
        s.read_exact(&mut c)?;
        o.push(c[0]);
        if o.len() > 8192 {
            return Err(rate("entêtes"));
        }
    }
    let texte = String::from_utf8_lossy(&o);
    let mut lignes = texte.split("\r\n");
    let accepte = lignes.next().is_some_and(|l| l.split(' ').nth(1) == Some("101"));
    let voulue = reponse(&cle)?;
    if !accepte || !lignes.filter_map(|l| l.split_once(':')).any(|(n, v)| n.eq_ignore_ascii_case("sec-websocket-accept") && v.trim() == voulue) {
        return Err(rate("ce n'est pas une prise WebSocket"));
    }
    s.set_read_timeout(None)?;
    Ok((Prise(s.try_clone()?), Ecoute(s)))
}
fn envoyer(s: &mut TcpStream, sorte: u8, texte: &[u8]) -> Result<()> {
    let masque = hasard::<4>()?;
    let mut o = vec![0x80 | sorte];
    match texte.len() {
        n @ 0..=125 => o.push(0x80 | n as u8),
        n @ 126..=65535 => {
            o.push(0x80 | 126);
            o.extend((n as u16).to_be_bytes());
        }
        n => {
            o.push(0x80 | 127);
            o.extend((n as u64).to_be_bytes());
        }
    }
    o.extend(masque);
    o.extend(texte.iter().enumerate().map(|(i, c)| c ^ masque[i % 4]));
    s.write_all(&o)
}
impl Prise {
    pub fn dire(&mut self, texte: &str) -> Result<()> {
        envoyer(&mut self.0, 1, texte.as_bytes())
    }
}
impl Drop for Prise {
    /// Le fil qui écoute s'arrête avec elle.
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}
impl Ecoute {
    /// Le message suivant. Une erreur : c'est fini.
    pub fn suivant(&mut self) -> Result<String> {
        let mut tout = vec![];
        loop {
            let mut e = [0u8; 2];
            self.0.read_exact(&mut e)?;
            let mut n = (e[1] & 0x7f) as u64;
            if n == 126 {
                let mut o = [0u8; 2];
                self.0.read_exact(&mut o)?;
                n = u16::from_be_bytes(o) as u64;
            } else if n == 127 {
                let mut o = [0u8; 8];
                self.0.read_exact(&mut o)?;
                n = u64::from_be_bytes(o);
            }
            // Un serveur ne masque jamais ce qu'il envoie.
            if e[1] & 0x80 != 0 || n > (MAX - tout.len()) as u64 {
                return Err(rate("message refusé"));
            }
            let mut o = vec![0u8; n as usize];
            self.0.read_exact(&mut o)?;
            match e[0] & 0x0f {
                0..=2 => {
                    tout.extend(o);
                    if e[0] & 0x80 != 0 {
                        return String::from_utf8(tout).map_err(|_| rate("texte"));
                    }
                }
                8 => return Err(ErrorKind::ConnectionAborted.into()),
                // Il demande si on est là.
                9 => envoyer(&mut self.0, 10, &o)?,
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use std::net::TcpListener;
    #[test]
    fn la_preuve_de_la_norme() {
        assert_eq!(reponse("dGhlIHNhbXBsZSBub25jZQ==").unwrap(), "s3pPLMBiTxaQ9kYGzzhZRbK+xOo=");
        assert_eq!((base64(b"a"), base64(b"ab"), base64(b"abc")), ("YQ==".into(), "YWI=".into(), "YWJj".into()));
    }
    /// Un message en deux morceaux, un « tu es là ? » au milieu, un long message, puis la fermeture.
    #[test]
    fn un_echange() {
        let porte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = porte.local_addr().unwrap().port();
        let serveur = std::thread::spawn(move || {
            let mut s = porte.accept().unwrap().0;
            let (mut o, mut c) = (vec![], [0u8]);
            while !o.ends_with(b"\r\n\r\n") {
                s.read_exact(&mut c).unwrap();
                o.push(c[0]);
            }
            let t = String::from_utf8(o).unwrap();
            let cle = t.lines().find_map(|l| l.strip_prefix("Sec-WebSocket-Key: ")).unwrap().to_string();
            write!(s, "HTTP/1.1 101 Switching Protocols\r\nsec-websocket-accept: {}\r\n\r\n", reponse(&cle).unwrap()).unwrap();
            s.write_all(&[0x01, 3, b'b', b'o', b'n', 0x89, 2, b'l', b'a', 0x80, 4, b'j', b'o', b'u', b'r']).unwrap();
            s.write_all(&[0x81, 126, 0x01, 0x2c]).unwrap();
            s.write_all(&[b'x'; 300]).unwrap();
            // Sa réponse à « tu es là ? », puis un texte : tous les deux masqués.
            let mut lire = || {
                let mut e = [0u8; 6];
                s.read_exact(&mut e).unwrap();
                assert!(e[1] & 0x80 != 0, "un client masque toujours");
                let mut o = vec![0u8; (e[1] & 0x7f) as usize];
                s.read_exact(&mut o).unwrap();
                (e[0], o.iter().enumerate().map(|(i, c)| c ^ e[2 + i % 4]).collect::<Vec<u8>>())
            };
            let v = (lire(), lire());
            s.write_all(&[0x88, 0]).unwrap();
            v
        });
        let (mut p, mut e) = ouvrir(port).unwrap();
        assert_eq!(e.suivant().unwrap(), "bonjour");
        assert_eq!(e.suivant().unwrap().len(), 300);
        p.dire("été").unwrap();
        assert!(e.suivant().is_err(), "fermée");
        let (pong, texte) = serveur.join().unwrap();
        assert_eq!((pong, texte), ((0x8a, b"la".to_vec()), (0x81, "été".as_bytes().to_vec())));
    }
    #[test]
    fn autre_chose_qu_une_prise() {
        let porte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = porte.local_addr().unwrap().port();
        let s = std::thread::spawn(move || porte.accept().unwrap().0.write_all(b"HTTP/1.1 200 OK\r\n\r\n").unwrap());
        assert!(ouvrir(port).is_err());
        s.join().unwrap();
    }
}
