//! Lire et écrire le registre, en peu de mots.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Registry::*;

pub struct Cle(pub HKEY);
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
pub fn ouvrir(r: HKEY, c: &str, droits: REG_SAM_FLAGS) -> Option<Cle> {
    let mut k = HKEY::default();
    (unsafe { RegOpenKeyExW(r, &HSTRING::from(c), None, droits, &mut k) } == ERROR_SUCCESS).then_some(Cle(k))
}
fn valeur(r: HKEY, c: &str, n: &str, genres: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
    let (c, n) = (HSTRING::from(c), HSTRING::from(n));
    let mut t = 0;
    unsafe {
        RegGetValueW(r, &c, &n, genres, None, None, Some(&mut t)).ok().ok()?;
        let mut o = vec![0u8; t as usize + 2];
        t = o.len() as u32;
        RegGetValueW(r, &c, &n, genres, None, Some(o.as_mut_ptr() as _), Some(&mut t)).ok().ok()?;
        o.truncate(t as usize);
        Some(o)
    }
}
/// Les %VARIABLES% restent telles quelles.
pub fn texte(r: HKEY, c: &str, n: &str) -> Option<String> {
    let o = valeur(r, c, n, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ | RRF_NOEXPAND)?;
    let u: Vec<u16> = o.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect();
    Some(String::from_utf16_lossy(&u[..u.iter().position(|c| *c == 0).unwrap_or(u.len())]))
}
pub fn nombre(r: HKEY, c: &str, n: &str) -> Option<u32> {
    valeur(r, c, n, RRF_RT_REG_DWORD).and_then(|o| Some(u32::from_le_bytes(o.get(..4)?.try_into().ok()?)))
}
pub fn octets(r: HKEY, c: &str, n: &str) -> Option<Vec<u8>> {
    valeur(r, c, n, RRF_RT_REG_BINARY).filter(|o| !o.is_empty())
}
/// Les noms de ses valeurs, ou de ses clés.
pub fn noms(r: HKEY, c: &str, cles: bool) -> Vec<String> {
    let Some(k) = ouvrir(r, c, KEY_READ) else { return vec![] };
    let mut v = vec![];
    for i in 0.. {
        let mut o = vec![0u16; 16_400];
        let mut n = o.len() as u32;
        let e = unsafe { if cles { RegEnumKeyExW(k.0, i, Some(PWSTR(o.as_mut_ptr())), &mut n, None, None, None, None) } else { RegEnumValueW(k.0, i, Some(PWSTR(o.as_mut_ptr())), &mut n, None, None, None, None) } };
        if e != ERROR_SUCCESS {
            break;
        }
        v.push(String::from_utf16_lossy(&o[..n as usize]));
    }
    v
}
pub fn ecrire(r: HKEY, c: &str, n: &str, genre: REG_VALUE_TYPE, o: &[u8]) -> Result<()> {
    let mut k = HKEY::default();
    unsafe {
        RegCreateKeyExW(r, &HSTRING::from(c), None, None, REG_OPTION_NON_VOLATILE, KEY_SET_VALUE, None, &mut k, None).ok()?;
        let k = Cle(k);
        RegSetValueExW(k.0, &HSTRING::from(n), None, genre, Some(o)).ok()
    }
}
pub fn ecrire_texte(r: HKEY, c: &str, n: &str, s: &str) -> Result<()> {
    ecrire(r, c, n, REG_SZ, &s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>())
}
pub fn effacer(r: HKEY, c: &str, n: &str) -> Result<()> {
    match unsafe { RegDeleteKeyValueW(r, &HSTRING::from(c), &HSTRING::from(n)) } {
        ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
        e => e.ok(),
    }
}
