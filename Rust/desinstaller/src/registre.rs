//! Lire, exporter et supprimer dans le registre. Les chemins s'écrivent « HKLM\SOFTWARE\... » ou « HKCU\Software\... » ; un essai les range sous une clé à lui (`Registre::sous`).
//! Rien ici ne décide si une clé peut partir : c'est `refus::cle`.
use crate::{dire, etendre, u16z};
use std::fmt::Write;
use windows::Win32::Foundation::*;
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows_core::{w, HSTRING, PWSTR};

/// Plus loin, une clé n'est plus celle d'un seul programme : on n'y touche pas.
const MAX_CLES: usize = 20_000;

#[derive(Clone, Debug, Default)]
pub struct Registre {
    /// Vide : le vrai. Sinon, la clé de HKCU où un essai range son faux registre.
    base: String,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Valeur {
    pub nom: String,
    pub genre: u32,
    pub octets: Vec<u8>,
}
impl Valeur {
    pub fn texte(&self) -> Option<String> {
        if ![REG_SZ.0, REG_EXPAND_SZ.0].contains(&self.genre) {
            return None;
        }
        Some(u16z(&self.octets.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()))
    }
    pub fn nombre(&self) -> Option<u32> {
        (self.genre == REG_DWORD.0 && self.octets.len() >= 4).then(|| u32::from_le_bytes([self.octets[0], self.octets[1], self.octets[2], self.octets[3]]))
    }
}
/// Une clé et tout ce qu'elle contient, telle que Windows la nomme vraiment.
#[derive(Clone, Debug, PartialEq)]
pub struct Arbre {
    pub chemin: String,
    pub valeurs: Vec<Valeur>,
    pub cles: Vec<Arbre>,
    /// Voir `Cle::droits`.
    pub droits: String,
}
impl Arbre {
    pub fn parcourir(&self, f: &mut dyn FnMut(&Arbre)) {
        f(self);
        self.cles.iter().for_each(|c| c.parcourir(f));
    }
}

/// Une clé ouverte.
pub struct Cle(HKEY);
/// Windows permet de se servir d'une clé ouverte depuis plusieurs fils.
unsafe impl Send for Cle {}
unsafe impl Sync for Cle {}
impl Drop for Cle {
    fn drop(&mut self) {
        let _ = unsafe { RegCloseKey(self.0) };
    }
}
impl Cle {
    pub fn cles(&self) -> Result<Vec<String>, String> {
        let mut v = vec![];
        for i in 0.. {
            let mut nom = [0u16; 256];
            let mut n = 256;
            match unsafe { RegEnumKeyExW(self.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, None, None, None) } {
                ERROR_SUCCESS => v.push(u16z(&nom)),
                ERROR_NO_MORE_ITEMS => break,
                e => return Err(dire(e.to_hresult().into())),
            }
        }
        Ok(v)
    }
    pub fn valeurs(&self) -> Result<Vec<Valeur>, String> {
        let (mut v, mut nom, mut o) = (vec![], vec![0u16; 16384], vec![0u8; 4096]);
        let mut i = 0;
        loop {
            let (mut n, mut lo, mut genre) = (nom.len() as u32, o.len() as u32, 0u32);
            match unsafe { RegEnumValueW(self.0, i, Some(PWSTR(nom.as_mut_ptr())), &mut n, None, Some(&mut genre), Some(o.as_mut_ptr()), Some(&mut lo)) } {
                ERROR_SUCCESS => {
                    v.push(Valeur { nom: String::from_utf16_lossy(&nom[..n as usize]), genre, octets: o[..lo as usize].to_vec() });
                    i += 1;
                }
                ERROR_MORE_DATA => o.resize((lo as usize).max(o.len() * 2), 0),
                ERROR_NO_MORE_ITEMS => return Ok(v),
                e => return Err(dire(e.to_hresult().into())),
            }
        }
    }
    pub fn valeur(&self, nom: &str) -> Option<Valeur> {
        let h = HSTRING::from(nom);
        let (mut genre, mut n) = (REG_VALUE_TYPE::default(), 0u32);
        unsafe {
            if RegQueryValueExW(self.0, &h, None, Some(&mut genre), None, Some(&mut n)) != ERROR_SUCCESS {
                return None;
            }
            let mut o = vec![0u8; n as usize + 4];
            n = o.len() as u32;
            if RegQueryValueExW(self.0, &h, None, Some(&mut genre), Some(o.as_mut_ptr()), Some(&mut n)) != ERROR_SUCCESS {
                return None;
            }
            o.truncate(n as usize);
            Some(Valeur { nom: nom.into(), genre: genre.0, octets: o })
        }
    }
    /// Avec ses « %variables% » remplacées, sans blancs autour. Vide si elle n'existe pas.
    pub fn texte(&self, nom: &str) -> String {
        self.valeur(nom).and_then(|v| v.texte()).map(|s| etendre(s.trim_matches(|c: char| c == '\0' || c.is_whitespace()))).unwrap_or_default()
    }
    pub fn nombre(&self, nom: &str) -> Option<u32> {
        self.valeur(nom)?.nombre()
    }
    /// Une clé juste dedans. `Ok(None)` : elle n'existe pas.
    pub(crate) fn dedans(&self, nom: &str) -> Result<Option<Cle>, String> {
        let mut k = HKEY::default();
        match unsafe { RegOpenKeyExW(self.0, &HSTRING::from(nom), None, KEY_READ | KEY_WOW64_64KEY, &mut k) } {
            ERROR_SUCCESS => Ok(Some(Cle(k))),
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            e => Err(dire(e.to_hresult().into())),
        }
    }
    /// Son propriétaire et ses droits, dans l'écriture de Windows (SDDL). Tous : Windows ne dit pas toujours lesquels viennent de la clé du dessus.
    pub(crate) fn droits(&self) -> Result<String, String> {
        unsafe {
            let mut n = 0u32;
            let _ = RegGetKeySecurity(self.0, QUI_ET_QUOI, None, &mut n);
            // Des mots de 8 octets : Windows veut un début bien rangé.
            let mut o = vec![0u64; n as usize / 8 + 1];
            let s = PSECURITY_DESCRIPTOR(o.as_mut_ptr() as _);
            RegGetKeySecurity(self.0, QUI_ET_QUOI, Some(s), &mut n).ok().map_err(dire)?;
            let mut p = PWSTR::null();
            ConvertSecurityDescriptorToStringSecurityDescriptorW(s, SDDL_REVISION_1, QUI_ET_QUOI, &mut p, None).map_err(dire)?;
            let r = p.to_string().map_err(|e| e.to_string());
            LocalFree(Some(HLOCAL(p.0 as _)));
            r
        }
    }
    /// Son dernier changement, en secondes depuis 1970.
    pub fn changee(&self) -> Option<i64> {
        self.changement().map(crate::dossiers::secondes)
    }
    /// Le même, dans le temps de Windows.
    pub(crate) fn changement(&self) -> Option<u64> {
        let mut f = FILETIME::default();
        (unsafe { RegQueryInfoKeyW(self.0, None, None, None, None, None, None, None, None, None, None, Some(&mut f)) } == ERROR_SUCCESS).then(|| ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64)
    }
}

/// Le propriétaire et les droits.
const QUI_ET_QUOI: OBJECT_SECURITY_INFORMATION = OBJECT_SECURITY_INFORMATION(OWNER_SECURITY_INFORMATION.0 | DACL_SECURITY_INFORMATION.0);
/// Le droit de rendre une chose à un autre compte (« SYSTEM » possède beaucoup de clés). Un administrateur l'a, mais éteint : allumé le temps d'une remise. Sans lui, Windows refuse, et c'est dit.
struct Rendre(Option<HANDLE>);
impl Rendre {
    fn regler(t: HANDLE, oui: bool) -> bool {
        unsafe {
            let mut p = TOKEN_PRIVILEGES { PrivilegeCount: 1, ..Default::default() };
            if LookupPrivilegeValueW(None, w!("SeRestorePrivilege"), &mut p.Privileges[0].Luid).is_err() {
                return false;
            }
            p.Privileges[0].Attributes = if oui { SE_PRIVILEGE_ENABLED } else { TOKEN_PRIVILEGES_ATTRIBUTES(0) };
            AdjustTokenPrivileges(t, false, Some(&p), 0, None, None).is_ok()
        }
    }
    fn neuf() -> Rendre {
        let mut t = HANDLE::default();
        if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY | TOKEN_ADJUST_PRIVILEGES, &mut t) }.is_err() {
            return Rendre(None);
        }
        Rendre::regler(t, true);
        Rendre(Some(t))
    }
}
impl Drop for Rendre {
    fn drop(&mut self) {
        if let Some(t) = self.0 {
            Rendre::regler(t, false);
            let _ = unsafe { CloseHandle(t) };
        }
    }
}
/// « HKLM » ou « HKCU », puis le reste.
pub fn couper(chemin: &str) -> Option<(&'static str, &str)> {
    let (r, reste) = chemin.split_once('\\')?;
    let r = match r.to_ascii_uppercase().as_str() {
        "HKLM" => "HKLM",
        "HKCU" => "HKCU",
        _ => return None,
    };
    Some((r, reste))
}
impl Registre {
    /// Un faux registre, rangé dans cette clé de HKCU.
    pub fn sous(base: &str) -> Registre {
        Registre { base: base.trim_matches('\\').into() }
    }
    pub fn vrai(&self) -> bool {
        self.base.is_empty()
    }
    fn reel(&self, chemin: &str) -> Option<(HKEY, String)> {
        let (r, reste) = couper(chemin)?;
        let reste = reste.trim_matches('\\');
        Some(if self.vrai() { (if r == "HKLM" { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER }, reste.into()) } else { (HKEY_CURRENT_USER, format!("{}\\{r}\\{reste}", self.base)) })
    }
    /// Le chemin tel que le registre de Windows le connaît : celui des fichiers .reg.
    fn complet(&self, chemin: &str) -> Option<String> {
        let (k, s) = self.reel(chemin)?;
        Some(format!("{}\\{s}", if k == HKEY_LOCAL_MACHINE { "HKEY_LOCAL_MACHINE" } else { "HKEY_CURRENT_USER" }))
    }
    pub fn ouvrir(&self, chemin: &str) -> Option<Cle> {
        self.ouvrir_avec(chemin, REG_OPEN_CREATE_OPTIONS(0)).ok()
    }
    /// `Ok(None)` : elle n'existe pas. Une clé que Windows ne laisse pas lire est une erreur, jamais une clé absente.
    pub fn essayer(&self, chemin: &str) -> Result<Option<Cle>, String> {
        match self.ouvrir_avec(chemin, REG_OPEN_CREATE_OPTIONS(0)) {
            Ok(k) => Ok(Some(k)),
            Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => Ok(None),
            Err(e) => Err(dire(e.to_hresult().into())),
        }
    }
    fn ouvrir_avec(&self, chemin: &str, options: REG_OPEN_CREATE_OPTIONS) -> Result<Cle, WIN32_ERROR> {
        let (r, s) = self.reel(chemin).ok_or(ERROR_INVALID_PARAMETER)?;
        let mut k = HKEY::default();
        match unsafe { RegOpenKeyExW(r, &HSTRING::from(s), Some(options.0), KEY_READ | KEY_WOW64_64KEY, &mut k) } {
            ERROR_SUCCESS => Ok(Cle(k)),
            e => Err(e),
        }
    }
    pub fn existe(&self, chemin: &str) -> bool {
        !matches!(self.ouvrir_avec(chemin, REG_OPEN_CREATE_OPTIONS(0)), Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND | ERROR_INVALID_PARAMETER))
    }
    pub fn cles(&self, chemin: &str) -> Vec<String> {
        self.ouvrir(chemin).and_then(|k| k.cles().ok()).unwrap_or_default()
    }
    /// Une clé peut n'être qu'un lien vers une autre : la supprimer viderait l'autre.
    pub fn est_lien(&self, chemin: &str) -> bool {
        self.ouvrir_avec(chemin, REG_OPTION_OPEN_LINK).is_ok_and(|k| k.valeur("SymbolicLinkValue").is_some_and(|v| v.genre == REG_LINK.0))
    }
    /// Toute la clé, ou une erreur : jamais une moitié. Un lien n'est pas suivi, c'est un refus.
    pub fn arbre(&self, chemin: &str) -> Result<Arbre, String> {
        fn un(r: &Registre, chemin: &str, reste: &mut usize) -> Result<Arbre, String> {
            *reste = reste.checked_sub(1).ok_or("trop de clés")?;
            if r.est_lien(chemin) {
                return Err("un lien vers une autre clé".into());
            }
            let k = r.ouvrir_avec(chemin, REG_OPEN_CREATE_OPTIONS(0)).map_err(|e| dire(e.to_hresult().into()))?;
            let cles = k.cles()?.iter().map(|c| un(r, &format!("{chemin}\\{c}"), reste)).collect::<Result<_, _>>()?;
            sauvable(chemin, k.valeurs()?).and_then(|valeurs| Ok(Arbre { chemin: r.complet(chemin).unwrap_or_default(), valeurs, cles, droits: k.droits()? }))
        }
        un(self, chemin, &mut { MAX_CLES })
    }
    /// Une seule valeur, avec la clé qui la contient.
    pub fn feuille(&self, chemin: &str, nom: &str) -> Result<Arbre, String> {
        let v = self.ouvrir(chemin).and_then(|k| k.valeur(nom)).ok_or("absente")?;
        sauvable(chemin, vec![v]).map(|valeurs| Arbre { chemin: self.complet(chemin).unwrap_or_default(), valeurs, cles: vec![], droits: String::new() })
    }
    /// La clé et tout ce qu'elle contient. Déjà partie : ce n'est pas une erreur.
    pub fn supprimer_cle(&self, chemin: &str) -> Result<(), String> {
        let (r, s) = self.reel(chemin).filter(|x| x.1.contains('\\')).ok_or("clé refusée")?;
        let (parent, nom) = s.rsplit_once('\\').ok_or("clé refusée")?;
        let mut k = HKEY::default();
        unsafe {
            match RegOpenKeyExW(r, &HSTRING::from(parent), None, KEY_READ | KEY_WRITE | DELETE_CLE | KEY_WOW64_64KEY, &mut k) {
                ERROR_SUCCESS => {}
                ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => return Ok(()),
                e => return Err(dire(e.to_hresult().into())),
            }
            let k = Cle(k);
            // Avec un nom, `RegDeleteTreeW` retire aussi la clé elle-même.
            match RegDeleteTreeW(k.0, &HSTRING::from(nom)) {
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
                e => Err(dire(e.to_hresult().into())),
            }
        }
    }
    pub fn supprimer_valeur(&self, chemin: &str, nom: &str) -> Result<(), String> {
        let (r, s) = self.reel(chemin).ok_or("clé refusée")?;
        match unsafe { RegDeleteKeyValueW(r, &HSTRING::from(s), &HSTRING::from(nom)) } {
            ERROR_SUCCESS | ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(()),
            e => Err(dire(e.to_hresult().into())),
        }
    }
    /// Un lien sur le chemin mènerait l'écriture ailleurs. « CurrentControlSet » en est un, de Windows.
    fn droit_chemin(&self, chemin: &str) -> Result<(HKEY, String), String> {
        let m: Vec<&str> = chemin.split('\\').collect();
        if (3..=m.len()).map(|n| m[..n].join("\\")).any(|c| !c.eq_ignore_ascii_case("HKLM\\SYSTEM\\CurrentControlSet") && self.est_lien(&c)) {
            return Err("un lien vers une autre clé".into());
        }
        self.reel(chemin).filter(|x| x.1.contains('\\')).ok_or("clé refusée".into())
    }
    /// Rend à une clé son propriétaire et ses droits, tels que `Cle::droits` les a donnés, et le vérifie. Elle seule : les clés dedans ont les leurs dans la sauvegarde.
    pub(crate) fn mettre_droits(&self, chemin: &str, droits: &str) -> Result<(), String> {
        let ceux = || self.essayer(chemin)?.ok_or("absente".to_string())?.droits();
        let avant = ceux()?;
        if avant == droits {
            return Ok(());
        }
        let (r, s) = self.droit_chemin(chemin)?;
        let _rendre = Rendre::neuf();
        // Le même propriétaire : pas besoin de demander à Windows de le changer.
        let qui = |d: &str| d.split("D:").next().map(String::from);
        let (quoi, plus) = if qui(&avant) == qui(droits) { (DACL_SECURITY_INFORMATION, 0) } else { (QUI_ET_QUOI, WRITE_OWNER_CLE) };
        unsafe {
            let mut d = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(droits), SDDL_REVISION_1, &mut d, None).map_err(dire)?;
            let fait = (|| {
                // Windows ne garde la marque « vient du dessus » (AI) que si on la demande aussi.
                let (mut controle, mut version) = (0u16, 0u32);
                GetSecurityDescriptorControl(d, &mut controle, &mut version)?;
                if controle & SE_DACL_AUTO_INHERITED.0 != 0 {
                    SetSecurityDescriptorControl(d, SE_DACL_AUTO_INHERIT_REQ, SE_DACL_AUTO_INHERIT_REQ)?;
                }
                let mut k = HKEY::default();
                RegOpenKeyExW(r, &HSTRING::from(s), None, REG_SAM_FLAGS(READ_CONTROL_CLE | WRITE_DAC_CLE | plus) | KEY_WOW64_64KEY, &mut k).ok()?;
                RegSetKeySecurity(Cle(k).0, quoi, d).ok()
            })();
            LocalFree(Some(HLOCAL(d.0)));
            fait.map_err(dire)?;
        }
        if ceux()? == droits { Ok(()) } else { Err("Windows en a mis d'autres".into()) }
    }
    /// Crée la clé s'il le faut, et y met ces valeurs. Pour remettre une sauvegarde : c'est `supprimer::remettre` qui décide de ce qui peut l'être.
    pub(crate) fn ecrire(&self, chemin: &str, valeurs: &[Valeur]) -> Result<(), String> {
        let (r, s) = self.droit_chemin(chemin)?;
        let mut k = HKEY::default();
        unsafe {
            RegCreateKeyExW(r, &HSTRING::from(s), None, None, REG_OPTION_NON_VOLATILE, KEY_WRITE | KEY_WOW64_64KEY, None, &mut k, None).ok().map_err(dire)?;
            let k = Cle(k);
            for v in valeurs {
                // Pour un texte sans zéro à la fin, Windows regarde après les octets donnés, et ajoute le zéro s'il en trouve un par hasard : on y met autre chose.
                let o = [v.octets.as_slice(), &[0xff; 4]].concat();
                RegSetValueExW(k.0, &HSTRING::from(&v.nom), None, REG_VALUE_TYPE(v.genre), Some(&o[..v.octets.len()])).ok().map_err(dire)?;
            }
        }
        Ok(())
    }
    /// Pour fabriquer un faux PC : jamais dans le vrai registre.
    pub fn ecrire_essai(&self, chemin: &str, nom: &str, genre: REG_VALUE_TYPE, octets: &[u8]) -> Result<(), String> {
        if self.vrai() {
            return Err("seulement dans un essai".into());
        }
        self.ecrire(chemin, &[Valeur { nom: nom.into(), genre: genre.0, octets: octets.into() }])
    }
    pub fn ecrire_texte_essai(&self, chemin: &str, nom: &str, s: &str) -> Result<(), String> {
        self.ecrire_essai(chemin, nom, REG_SZ, &s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect::<Vec<_>>())
    }
    pub fn ecrire_nombre_essai(&self, chemin: &str, nom: &str, n: u32) -> Result<(), String> {
        self.ecrire_essai(chemin, nom, REG_DWORD, &n.to_le_bytes())
    }
}
/// Le droit de supprimer une sous-clé (DELETE).
const DELETE_CLE: REG_SAM_FLAGS = REG_SAM_FLAGS(0x0001_0000);
const READ_CONTROL_CLE: u32 = 0x0002_0000;
const WRITE_DAC_CLE: u32 = 0x0004_0000;
const WRITE_OWNER_CLE: u32 = 0x0008_0000;

