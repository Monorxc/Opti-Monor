//! La liste de winget, lue directement : c'est une base SQLite que Microsoft range sur chaque PC. winget, lui, met une vingtaine de secondes à répondre.
//! Les logiciels installés sont reconnus avec ses règles (winget-cli, licence MIT) : le code d'installation d'abord, puis le nom et l'éditeur, nettoyés par le même moteur de Windows, `icu.dll`. `winsqlite3.dll` vient aussi de Windows : rien n'est ajouté à l'application.
use crate::pc;
use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, c_void, CString};
use std::path::{Path, PathBuf};
use windows::core::{s, w, PCSTR, PCWSTR};
use windows::Win32::Foundation::HMODULE;
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

pub const FAMILLE: &str = "Microsoft.Winget.Source_8wekyb3d8bbwe";

fn module(nom: PCWSTR) -> Option<HMODULE> {
    unsafe { LoadLibraryExW(nom, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.ok()
}
/// Une fonction de Windows, cherchée à l'usage : un Windows trop ancien ne l'a pas, et l'application s'ouvre quand même.
fn fonction<T: Copy>(m: HMODULE, nom: PCSTR) -> Option<T> {
    let f = unsafe { GetProcAddress(m, nom) }?;
    assert_eq!(size_of::<T>(), size_of_val(&f));
    Some(unsafe { std::mem::transmute_copy(&f) })
}

// ------------------------------------------------------------- La base ------

type Colonne = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
/// Une base SQLite, ouverte pour lire seulement.
pub struct Base {
    base: *mut c_void,
    preparer: unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut *mut c_void, *mut *const c_char) -> c_int,
    lier: unsafe extern "C" fn(*mut c_void, c_int, *const c_char, c_int, isize) -> c_int,
    avancer: unsafe extern "C" fn(*mut c_void) -> c_int,
    colonne: Colonne,
    combien: unsafe extern "C" fn(*mut c_void) -> c_int,
    finir: unsafe extern "C" fn(*mut c_void) -> c_int,
    fermer: unsafe extern "C" fn(*mut c_void) -> c_int,
}
impl Base {
    pub fn ouvrir(f: &Path) -> Option<Base> {
        let m = module(w!("winsqlite3.dll"))?;
        let ouvrir: unsafe extern "C" fn(*const c_char, *mut *mut c_void, c_int, *const c_char) -> c_int = fonction(m, s!("sqlite3_open_v2"))?;
        let mut b = Base {
            base: std::ptr::null_mut(),
            preparer: fonction(m, s!("sqlite3_prepare_v2"))?,
            lier: fonction(m, s!("sqlite3_bind_text"))?,
            avancer: fonction(m, s!("sqlite3_step"))?,
            colonne: fonction(m, s!("sqlite3_column_text"))?,
            combien: fonction(m, s!("sqlite3_column_count"))?,
            finir: fonction(m, s!("sqlite3_finalize"))?,
            fermer: fonction(m, s!("sqlite3_close_v2"))?,
        };
        // `immutable` : le dossier de Windows est protégé, SQLite ne doit rien y chercher d'autre.
        let mut adresse = String::from("file:///");
        for o in f.to_string_lossy().replace('\\', "/").bytes() {
            if o.is_ascii_alphanumeric() || b"/:._-".contains(&o) { adresse.push(o as char) } else { adresse += &format!("%{o:02X}") }
        }
        let adresse = CString::new(adresse + "?immutable=1").ok()?;
        // Lecture seule (1), adresse (0x40).
        (unsafe { ouvrir(adresse.as_ptr(), &mut b.base, 0x41, std::ptr::null()) } == 0).then_some(b)
    }
    /// Les lignes trouvées, en textes. `None` : la question ne va pas avec cette base.
    pub fn demander(&self, question: &str, valeurs: &[&str]) -> Option<Vec<Vec<String>>> {
        let q = CString::new(question).ok()?;
        let mut r = std::ptr::null_mut();
        unsafe {
            if (self.preparer)(self.base, q.as_ptr(), -1, &mut r, std::ptr::null_mut()) != 0 {
                return None;
            }
            for (i, v) in valeurs.iter().enumerate() {
                // -1 : SQLite garde sa propre copie.
                (self.lier)(r, i as c_int + 1, v.as_ptr() as _, v.len() as c_int, -1);
            }
            let mut lignes = vec![];
            let fin = loop {
                let e = (self.avancer)(r);
                if e != 100 {
                    break e;
                }
                lignes.push((0..(self.combien)(r)).map(|i| {
                    let t = (self.colonne)(r, i);
                    if t.is_null() { String::new() } else { std::ffi::CStr::from_ptr(t).to_string_lossy().into_owned() }
                }).collect());
            };
            (self.finir)(r);
            (fin == 101).then_some(lignes)
        }
    }
}
impl Drop for Base {
    fn drop(&mut self) {
        unsafe { (self.fermer)(self.base) };
    }
}

// --------------------------------------------------- Les noms, nettoyés ------

/// Le moteur de recherche de mots de Windows.
#[derive(Clone, Copy)]
struct Icu {
    ouvrir: unsafe extern "C" fn(*const u16, i32, u32, *mut c_void, *mut i32) -> *mut c_void,
    texte: unsafe extern "C" fn(*mut c_void, *const u16, i32, *mut i32),
    suivant: unsafe extern "C" fn(*mut c_void, *mut i32) -> i8,
    debut: unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> i32,
    fin: unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> i32,
    fermer: unsafe extern "C" fn(*mut c_void),
}
struct Motif(*mut c_void, Icu);
impl Drop for Motif {
    fn drop(&mut self) {
        unsafe { (self.1.fermer)(self.0) };
    }
}
impl Motif {
    /// Où il se trouve : le début et la fin de chaque passage, et ceux de son premier groupe.
    fn places(&self, s: &[u16]) -> Vec<[usize; 4]> {
        let (mut v, mut e) = (vec![], 0);
        unsafe {
            (self.1.texte)(self.0, s.as_ptr(), s.len() as i32, &mut e);
            while e <= 0 && (self.1.suivant)(self.0, &mut e) != 0 {
                let (a, b) = ((self.1.debut)(self.0, 0, &mut e), (self.1.fin)(self.0, 0, &mut e));
                let mut g = 0;
                let (c, d) = ((self.1.debut)(self.0, 1, &mut g), (self.1.fin)(self.0, 1, &mut g));
                v.push([a.max(0) as usize, b.max(0) as usize, if g > 0 { 0 } else { c.max(0) as usize }, if g > 0 { 0 } else { d.max(0) as usize }]);
            }
        }
        v
    }
    /// Retire chaque passage ; `garder` laisse son premier groupe. Vrai si quelque chose est parti.
    fn retirer(&self, s: &mut Vec<u16>, garder: bool) -> bool {
        let places = self.places(s);
        let (mut r, mut i) = (Vec::with_capacity(s.len()), 0);
        for [a, b, c, d] in places {
            r.extend_from_slice(&s[i..a]);
            if garder {
                r.extend_from_slice(&s[c..d]);
            }
            i = b;
        }
        r.extend_from_slice(&s[i..]);
        let change = r != *s;
        *s = r;
        change
    }
    fn couper<'a>(&self, s: &'a [u16]) -> Vec<&'a [u16]> {
        let (mut v, mut i) = (vec![], 0);
        for [a, b, ..] in self.places(s) {
            v.push(&s[i..a]);
            i = b;
        }
        v.push(&s[i..]);
        v
    }
}

