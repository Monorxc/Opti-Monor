//! La connexion se fait sur le site de Spotify, dans le navigateur de la personne : ce programme ne voit jamais le mot de passe.
//! Spotify renvoie ensuite le navigateur vers une adresse de ce PC (127.0.0.1), qui n'écoute que pendant la connexion.
use crate::langue::{t, tf};
use crate::web;
use std::io::{Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use std::time::Duration;
use windows::Win32::Security::Cryptography::*;

/// Écouter de la musique, et lire ses listes. Rien pour les changer. « user-read-private » dit si le compte est Premium.
const DROITS: &str = "streaming user-read-private user-library-read playlist-read-private playlist-read-collaborative";

fn hasard() -> Result<String, String> {
    let mut o = [0u8; 48];
    unsafe { BCryptGenRandom(None, &mut o, BCRYPT_USE_SYSTEM_PREFERRED_RNG).ok().map_err(|e| e.message())? };
    Ok(base64(&o))
}
fn empreinte(s: &str) -> Result<String, String> {
    let mut o = [0u8; 32];
    unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, None, s.as_bytes(), &mut o).ok().map_err(|e| e.message())? };
    Ok(base64(&o))
}
/// Celui des adresses, sans « = » à la fin.
fn base64(o: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut s = String::new();
    for m in o.chunks(3) {
        let n = m.iter().fold(0u32, |n, c| n << 8 | *c as u32) << (8 * (3 - m.len()));
        s.extend((0..=m.len()).map(|i| A[(n >> (18 - 6 * i) & 63) as usize] as char));
    }
    s
}
#[derive(Debug, PartialEq)]
enum Retour {
    Code(String),
    Refus(String),
    /// Autre chose que la réponse attendue : l'icône du site, un autre programme...
    Autre,
}
/// `ligne` : « GET /login?code=...&state=... HTTP/1.1 ». Sans le bon `etat`, ce n'est pas la réponse à notre demande.
fn lire_retour(ligne: &str, etat: &str) -> Retour {
    let Some(q) = ligne.strip_prefix("GET /login?").and_then(|x| x.split(' ').next()) else { return Retour::Autre };
    let prendre = |n: &str| q.split('&').filter_map(|x| x.split_once('=')).find(|x| x.0 == n).map(|x| web::d_adresse(x.1)).filter(|x| !x.is_empty());
    match (prendre("state"), prendre("code"), prendre("error")) {
        (Some(s), _, _) if s != etat => Retour::Autre,
        (Some(_), Some(c), None) => Retour::Code(c),
        (Some(_), _, Some(e)) => Retour::Refus(e),
        _ => Retour::Autre,
    }
}
fn repondre(s: &mut TcpStream, code: &str, texte: &str) {
    let texte = texte.replace('&', "&amp;").replace('<', "&lt;");
    let page = format!("<!doctype html><meta charset=utf-8><title>Opti Monor</title><style>body{{font:18px 'Segoe UI',sans-serif;display:grid;place-items:center;height:90vh;margin:0;background:#dfe7f5;color:#1b2333}}p{{background:#fff;border-radius:20px;padding:28px 36px;max-width:480px;text-align:center}}</style><p>{texte}</p>");
    let _ = write!(s, "HTTP/1.1 {code}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nContent-Security-Policy: default-src 'none'; style-src 'unsafe-inline'\r\nReferrer-Policy: no-referrer\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{page}", page.len());
    let _ = s.flush();
}
/// Pour arrêter l'attente depuis un autre fil.
#[derive(Clone)]
pub struct Arret(Arc<AtomicBool>, u16);
impl Arret {
    pub fn est(&self, port: u16) -> bool {
        self.1 == port
    }
    pub fn port(&self) -> u16 {
        self.1
    }
    pub fn arreter(&self) {
        self.0.store(true, SeqCst);
        // Il attend une visite : on lui en fait une.
        let _ = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, self.1).into(), Duration::from_millis(300));
    }
}
pub struct Attente {
    porte: TcpListener,
    pub adresse: String,
    retour: String,
    client: String,
    etat: String,
    preuve: String,
    pub arret: Arret,
}
impl Attente {
    pub fn nouvelle(client: &str) -> Result<Attente, String> {
        let porte = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
        let port = porte.local_addr().map_err(|e| e.to_string())?.port();
        let (etat, preuve, retour) = (hasard()?, hasard()?, format!("http://127.0.0.1:{port}/login"));
        let p = web::pour_adresse;
        let adresse = format!("https://accounts.spotify.com/authorize?response_type=code&client_id={}&redirect_uri={}&scope={}&state={etat}&code_challenge_method=S256&code_challenge={}", p(client), p(&retour), p(DROITS), empreinte(&preuve)?);
        Ok(Attente { porte, adresse, retour, client: client.into(), etat, preuve, arret: Arret(Arc::new(AtomicBool::new(false)), port) })
    }
    /// Attend le retour du navigateur, puis échange le code reçu contre un jeton. `None` : on a annulé.
    pub fn attendre(self) -> Option<Result<String, String>> {
        let code = match self.code()? {
            Ok(c) => c,
            Err(e) => return Some(Err(e)),
        };
        let p = web::pour_adresse;
        let f = format!("grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}", p(&code), p(&self.retour), p(&self.client), p(&self.preuve));
        Some(web::envoyer("https://accounts.spotify.com/api/token", &f, 20).map_err(|e| e.1).and_then(|o| {
            let v: serde_json::Value = serde_json::from_slice(&o).unwrap_or_default();
            v["access_token"].as_str().map(str::to_string).ok_or_else(|| t("Spotify n'a pas donné de jeton.").into())
        }))
    }
    fn code(&self) -> Option<Result<String, String>> {
        for s in self.porte.incoming() {
            if self.arret.0.load(SeqCst) {
                return None;
            }
            let Ok(mut s) = s else { continue };
            let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
            let _ = s.set_write_timeout(Some(Duration::from_secs(3)));
            let (mut o, mut lu) = (vec![0u8; 8192], 0);
            while lu < o.len() && !o[..lu].windows(4).any(|w| w == b"\r\n\r\n") {
                match s.read(&mut o[lu..]) {
                    Ok(n) if n > 0 => lu += n,
                    _ => break,
                }
            }
            let texte = String::from_utf8_lossy(&o[..lu]);
            match lire_retour(texte.lines().next().unwrap_or(""), &self.etat) {
                Retour::Code(c) => {
                    repondre(&mut s, "200 OK", t("C'est bon : tu peux fermer cet onglet et revenir dans Opti Monor."));
                    return Some(Ok(c));
                }
                Retour::Refus(e) => {
                    repondre(&mut s, "200 OK", t("La connexion a été refusée. Tu peux fermer cet onglet."));
                    return Some(Err(if e == "access_denied" { t("Tu as refusé la connexion sur le site de Spotify.").into() } else { tf("Spotify a refusé la connexion : %1", &[&e]) }));
                }
                Retour::Autre => repondre(&mut s, "404 Not Found", t("Rien ici.")),
            }
        }
        None
    }
}
/// Le compte est-il Premium ? `None` : Spotify ne l'a pas dit.
pub fn premium(jeton: &str) -> Option<bool> {
    let o = web::prendre("https://api.spotify.com/v1/me", &format!("Authorization: Bearer {jeton}"), 10, 1 << 20).ok()?;
    lire_offre(&o)
}
fn lire_offre(o: &[u8]) -> Option<bool> {
    serde_json::from_slice::<serde_json::Value>(o).ok()?["product"].as_str().map(|p| p == "premium")
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn preuve() {
        // L'exemple de la norme (RFC 7636, annexe B).
        assert_eq!(empreinte("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk").unwrap(), "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM");
        assert_eq!([&b""[..], b"f", b"fo", b"foo", b"foob"].map(base64), ["", "Zg", "Zm8", "Zm9v", "Zm9vYg"]);
        let (a, b) = (hasard().unwrap(), hasard().unwrap());
        assert!(a.len() == 64 && a != b);
    }
    #[test]
    fn retours() {
        let l = |s: &str| lire_retour(s, "E1");
        assert_eq!(l("GET /login?code=a%2Fb&state=E1 HTTP/1.1"), Retour::Code("a/b".into()));
        assert_eq!(l("GET /login?error=access_denied&state=E1 HTTP/1.1"), Retour::Refus("access_denied".into()));
        for x in ["GET /login?code=ab&state=E2 HTTP/1.1", "GET /login?code=ab HTTP/1.1", "GET /login?state=E1 HTTP/1.1", "GET /favicon.ico HTTP/1.1", "POST /login?code=ab&state=E1 HTTP/1.1", ""] {
            assert_eq!(l(x), Retour::Autre, "{x}");
        }
        assert_eq!([&br#"{"product":"premium"}"#[..], br#"{"product":"free"}"#, br#"{}"#, b"?"].map(lire_offre), [Some(true), Some(false), None, None]);
    }
    /// Le vrai aller-retour sur ce PC, sans Spotify : un faux navigateur frappe à la porte.
    #[test]
    fn porte() {
        let visite = |port: u16, q: String| {
            let mut s = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
            write!(s, "GET {q} HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n").unwrap();
            let mut r = String::new();
            s.read_to_string(&mut r).unwrap();
            r
        };
        let a = Attente::nouvelle("client").unwrap();
        assert!(a.adresse.starts_with("https://accounts.spotify.com/authorize?") && a.adresse.contains("code_challenge_method=S256") && !a.adresse.contains(&a.preuve));
        let (port, etat) = (a.arret.1, a.etat.clone());
        let f = std::thread::spawn(move || a.code());
        assert!(visite(port, "/favicon.ico".into()).starts_with("HTTP/1.1 404"));
        assert!(visite(port, "/login?code=vole&state=autre".into()).starts_with("HTTP/1.1 404"));
        assert!(visite(port, format!("/login?code=bon&state={etat}")).starts_with("HTTP/1.1 200"));
        assert_eq!(f.join().unwrap(), Some(Ok("bon".into())));
        let a = Attente::nouvelle("client").unwrap();
        let arret = a.arret.clone();
        let f = std::thread::spawn(move || a.code());
        arret.arreter();
        assert_eq!(f.join().unwrap(), None);
    }
}
