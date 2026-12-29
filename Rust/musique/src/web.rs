//! Les demandes à un site, avec ce que Windows a déjà (WinHTTP). En HTTPS seulement.
use crate::langue::{t, tf};
use windows::core::*;
use windows::Win32::Foundation::GetLastError;
use windows::Win32::Networking::WinHttp::*;

struct Http(*mut core::ffi::c_void);
impl Drop for Http {
    fn drop(&mut self) {
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}
/// Le code du site (0 : pas de réponse), et une phrase pour la personne.
#[derive(Debug, Clone, PartialEq)]
pub struct Souci(pub u32, pub String);

fn dire(code: u32) -> Souci {
    Souci(if (300..=599).contains(&code) { code } else { 0 }, match code {
        12007 | 12029 | 12015 => t("Le site est injoignable : vérifie ta connexion à Internet.").into(),
        12002 | 12017 => t("Le site ne répond pas.").into(),
        12175 | 12045 | 12037 | 12038 | 12157 => t("La connexion sécurisée a échoué : vérifie la date et l'heure du PC.").into(),
        300..=599 => tf("Le site a répondu par une erreur (%1).", &[&code]),
        _ => t("La connexion a été coupée.").into(),
    })
}
/// `suite` reçoit chaque morceau, avec la taille annoncée (0 : inconnue) ; faux : on s'arrête là. `suivre` : le site peut renvoyer vers une autre adresse.
fn lire(verbe: PCWSTR, adresse: &str, entetes: &str, corps: &[u8], secondes: u32, suivre: bool, suite: &mut dyn FnMut(&[u8], u64) -> bool) -> std::result::Result<(), Souci> {
    let rate = || dire(unsafe { GetLastError().0 });
    let Some((hote, chemin)) = adresse.strip_prefix("https://").and_then(|a| a.find('/').map(|i| a.split_at(i))) else { return Err(dire(12175)) };
    let ouvrir = |p: *mut core::ffi::c_void| if p.is_null() { Err(rate()) } else { Ok(Http(p)) };
    unsafe {
        let s = ouvrir(WinHttpOpen(w!("OptiMonor-Musique"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None, None, 0))?;
        let ms = (secondes * 1000) as i32;
        let _ = WinHttpSetTimeouts(s.0, ms, ms, ms, ms);
        let k = ouvrir(WinHttpConnect(s.0, &HSTRING::from(hote), INTERNET_DEFAULT_HTTPS_PORT, 0))?;
        let r = ouvrir(WinHttpOpenRequest(k.0, verbe, &HSTRING::from(chemin), None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let zip = (WINHTTP_DECOMPRESSION_FLAG_GZIP | WINHTTP_DECOMPRESSION_FLAG_DEFLATE).to_le_bytes();
        let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DECOMPRESSION, Some(&zip));
        if !suivre {
            let _ = WinHttpSetOption(Some(r.0), WINHTTP_OPTION_REDIRECT_POLICY, Some(&WINHTTP_OPTION_REDIRECT_POLICY_NEVER.to_le_bytes()));
        }
        let e: Vec<u16> = entetes.encode_utf16().collect();
        let n = corps.len() as u32;
        WinHttpSendRequest(r.0, if e.is_empty() { None } else { Some(&e) }, (n > 0).then_some(corps.as_ptr() as _), n, n, 0).map_err(|_| rate())?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).map_err(|_| rate())?;
        let (mut code, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut n, std::ptr::null_mut()).map_err(|_| rate())?;
        if code >= 300 {
            return Err(dire(code));
        }
        let (mut total, mut n) = (0u32, 4u32);
        let _ = WinHttpQueryHeaders(r.0, WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut total as *mut _ as _), &mut n, std::ptr::null_mut());
        let mut o = [0u8; 16 * 1024];
        loop {
            let mut lu = 0;
            WinHttpReadData(r.0, o.as_mut_ptr() as _, o.len() as u32, &mut lu).map_err(|_| rate())?;
            if lu == 0 {
                return Ok(());
            }
            if !suite(&o[..lu as usize], total as u64) {
                return Err(Souci(0, t("La réponse du site est trop grosse.").into()));
            }
        }
    }
}
fn demander(verbe: PCWSTR, adresse: &str, entetes: &str, corps: &[u8], secondes: u32, max: usize) -> std::result::Result<Vec<u8>, Souci> {
    let mut tout = vec![];
    lire(verbe, adresse, entetes, corps, secondes, true, &mut |o, _| {
        tout.extend_from_slice(o);
        tout.len() <= max
    })?;
    Ok(tout)
}
/// Un gros fichier, morceau par morceau. Seulement de cette adresse : un renvoi vers une autre est refusé.
pub fn descendre(adresse: &str, secondes: u32, suite: &mut dyn FnMut(&[u8], u64) -> bool) -> std::result::Result<(), Souci> {
    lire(w!("GET"), adresse, "", &[], secondes, false, suite)
}
/// `max` : au-delà, la réponse est refusée.
pub fn prendre(adresse: &str, entetes: &str, secondes: u32, max: usize) -> std::result::Result<Vec<u8>, Souci> {
    demander(w!("GET"), adresse, entetes, &[], secondes, max)
}
pub fn envoyer(adresse: &str, formulaire: &str, secondes: u32) -> std::result::Result<Vec<u8>, Souci> {
    demander(w!("POST"), adresse, "Content-Type: application/x-www-form-urlencoded", formulaire.as_bytes(), secondes, 1 << 20)
}
/// Pour mettre un texte dans une adresse.
pub fn pour_adresse(s: &str) -> String {
    s.bytes().map(|c| if c.is_ascii_alphanumeric() || b"-_.~".contains(&c) { (c as char).to_string() } else { format!("%{c:02X}") }).collect()
}
/// Le contraire.
pub fn d_adresse(s: &str) -> String {
    let o = s.as_bytes();
    let (mut v, mut i) = (vec![], 0);
    while i < o.len() {
        let hexa = (o[i] == b'%').then(|| s.get(i + 1..i + 3)).flatten().and_then(|h| u8::from_str_radix(h, 16).ok());
        v.push(hexa.unwrap_or(if o[i] == b'+' { b' ' } else { o[i] }));
        i += if hexa.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&v).into_owned()
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn adresses() {
        assert_eq!(pour_adresse("Été & Co/1"), "%C3%89t%C3%A9%20%26%20Co%2F1");
        assert_eq!(d_adresse("%C3%89t%C3%A9+%26%20Co%2F1%"), "Été & Co/1%");
        assert_eq!(prendre("http://exemple.fr/", "", 1, 10).unwrap_err().0, 0, "jamais sans sécurité");
    }
}