const LANGUES: &str = "af-za am-et ar-ae ar-bh ar-dz ar-eg ar-iq ar-jo ar-kw ar-lb ar-ly ar-ma arn-cl ar-om ar-qa ar-sa ar-sy ar-tn ar-ye as-in ba-ru be-by bg-bg bn-bd bn-in bo-cn br-fr ca-es ca-es-valencia co-fr cs-cz cy-gb da-dk de-at de-ch de-de de-li de-lu dsb-de dv-mv el-gr en-au en-bz en-ca en-gb en-ie en-in en-jm en-my en-nz en-ph en-sg en-tt en-us en-za en-zw es-ar es-bo es-cl es-co es-cr es-do es-ec es-es es-gt es-hn es-mx es-ni es-pa es-pe es-pr es-py es-sv es-us es-uy es-ve et-ee eu-es fa-ir fi-fi fil-ph fo-fo fr-be fr-ca fr-ch fr-fr fr-lu fr-mc fy-nl ga-ie gd-db gl-es gsw-fr gu-in he-il hi-in hr-ba hr-hr hsb-de hu-hu hy-am id-id ig-ng ii-cn is-is it-ch it-it ja-jp ka-ge kk-kz kl-gl km-kh kn-in kok-in ko-kr ky-kg lb-lu lo-la lt-lt lv-lv mi-nz mk-mk ml-in mn-mn moh-ca mr-in ms-bn ms-my mt-mt nb-no ne-np nl-be nl-nl nn-no nso-za oc-fr or-in pa-in pl-pl prs-af ps-af pt-br pt-pt qut-gt quz-bo quz-ec quz-pe rm-ch ro-ro ru-ru rw-rw sah-ru sa-in se-fi se-no se-se si-lk sk-sk sl-si sma-no sma-se smj-no smj-se smn-fi sms-fi sq-al sv-fi sv-se sw-ke syr-sy ta-in te-in th-th tk-tm tn-za tr-tr tt-ru ug-cn uk-ua ur-pk vi-vn wo-sn xh-za yo-ng zh-cn zh-hk zh-mo zh-sg zh-tw zu-za az-cyrl-az az-latn-az bs-cyrl-ba bs-latn-ba ha-latn-ng iu-cans-ca iu-latn-ca mn-mong-cn sr-cyrl-ba sr-cyrl-cs sr-cyrl-me sr-cyrl-rs sr-latn-ba sr-latn-cs sr-latn-me sr-latn-rs tg-cyrl-tj tzm-latn-dz uz-cyrl-uz uz-latn-uz";
const SOCIETES: &str = "ab ad ag aps as asa bv co cv doo ev ges gesmbh gmbh inc kg ks ps llc lp ltd ltda mbh nv plc sl pty pvt sa sarl sc sca sp spa srl sro company corp corporation holding holdings incorporated limited subsidiary";
/// Les motifs de winget, tels quels (NameNormalization.cpp).
const VERSIONS: [&str; 2] = [
    r"((?<!\p{L})(?:V|VER|VERSI(?:O|Ó)N|VERSÃO|VERSIE|WERSJA|BUILD|RELEASE|RC|SP)\P{L}?)?\p{Nd}+([\p{Po}\p{Pd}\p{Pc}]\p{Nd}?(RC|B|A|R|SP|K)?\p{Nd}+)+([\p{Po}\p{Pd}\p{Pc}]?[\p{L}\p{Nd}]+)*",
    r"(FOR\s)?(?<!\p{L})(?:P|V|R|VER|VERSI(?:O|Ó)N|VERSÃO|VERSIE|WERSJA|BUILD|RELEASE|RC|SP)(?:\P{L}|\P{L}\p{L})?(\p{Nd}|\.\p{Nd})+(?:RC|B|A|R|V|SP)?\p{Nd}?",
];
pub struct Noms {
    architectures: Vec<Motif>,
    langue: Motif,
    sap: Motif,
    correctif: Motif,
    programme: Vec<Motif>,
    editeur: Vec<Motif>,
    entre_mots: Motif,
    entre_mots_editeur: Motif,
    reste: Motif,
}
impl Noms {
    pub fn nouveau() -> Option<Noms> {
        let m = module(w!("icu.dll"))?;
        let icu = Icu {
            ouvrir: fonction(m, s!("uregex_open"))?,
            texte: fonction(m, s!("uregex_setText"))?,
            suivant: fonction(m, s!("uregex_findNext"))?,
            debut: fonction(m, s!("uregex_start"))?,
            fin: fonction(m, s!("uregex_end"))?,
            fermer: fonction(m, s!("uregex_close"))?,
        };
        let un = |motif: &str| {
            let (u, mut e): (Vec<u16>, i32) = (motif.encode_utf16().collect(), 0);
            // 2 : sans tenir compte des majuscules.
            let r = unsafe { (icu.ouvrir)(u.as_ptr(), u.len() as i32, 2, std::ptr::null_mut(), &mut e) };
            if e > 0 || r.is_null() { None } else { Some(Motif(r, icu)) }
        };
        let tous = |v: &[&str]| v.iter().map(|x| un(x)).collect::<Option<Vec<_>>>();
        const NON: &str = r"[^\p{L}\p{Nd}]";
        let bits = |b: &str| format!(r"(?<=^|{NON})({b}[\p{{Pd}}\p{{Pc}}\p{{Z}}]?BIT)S?(?:\sEDITION)?");
        let puce = |p: &str| format!(r"(?<=^|{NON})({p})(?=\P{{Nd}}|$)(?:\sEDITION)?");
        let architectures = [bits(r"(64[\\\/]32|32[\\\/]64)"), puce(r"X64|AMD64|X86([\p{Pd}\p{Pc}]64)"), bits("64"), puce("X32|X86"), bits("32"), puce("ARM64|AARCH64"), puce("ARM32")];
        let programme = [
            r"(?<=^ROBLOX\s(PLAYER|STUDIO))(\sFOR\s.*)",
            r"(?<=^BOMGAR\s(JUMP CLIENT|(ACCESS|REPRESENTATIVE) CONSOLE|BUTTON)|^EMBEDDED CALLBACK)(\s.*)",
            r"^\(.*?\)",
            r#"(\(\s*\)|\[\s*\]|"\s*")"#,
            r"\(CHANGE #\d{1,2} TO [CDEF]:\\(.+?\\)*[^\s]*\\?\)",
            r"\([CDEF]:\\(.+?\\)*[^\s]*\\?\)",
            r#""[CDEF]:\\(.+?\\)*[^\s]*\\?""#,
            r"((INSTALLED\sAT|IN)\s)?[CDEF]:\\(.+?\\)*[^\s]*\\?",
            r"(?<!\p{L})(?:(?:V|VER|VERSI(?:O|Ó)N|VERSÃO|VERSIE|WERSJA|BUILD|RELEASE|RC|SP)\P{L})?\p{Lu}\p{Nd}+(?:[\p{Po}\p{Pd}\p{Pc}]\p{Nd}+)+",
            VERSIONS[0], VERSIONS[1],
            r"\sEN\s*$",
            r"\([^\(\)]*\)|\[[^\[\]]*\]",
            r#"(?:\p{Ps}.*\p{Pe}|".*")"#,
            r"(?<!\p{L})(?:http[s]?|ftp):\/\/",
            r"^[^\p{L}\p{Nd}]+",
            r"[^\p{L}\p{Nd}]+$",
        ];
        let editeur = [
            VERSIONS[0], VERSIONS[1],
            r"\([^\(\)]*\)|\[[^\[\]]*\]",
            r#"(?:\p{Ps}.*\p{Pe}|".*")"#,
            r"(?<!\p{L})(?:http[s]?|ftp):\/\/",
            r"(?<=^|\s)[^\p{L}]+(?=\s|$)",
            r"\P{L}+$",
            r"(?:(?<=^\p{L})|(?<=\P{L}\p{L}))(\.|\/)(?=\p{L}(?:\P{L}|$))",
        ];
        Some(Noms {
            architectures: architectures.iter().map(|x| un(x)).collect::<Option<Vec<_>>>()?,
            langue: un(r"(?<![A-Z])((?:\p{Lu}{2,3}(-(CANS|CYRL|LATN|MONG))?-\p{Lu}{2})(?![A-Z])(?:-VALENCIA)?)")?,
            sap: un(r"^(?:[\p{Lu}\p{Nd}]+[\._])+[\p{Lu}\p{Nd}]+(?:-(?:\p{Nd}+\.)+\p{Nd}+)(?:-(?:\p{Lu}{2}(?:_\p{Lu}{2})?|CORE))(?:-(?:\p{Lu}{2}|\p{Nd}{2}))$")?,
            correctif: un(r"\((KB\d+)\)")?,
            programme: tous(&programme)?,
            editeur: tous(&editeur)?,
            entre_mots: un(r"[^\p{L}\p{Nd}\+\&]")?,
            entre_mots_editeur: un(NON)?,
            reste: un(NON)?,
        })
    }
    fn prets(s: &str) -> Vec<u16> {
        use windows::Win32::Globalization::{NormalizationKC, NormalizeString};
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut v = vec![0u16; u.len() * 4 + 16];
        let n = if u.is_empty() { 0 } else { unsafe { NormalizeString(NormalizationKC, &u, Some(&mut v)) } };
        v.truncate(n.max(0) as usize);
        let s = String::from_utf16_lossy(if v.is_empty() { &u } else { &v });
        let mut s = s.trim();
        if let Some((i, _)) = s.match_indices("@@").find(|x| x.0 >= 3) {
            s = &s[..i];
        }
        while let Some(x) = [('"', '"'), ('(', ')')].iter().find_map(|(a, b)| s.strip_prefix(*a)?.strip_suffix(*b)) {
            s = x;
        }
        s.encode_utf16().collect()
    }
    fn mots(coupe: &Motif, s: &[u16], arret: bool) -> Vec<u16> {
        let mut v: Vec<&[u16]> = vec![];
        for x in coupe.couper(s) {
            let mot = String::from_utf16_lossy(x).to_lowercase();
            if mot.trim().is_empty() {
                continue;
            }
            // Le premier mot reste toujours, même « Company ».
            if !v.is_empty() && SOCIETES.split(' ').any(|c| c == mot) {
                if arret { break } else { continue }
            }
            v.push(x);
        }
        v.concat()
    }
    fn fini(&self, mut s: Vec<u16>) -> String {
        self.reste.retirer(&mut s, false);
        String::from_utf16_lossy(&s).to_lowercase()
    }
    /// « 7-Zip 26.02 (x64) » → « 7zip ».
    pub fn programme(&self, nom: &str) -> String {
        let mut s = Self::prets(nom);
        if !self.sap.places(&s).is_empty() {
            return String::from_utf16_lossy(&s).to_lowercase();
        }
        // La première trouvée suffit, sauf les écritures d'une même puce.
        let [deux, x64, b64, x32, b32, arm64, arm] = &self.architectures[..] else { return String::new() };
        let _ = deux.retirer(&mut s, false) || x64.retirer(&mut s, false) || b64.retirer(&mut s, false) || x32.retirer(&mut s, false) || b32.retirer(&mut s, false) || arm64.retirer(&mut s, false) || arm.retirer(&mut s, false);
        for [a, b, ..] in self.langue.places(&s).into_iter().rev() {
            if LANGUES.split(' ').any(|l| l == String::from_utf16_lossy(&s[a..b]).to_lowercase()) {
                s.drain(a..b);
            }
        }
        self.correctif.retirer(&mut s, true);
        while self.programme.iter().fold(false, |r, m| m.retirer(&mut s, false) || r) {}
        self.fini(Self::mots(&self.entre_mots, &s, false))
    }
    /// « Igor Pavlov, Inc. » → « igorpavlov ».
    pub fn editeur(&self, nom: &str) -> String {
        let mut s = Self::prets(nom);
        while self.editeur.iter().fold(false, |r, m| m.retirer(&mut s, false) || r) {}
        self.fini(Self::mots(&self.entre_mots_editeur, &s, true))
    }
}

