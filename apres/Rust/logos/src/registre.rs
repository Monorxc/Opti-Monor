//! Le registre de Windows, juste ce qu'il faut : lire, écrire et effacer des nombres et des textes de l'utilisateur.
use crate::base::{etroit, large, p};
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

pub struct Cle(HKEY);
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
impl Cle {
    pub fn ouvrir(racine: HKEY, chemin: &str, ecrire: bool) -> Option<Cle> {
        let mut k = HKEY::default();
        let droits = if ecrire { KEY_READ | KEY_SET_VALUE } else { KEY_READ };
        (unsafe { RegOpenKeyExW(racine, p(&large(chemin)), None, droits, &mut k) } == ERROR_SUCCESS).then_some(Cle(k))
    }
    pub fn moi(chemin: &str, ecrire: bool) -> Option<Cle> {
        Self::ouvrir(HKEY_CURRENT_USER, chemin, ecrire)
    }
    pub fn combien(&self) -> u32 {
        let mut n = 0;
        unsafe { let _ = RegQueryInfoKeyW(self.0, None, None, None, Some(&mut n), None, None, None, None, None, None, None); }
        n
    }
    pub fn dedans(&self) -> Vec<String> {
        let mut v = vec![];
        let mut b = [0u16; 256];
        loop {
            let mut n = b.len() as u32;
            if unsafe { RegEnumKeyExW(self.0, v.len() as u32, Some(windows::core::PWSTR(b.as_mut_ptr())), &mut n, None, None, None, None) } != ERROR_SUCCESS {
                return v;
            }
            v.push(String::from_utf16_lossy(&b[..n as usize]));
        }
    }
    fn lire(&self, nom: &str, sorte: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
        let n = large(nom);
        unsafe {
            let mut t = 0;
            if RegGetValueW(self.0, PCWSTR::null(), p(&n), sorte, None, None, Some(&mut t)) != ERROR_SUCCESS {
                return None;
            }
            let mut b = vec![0u8; t as usize + 2];
            t = b.len() as u32;
            (RegGetValueW(self.0, PCWSTR::null(), p(&n), sorte, None, Some(b.as_mut_ptr() as _), Some(&mut t)) == ERROR_SUCCESS).then(|| {
                b.truncate(t as usize);
                b
            })
        }
    }
    pub fn nombre(&self, nom: &str) -> Option<i32> {
        self.lire(nom, RRF_RT_REG_DWORD).and_then(|b| Some(i32::from_le_bytes(b.get(..4)?.try_into().ok()?)))
    }
    pub fn texte(&self, nom: &str) -> Option<String> {
        self.lire(nom, RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ).map(|b| etroit(&b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
    }
    /// `None` efface la valeur.
    pub fn poser(&self, nom: &str, v: Option<i32>) {
        let n = large(nom);
        unsafe {
            let _ = match v {
                Some(v) => RegSetValueExW(self.0, p(&n), None, REG_DWORD, Some(&v.to_le_bytes())),
                None => RegDeleteValueW(self.0, p(&n)),
            };
        }
    }
}