// ------------------------------------------------------- Les fichiers .reg ------

/// Un fichier .reg ne sait pas écrire un nom sur deux lignes : Windows l'oublierait, ou lirait la suite comme un ordre. Sans sauvegarde fidèle, on ne supprime pas.
fn sauvable(cle: &str, v: Vec<Valeur>) -> Result<Vec<Valeur>, String> {
    let bizarre = |s: &str| s.chars().any(|c| c.is_control() || c == '\u{fffd}');
    if bizarre(cle) || v.iter().any(|v| bizarre(&v.nom)) { Err("impossible à sauvegarder".into()) } else { Ok(v) }
}
fn guillemets(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}
fn ecrire_valeur(v: &Valeur, r: &mut String) {
    let nom = if v.nom.is_empty() { "@".into() } else { guillemets(&v.nom) };
    // Un texte ordinaire, écrit et terminé comme il faut : lisible. Tout le reste, octet par octet : rien ne se perd.
    if v.genre == REG_SZ.0 {
        if let Some(s) = v.texte().filter(|s| !s.chars().any(char::is_control) && s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).eq(v.octets.iter().copied())) {
            let _ = write!(r, "{nom}={}\r\n", guillemets(&s));
            return;
        }
    }
    if let (true, Some(n)) = (v.octets.len() == 4, v.nombre()) {
        let _ = write!(r, "{nom}=dword:{n:08x}\r\n");
        return;
    }
    let _ = if v.genre == REG_BINARY.0 { write!(r, "{nom}=hex:") } else { write!(r, "{nom}=hex({:x}):", v.genre) };
    for (i, o) in v.octets.iter().enumerate() {
        let _ = write!(r, "{o:02x}{}", if i + 1 == v.octets.len() { "" } else if i % 24 == 23 { ",\\\r\n  " } else { "," });
    }
    r.push_str("\r\n");
}
const ENTETE: &str = "Windows Registry Editor Version 5.00";
/// Une clé et ses valeurs, sans les clés dedans.
pub type Plate = (String, Vec<Valeur>);
/// Le texte d'un fichier .reg qui remet ces clés : l'éditeur du registre de Windows sait aussi le lire.
pub fn en_reg(v: &[Arbre]) -> String {
    let mut plates = vec![];
    v.iter().for_each(|a| a.parcourir(&mut |a| plates.push((a.chemin.clone(), a.valeurs.clone()))));
    en_reg_plat(&plates)
}
fn en_reg_plat(v: &[Plate]) -> String {
    let mut r = format!("{ENTETE}\r\n");
    for (chemin, valeurs) in v {
        let _ = write!(r, "\r\n[{chemin}]\r\n");
        valeurs.iter().for_each(|v| ecrire_valeur(v, &mut r));
    }
    r + "\r\n"
}
/// Comme l'éditeur du registre : en UTF-16.
pub fn octets_reg(texte: &str) -> Vec<u8> {
    [0xff, 0xfe].into_iter().chain(texte.encode_utf16().flat_map(u16::to_le_bytes)).collect()
}
pub fn lire_reg(o: &[u8]) -> Option<String> {
    let o = o.strip_prefix(&[0xff, 0xfe])?;
    String::from_utf16(&o.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect::<Vec<_>>()).ok().filter(|t| t.starts_with(ENTETE))
}
/// Relit un texte de `en_reg`, et lui seul : réécrit, il doit redonner exactement le même. Tout ce que nous n'écrivons jamais (un effacement, un retour à la ligne de travers, un espace avant un crochet) est refusé.
pub fn cles_reg(texte: &str) -> Option<Vec<Plate>> {
    let mut v: Vec<Plate> = vec![];
    let mut lignes = texte.split("\r\n");
    (lignes.next()? == ENTETE).then_some(())?;
    while let Some(l) = lignes.next() {
        if let Some(c) = l.strip_prefix('[') {
            v.push((c.strip_suffix(']').filter(|c| !c.starts_with('-'))?.into(), vec![]));
        } else if !l.is_empty() {
            let mut l = l.to_string();
            while let Some(debut) = l.strip_suffix(",\\") {
                l = format!("{debut},{}", lignes.next()?.trim_start());
            }
            v.last_mut()?.1.push(lire_valeur(&l)?);
        }
    }
    (en_reg_plat(&v) == texte).then_some(v)
}
fn lire_valeur(l: &str) -> Option<Valeur> {
    // Un texte entre guillemets, et ce qui le suit.
    fn texte(s: &str) -> Option<(String, &str)> {
        let (mut r, mut c) = (String::new(), s.strip_prefix('"')?.char_indices());
        loop {
            match c.next()? {
                (_, '\\') => r.push(c.next()?.1),
                (i, '"') => return Some((r, &s[i + 2..])),
                (_, x) => r.push(x),
            }
        }
    }
    let (nom, reste) = if let Some(r) = l.strip_prefix('@') { (String::new(), r) } else { texte(l)? };
    let reste = reste.strip_prefix('=')?;
    if reste.starts_with('"') {
        let (s, _) = texte(reste)?;
        return Some(Valeur { nom, genre: REG_SZ.0, octets: s.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() });
    }
    if let Some(n) = reste.strip_prefix("dword:") {
        return Some(Valeur { nom, genre: REG_DWORD.0, octets: u32::from_str_radix(n, 16).ok()?.to_le_bytes().into() });
    }
    let (genre, o) = reste.strip_prefix("hex")?.split_once(':')?;
    let genre = if genre.is_empty() { REG_BINARY.0 } else { u32::from_str_radix(genre.strip_prefix('(')?.strip_suffix(')')?, 16).ok()? };
    let octets = if o.is_empty() { vec![] } else { o.split(',').map(|x| u8::from_str_radix(x, 16).ok()).collect::<Option<_>>()? };
    Some(Valeur { nom, genre, octets })
}
impl Registre {
    /// « HKEY_LOCAL_MACHINE\SOFTWARE\... » → « HKLM\SOFTWARE\... ». `None` : pas dans ce registre.
    pub fn logique(&self, complet: &str) -> Option<String> {
        let (r, reste) = complet.split_once('\\')?;
        if self.vrai() {
            return Some(format!("{}\\{reste}", match r { "HKEY_LOCAL_MACHINE" => "HKLM", "HKEY_CURRENT_USER" => "HKCU", _ => return None }));
        }
        let debut = format!("{}\\", self.base);
        reste.get(..debut.len()).filter(|d| r == "HKEY_CURRENT_USER" && d.eq_ignore_ascii_case(&debut)).map(|_| reste[debut.len()..].to_string())
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    struct Fin(String);
    impl Drop for Fin {
        fn drop(&mut self) {
            crate::lieux::effacer_essai(&self.0);
        }
    }
    #[test]
    fn aller_et_retour() {
        let base = format!("Software\\OptiMonorEssai\\reg-{}", std::process::id());
        let _fin = Fin(base.clone());
        let r = Registre::sous(&base);
        let k = "HKLM\\SOFTWARE\\Éditeur\\Produit";
        r.ecrire_texte_essai(k, "", "par défaut").unwrap();
        r.ecrire_texte_essai(k, "Chemin \"x\"", "C:\\A b\\\"c\"").unwrap();
        r.ecrire_texte_essai(&format!("{k}\\Dedans"), "texte", "a\r\nb").unwrap();
        r.ecrire_nombre_essai(k, "n", 0xfffffffe).unwrap();
        r.ecrire_essai(k, "etendu", REG_EXPAND_SZ, &"%TEMP%\0".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()).unwrap();
        r.ecrire_essai(k, "liste", REG_MULTI_SZ, &"a\0b\0\0".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()).unwrap();
        r.ecrire_essai(k, "octets", REG_BINARY, &(0..100).collect::<Vec<u8>>()).unwrap();
        r.ecrire_essai(k, "sans fin", REG_SZ, &[65, 0, 66, 0]).unwrap();
        r.ecrire_essai(k, "vide", REG_NONE, &[]).unwrap();
        r.ecrire_essai(k, "grand", REG_QWORD, &(1u64 << 40).to_le_bytes()).unwrap();
        let avant = r.arbre(k).unwrap();
        assert_eq!((avant.valeurs.len(), avant.cles.len()), (9, 1));
        let texte = en_reg(std::slice::from_ref(&avant));
        let relues = cles_reg(&texte).unwrap();
        assert_eq!(relues.iter().map(|c| r.logique(&c.0).unwrap()).collect::<Vec<_>>(), [k.to_string(), format!("{k}\\Dedans")]);
        assert_eq!((&relues[0].1, &relues[1].1), (&avant.valeurs, &avant.cles[0].valeurs), "relu à l'octet près");
        let f = std::env::temp_dir().join(format!("OptiMonorEssai-{}.reg", std::process::id()));
        std::fs::write(&f, octets_reg(&texte)).unwrap();
        assert_eq!(lire_reg(&std::fs::read(&f).unwrap()).unwrap(), texte);
        r.supprimer_cle(k).unwrap();
        r.supprimer_cle(k).unwrap();
        assert!(!r.existe(k) && r.existe("HKLM\\SOFTWARE\\Éditeur"));
        relues.iter().for_each(|(c, v)| r.ecrire(&r.logique(c).unwrap(), v).unwrap());
        assert_eq!(r.arbre(k).unwrap(), avant, "remis à l'octet près");
        r.supprimer_valeur(k, "n").unwrap();
        r.supprimer_valeur(k, "n").unwrap();
        assert_eq!(r.arbre(k).unwrap().valeurs.len(), 8);
        assert!(r.supprimer_cle("HKCU").is_err() && r.supprimer_cle("HKLM").is_err());
        std::fs::remove_file(f).unwrap();
        assert!(r.essayer(k).unwrap().is_some() && r.essayer("HKLM\\SOFTWARE\\Absente").unwrap().is_none() && r.essayer("N'importe quoi").is_err());
        // Un nom sur deux lignes ferait lire la suite comme un ordre : pas de sauvegarde, donc pas de suppression.
        r.ecrire_texte_essai(k, "x\r\n[HKEY_CURRENT_USER\\y]", "").unwrap();
        assert!(r.arbre(k).is_err() && r.feuille(k, "x\r\n[HKEY_CURRENT_USER\\y]").is_err());
    }
    /// Une clé aux droits à elle : retrouvés tels quels, et ce qu'elle donne aux clés dedans aussi.
    #[test]
    fn droits_a_elle() {
        let base = format!("Software\\OptiMonorEssai\\droits-{}", std::process::id());
        let _fin = Fin(base.clone());
        let r = Registre::sous(&base);
        let (k, dedans, ordinaire) = ("HKLM\\SOFTWARE\\Truc", "HKLM\\SOFTWARE\\Truc\\Dedans", "HKLM\\SOFTWARE\\Autre");
        for c in [k, dedans, ordinaire] {
            r.ecrire_texte_essai(c, "a", "b").unwrap();
        }
        let droits = |c: &str| r.ouvrir(c).unwrap().droits().unwrap();
        let moi = format!("O:{}", crate::coffre::moi().unwrap());
        // Un droit en plus, une clé fermée à ce qui vient du dessus, une clé qui en marque une partie comme venant du dessus.
        for d in ["D:(A;CI;KA;;;OW)(A;CI;KR;;;WD)", "D:P(A;CI;KA;;;OW)(A;CI;KR;;;BU)", "D:AI(A;CI;KR;;;WD)(A;CIID;KA;;;OW)"] {
            let d = format!("{moi}{d}");
            r.mettre_droits(k, &d).unwrap();
            let avant = r.arbre(k).unwrap();
            assert_eq!(avant.droits, d);
            r.supprimer_cle(k).unwrap();
            r.ecrire(k, &avant.valeurs).unwrap();
            r.ecrire(dedans, &avant.cles[0].valeurs).unwrap();
            assert_ne!(r.arbre(k).unwrap(), avant, "refaite, elle a les droits de tout le monde");
            r.mettre_droits(k, &avant.droits).unwrap();
            r.mettre_droits(dedans, &avant.cles[0].droits).unwrap();
            assert_eq!(r.arbre(k).unwrap(), avant);
        }
        // À un autre compte : sans être administrateur, Windows refuse, et ça se dit.
        let a_lui = droits(ordinaire).replacen(&moi, "O:SY", 1);
        assert!(r.mettre_droits(ordinaire, &a_lui).is_err() || droits(ordinaire) == a_lui);
        assert!(r.mettre_droits(ordinaire, "n'importe quoi").is_err());
    }
    /// Ce que `reg.exe` lisait et que l'ancien contrôle ne voyait pas : une clé cachée derrière un retour chariot seul, ou derrière un espace.
    #[test]
    fn fichiers_reg_trafiques() {
        let bon = format!("{ENTETE}\r\n\r\n[HKEY_CURRENT_USER\\Software\\Truc]\r\n\"a\"=\"b\"\r\n\r\n");
        assert_eq!(cles_reg(&bon).unwrap().len(), 1);
        for ajout in [
            "\r[HKEY_LOCAL_MACHINE\\SOFTWARE\\Autre]\r\n", " [HKEY_LOCAL_MACHINE\\SOFTWARE\\Autre]\r\n", "\t[HKEY_LOCAL_MACHINE\\SOFTWARE\\Autre]\r\n", "\n[HKEY_LOCAL_MACHINE\\SOFTWARE\\Autre]\n", "[-HKEY_CURRENT_USER\\Software\\Truc]\r\n", "\"a\"=-\r\n", "\"c\"=\"d\" ; commentaire\r\n", "; commentaire\r\n", "\"n\"=dword:1\r\n", "\"n\"=hex:0\r\n", "\"n\"=hex:00,\\", "\"n",
            "[HKEY_CURRENT_USER\\Software\\Autre\r\n",
        ] {
            assert_eq!(cles_reg(&format!("{bon}{ajout}")), None, "{ajout:?}");
        }
        assert_eq!(cles_reg(&bon.replace("5.00", "4.00")), None);
    }
}