// ------------------------------------------------------- Les versions ------

/// Comme winget : morceau par morceau, le nombre d'abord, puis ce qui le suit. « 1.0-rc » est avant « 1.0 ».
pub fn comparer(a: &str, b: &str) -> Ordering {
    fn morceaux(v: &str) -> Vec<(u64, String)> {
        let v = v.trim();
        let v = match (v.find(|c: char| c.is_ascii_digit()), v.find(['.', '-'])) {
            (Some(n), p) if p.is_none_or(|p| n < p) => &v[n..],
            _ => v,
        };
        let mut r: Vec<(u64, String)> = v.split(['.']).map(|m| {
            let m = m.trim();
            let n = m.find(|c: char| !c.is_ascii_digit()).unwrap_or(m.len());
            m[..n].parse().map_or_else(|_| (0, m.to_lowercase()), |x| (x, m[n..].to_lowercase()))
        }).collect();
        while r.last().is_some_and(|x| x.0 == 0 && x.1.is_empty()) {
            r.pop();
        }
        r
    }
    let (a, b) = (morceaux(a), morceaux(b));
    let rien = (0, String::new());
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (a.get(i).unwrap_or(&rien), b.get(i).unwrap_or(&rien));
        let o = x.0.cmp(&y.0).then_with(|| match (x.1.is_empty(), y.1.is_empty()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Greater,
            (false, true) => Ordering::Less,
            _ => x.1.cmp(&y.1),
        });
        if o != Ordering::Equal {
            return o;
        }
    }
    Ordering::Equal
}

// ---------------------------------------------- Ce qui est sur le PC ------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Present {
    pub nom: String,
    pub editeur: String,
    pub version: String,
    /// Le nom de sa clé dans « Applications installées ».
    pub code: String,
    /// Le code commun à toutes les versions d'un paquet MSI.
    pub commun: String,
    /// La famille d'une application du Store.
    pub famille: String,
    /// winget l'a installé lui-même : il a écrit son identifiant.
    pub id: String,
}
/// Les codes des paquets MSI sont écrits à l'envers dans le registre : `{B3A8…}` ↔ `8A3B…`.
fn remettre(s: &str) -> Option<String> {
    let c: Vec<char> = s.chars().collect();
    if c.len() != 32 || !c.iter().all(|x| x.is_ascii_hexdigit()) {
        return None;
    }
    let env = |a: usize, b: usize| c[a..b].iter().rev().collect::<String>();
    let paires = |a: usize, b: usize| c[a..b].chunks(2).map(|p| format!("{}{}", p[1], p[0])).collect::<String>();
    Some(format!("{{{}-{}-{}-{}-{}}}", env(0, 8), env(8, 12), env(12, 16), paires(16, 20), paires(20, 32)))
}
pub fn presents() -> Vec<Present> {
    const DESINSTALLER: [&str; 3] = [r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall", r"HKLM:\SOFTWARE\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall", r"HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall"];
    const COMMUNS: &str = r"HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Installer\UpgradeCodes";
    let mut communs = BTreeMap::new();
    for c in pc::cles(COMMUNS) {
        let Some(commun) = remettre(&c) else { continue };
        for p in pc::noms(&format!("{COMMUNS}\\{c}")).iter().filter_map(|p| remettre(p)) {
            communs.insert(p, commun.clone());
        }
    }
    let mut v = vec![];
    for racine in DESINSTALLER {
        for code in pc::cles(racine) {
            let k = format!("{racine}\\{code}");
            // winget ne lit que les noms écrits en texte simple. Un logiciel qu'il ne voit pas, il ne saurait pas le mettre à jour.
            let Some(pc::Reg::Texte(nom)) = pc::lire(&k, "DisplayName") else { continue };
            if nom.is_empty() || pc::lire_nombre(&k, "SystemComponent").is_some_and(|x| x != 0) {
                continue;
            }
            let nombre = |n: &str| pc::lire_nombre(&k, n).unwrap_or(0);
            let mut version = pc::lire_texte(&k, "DisplayVersion");
            for (a, b) in [("VersionMajor", "VersionMinor"), ("MajorVersion", "MinorVersion")] {
                if version.is_empty() && (nombre(a) != 0 || nombre(b) != 0) {
                    version = format!("{}.{}", nombre(a), nombre(b));
                }
            }
            let brute = nombre("Version");
            if version.is_empty() && brute != 0 {
                version = format!("{}.{}.{}", brute >> 24 & 0xFF, brute >> 16 & 0xFF, brute & 0xFFFF);
            }
            let commun = if nombre("WindowsInstaller") != 0 { communs.get(&code.to_uppercase()).cloned().unwrap_or_default() } else { String::new() };
            v.push(Present { nom, editeur: pc::lire_texte(&k, "Publisher"), version, code, commun, famille: String::new(), id: pc::lire_texte(&k, "WinGetPackageIdentifier") });
        }
    }
    // Les applications du Store, une par famille : « Nom_1.2.3.4_x64__8wekyb3d8bbwe ».
    const PAQUETS: &str = r"HKCU:\Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
    for complet in pc::cles(PAQUETS) {
        let m: Vec<&str> = complet.split('_').collect();
        if let (Some(nom), Some(version), Some(fin), 5) = (m.first(), m.get(1), m.last(), m.len()) {
            v.push(Present { nom: nom.to_string(), version: version.to_string(), famille: format!("{nom}_{fin}"), ..Default::default() });
        }
    }
    v
}

// ---------------------------------------------------- Le rapprochement ------

/// La version installée, comparable à celle de la liste : « 8.0.12.24603 » s'arrête comme « 8.0.34 ». Un autre genre de numéro ne dirait rien : « avant 10.0.405 ».
fn a_dire(ici: &str, minimum: &str, derniere: &str) -> String {
    if minimum.strip_prefix(derniere).is_some_and(|r| r.starts_with('.')) {
        ici.split('.').take(derniere.split('.').count()).collect::<Vec<_>>().join(".")
    } else {
        format!("avant {derniere}")
    }
}
/// Un logiciel plus ancien que dans la liste.
#[derive(Clone, Debug, PartialEq)]
pub struct Retard {
    pub id: String,
    pub nom: String,
    pub version: String,
    pub derniere: String,
}
pub struct Liste {
    base: Base,
    noms: Noms,
}
impl Liste {
    pub fn ouvrir(f: &Path) -> Option<Liste> {
        let l = Liste { base: Base::ouvrir(f)?, noms: Noms::nouveau()? };
        // Une base d'une autre forme n'est pas devinée : winget répondra.
        let v = l.base.demander("select value from metadata where name = 'majorVersion'", &[])?;
        (v.first()?.first()? == "2").then_some(l)
    }
    /// La dernière version de ce logiciel.
    pub fn derniere(&self, id: &str) -> Option<String> {
        self.base.demander("select latest_version from packages where id = ?1 collate nocase", &[id])?.into_iter().next()?.into_iter().next()
    }
    /// Son numéro dans la liste. Plusieurs réponses : seulement si un code d'installation les départage.
    fn trouver(&self, p: &Present) -> Option<String> {
        let un = |question: &str, valeurs: &[&str]| self.base.demander(question, valeurs).unwrap_or_default().into_iter().filter_map(|l| l.into_iter().next()).collect::<Vec<_>>();
        if !p.id.is_empty() {
            return un("select rowid from packages where id = ?1 collate nocase", &[&p.id]).pop();
        }
        if !p.famille.is_empty() {
            return un("select package from pfns2 where pfn = ?1", &[&p.famille.to_lowercase()]).pop();
        }
        let mut surs = un("select package from productcodes2 where productcode = ?1", &[&p.code.to_lowercase()]);
        if !p.commun.is_empty() {
            surs.extend(un("select package from upgradecodes2 where upgradecode = ?1", &[&p.commun.to_lowercase()]));
        }
        surs.sort();
        surs.dedup();
        let (nom, editeur) = (self.noms.programme(&p.nom), self.noms.editeur(&p.editeur));
        let mut tous = if nom.is_empty() || editeur.is_empty() { vec![] } else { un("select n.package from norm_names2 n join norm_publishers2 e on e.package = n.package where n.norm_name = ?1 and e.norm_publisher = ?2", &[&nom, &editeur]) };
        tous.extend(surs.iter().cloned());
        tous.sort();
        tous.dedup();
        if tous.len() == 1 { tous.pop() } else if surs.len() == 1 { surs.pop() } else { None }
    }
    pub fn en_retard(&self, presents: &[Present]) -> Vec<Retard> {
        // Le même logiciel installé deux fois : la plus récente compte.
        let mut par_paquet: BTreeMap<String, &Present> = BTreeMap::new();
        for p in presents.iter().filter(|p| !p.version.is_empty()) {
            let Some(n) = self.trouver(p) else { continue };
            let x = par_paquet.entry(n).or_insert(p);
            if comparer(&p.version, &x.version) == Ordering::Greater {
                *x = p;
            }
        }
        let mut v = vec![];
        for (n, p) in par_paquet {
            let Some(l) = self.base.demander("select id, latest_version, arp_min_version from packages where rowid = ?1", &[&n]).and_then(|l| l.into_iter().next()) else { continue };
            let [id, derniere, minimum] = &l[..] else { continue };
            // Certains éditeurs écrivent dans Windows un autre numéro que celui de leur logiciel : la liste dit alors lequel attendre.
            let autre = !minimum.is_empty() && minimum != derniere;
            if comparer(&p.version, if autre { minimum } else { derniere }) == Ordering::Less {
                v.push(Retard { id: id.clone(), nom: p.nom.clone(), version: if autre { a_dire(&p.version, minimum, derniere) } else { p.version.clone() }, derniere: derniere.clone() });
            }
        }
        v.sort_by_key(|x| x.nom.to_lowercase());
        v
    }
}
/// Où Windows range la liste.
pub fn fichier() -> Option<PathBuf> {
    use windows::core::{HSTRING, PWSTR};
    use windows::Win32::Storage::Packaging::Appx::GetPackagePathByFullName;
    let nom = HSTRING::from(crate::spotify::paquets(FAMILLE).pop()?);
    let (mut v, mut n) = (vec![0u16; 1024], 1024);
    unsafe { GetPackagePathByFullName(&nom, &mut n, Some(PWSTR(v.as_mut_ptr()))) }.ok().ok()?;
    let f = Path::new(&pc::u16z(&v)).join("Public\\index.db");
    f.is_file().then_some(f)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn versions() {
        let c = |a, b| comparer(a, b);
        assert_eq!((c("26.02", "26.06"), c("1.0", "1.0.0"), c("v2.1", "2.1"), c("9.10", "9.9")), (Ordering::Less, Ordering::Equal, Ordering::Equal, Ordering::Greater));
        assert_eq!((c("1.0-rc1", "1.0"), c("3.7.22-ow", "3.7.28"), c("2026.01.29-a86", "2026.12.16-87a")), (Ordering::Less, Ordering::Less, Ordering::Less));
    }
    #[test]
    fn versions_dites() {
        assert_eq!([a_dire("8.0.12.24603", "8.0.34.26523", "8.0.34"), a_dire("10.4.426.53019", "10.4.526.57119", "10.0.405"), a_dire("172.1.13247", "175.4.13459", "175.4.0.13459")], ["8.0.12", "avant 10.0.405", "avant 175.4.0.13459"]);
    }
    #[test]
    fn codes() {
        assert_eq!(remettre("8A3B2C1D5E4F6A7B8C9D0E1F2A3B4C5D"), Some("{D1C2B3A8-F4E5-B7A6-C8D9-E0F1A2B3C4D5}".into()));
        assert_eq!(remettre("trop court"), None);
    }
    #[test]
    fn noms_nettoyes() {
        let Some(n) = Noms::nouveau() else { return };
        let p = |s: &str| n.programme(s);
        assert_eq!([p("7-Zip 26.02 (x64)"), p("HWiNFO® 64"), p("WinRAR 7.22 (64-bit)"), p("Microsoft Visual Studio Code (User)"), p("Notepad++ (64-bit x64)"), p("Mozilla Firefox (x64 fr-FR)")], ["7zip", "hwinfo64", "winrar", "microsoftvisualstudiocode", "notepad", "mozillafirefox"]);
        assert_eq!([n.editeur("Igor Pavlov"), n.editeur("Discord Inc."), n.editeur("Logitech, Inc."), n.editeur("win.rar GmbH")], ["igorpavlov", "discord", "logitech", "winrar"]);
    }
    /// À côté de winget, sur ce PC. `OPTI_VERITE` : ce qu'a répondu `winget upgrade`.
    #[test]
    #[ignore = "lit ce PC"]
    fn comme_winget() {
        let t = std::time::Instant::now();
        let f = fichier().unwrap();
        let l = Liste::ouvrir(&f).unwrap();
        let v = l.en_retard(&presents());
        println!("{} en {:.0} ms", v.len(), t.elapsed().as_secs_f64() * 1000.0);
        let vrai = crate::winget::tableau(&std::fs::read_to_string(std::env::var("OPTI_VERITE").unwrap()).unwrap());
        let dit = |x: &serde_json::Value, k: &str| x[k].as_str().unwrap_or_default().to_string();
        let mut pareils = 0;
        for x in &vrai {
            match v.iter().find(|y| y.id == dit(x, "Id")) {
                // Windows garde un autre numéro que celui de l'éditeur : winget va le chercher sur Internet, ici c'est « avant ».
                Some(y) if y.derniere == dit(x, "Derniere") && (y.version == dit(x, "Version") || y.version == format!("avant {}", y.derniere)) => pareils += 1,
                Some(y) => println!("autre  {} : winget {} -> {}, ici {} -> {}", y.id, dit(x, "Version"), dit(x, "Derniere"), y.version, y.derniere),
                None => println!("manque {} ({}) {}", dit(x, "Id"), dit(x, "Nom"), dit(x, "Version")),
            }
        }
        v.iter().filter(|y| !vrai.iter().any(|x| dit(x, "Id") == y.id)).for_each(|y| println!("en trop {y:?}"));
        println!("pareils : {pareils} sur {}", vrai.len());
        assert_eq!((pareils, v.len()), (vrai.len(), vrai.len()));
    }
}
