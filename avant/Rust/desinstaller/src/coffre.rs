//! Les sauvegardes de ce qui touche tout le PC : les services, les tâches, le registre de la machine.
//!
//! « Remettre » les écrit avec les droits d'un administrateur. Rangées dans le dossier du compte, n'importe quel programme de ce compte pourrait y glisser un service à lui et attendre. Elles vont donc dans ProgramData, dans un dossier où seuls les administrateurs et Windows écrivent.
//! Ce dossier naît avec ses droits. S'il est déjà là sans être exactement à nous, quelqu'un l'a préparé : on ne s'en sert jamais. Un autre est créé, sous un nom que personne ne peut deviner, et ce nom est noté dans HKLM, où il faut être administrateur pour écrire.
use crate::dossiers::{DOSSIER, LIEN};
use crate::lieux::minuscules;
use crate::registre::Valeur;
use crate::supprimer::noms;
use crate::{dire, Lieux};
use std::ffi::c_void;
use std::fs::File;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::os::windows::io::AsRawHandle;
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{CloseHandle, LocalFree, HANDLE, HLOCAL};
use windows::Win32::Security::Authorization::*;
use windows::Win32::Security::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
use windows::Win32::System::Registry::REG_SZ;
use windows_core::{GUID, HSTRING, PWSTR};

const SYSTEME: &str = "S-1-5-18";
const ADMINISTRATEURS: &str = "S-1-5-32-544";
/// Tout ce qui permet de changer un dossier, son contenu ou ses droits.
const ECRIRE: u32 = FILE_WRITE_DATA.0 | FILE_APPEND_DATA.0 | FILE_WRITE_EA.0 | FILE_WRITE_ATTRIBUTES.0 | FILE_DELETE_CHILD.0 | 0x0001_0000 | 0x0004_0000 | 0x0008_0000 | 0x1000_0000 | 0x4000_0000;

fn texte_sid(s: PSID) -> Option<String> {
    unsafe {
        let mut p = PWSTR::null();
        ConvertSidToStringSidW(s, &mut p).ok()?;
        let r = p.to_string().ok();
        LocalFree(Some(HLOCAL(p.0 as _)));
        r
    }
}
/// Le compte qui fait tourner ce programme.
pub(crate) fn moi() -> Option<String> {
    unsafe {
        let mut t = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut t).ok()?;
        let mut o = [0u64; 64];
        let mut n = 0;
        let r = GetTokenInformation(t, TokenUser, Some(o.as_mut_ptr() as _), size_of_val(&o) as u32, &mut n);
        let _ = CloseHandle(t);
        r.ok()?;
        texte_sid((*(o.as_ptr() as *const TOKEN_USER)).User.Sid)
    }
}
/// Qui a le droit d'y écrire, le propriétaire d'abord. Un faux PC n'a pas d'administrateur : c'est le compte de l'essai qui le joue.
fn gardiens(l: &Lieux) -> Option<Vec<String>> {
    Some(if l.faux.is_some() { vec![moi()?, SYSTEME.into()] } else { vec![ADMINISTRATEURS.into(), SYSTEME.into()] })
}
/// Un dossier vrai, à un gardien, où personne d'autre n'écrit. Le fichier rendu le tient : tant qu'il est ouvert, le dossier ne peut être ni renommé, ni remplacé.
fn garde(d: &Path, l: &Lieux) -> Result<File, String> {
    let non = || Err("le dossier protégé des sauvegardes n'est pas à nous".to_string());
    let f = std::fs::OpenOptions::new().access_mode(READ_CONTROL.0 | FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0).open(d).map_err(|e| e.to_string())?;
    let a = f.metadata().map_err(|e| e.to_string())?.file_attributes();
    let Some(gardiens) = gardiens(l) else { return non() };
    if a & DOSSIER == 0 || a & LIEN != 0 {
        return non();
    }
    unsafe {
        let (mut a_qui, mut liste, mut tout) = (PSID::default(), std::ptr::null_mut::<ACL>(), PSECURITY_DESCRIPTOR::default());
        GetSecurityInfo(HANDLE(f.as_raw_handle()), SE_FILE_OBJECT, OWNER_SECURITY_INFORMATION | DACL_SECURITY_INFORMATION, Some(&mut a_qui), None, Some(&mut liste), None, Some(&mut tout)).ok().map_err(dire)?;
        let bon = (|| {
            if liste.is_null() || !gardiens.contains(&texte_sid(a_qui)?) {
                return None;
            }
            for i in 0..(*liste).AceCount as u32 {
                let mut p: *mut c_void = std::ptr::null_mut();
                GetAce(liste, i, &mut p).ok()?;
                let e = &*(p as *const ACCESS_ALLOWED_ACE);
                match e.Header.AceType {
                    // Un refus n'enlève rien à la garde.
                    1 => continue,
                    0 => {}
                    _ => return None,
                }
                let qui = texte_sid(PSID(&e.SidStart as *const u32 as *mut c_void))?;
                if e.Mask & ECRIRE != 0 && !gardiens.contains(&qui) {
                    return None;
                }
            }
            Some(())
        })();
        LocalFree(Some(HLOCAL(tout.0)));
        if bon.is_none() { non() } else { Ok(f) }
    }
}
/// Crée le dossier avec ses droits, d'un seul geste : il n'existe jamais un instant sans eux.
fn creer(d: &Path, l: &Lieux) -> Result<(), String> {
    let g = gardiens(l).ok_or("compte inconnu")?;
    // Les autres comptes voient qu'une sauvegarde existe ; ils ne lisent pas ce qu'il y a dedans.
    let droits = format!("O:{0}G:{0}D:P(A;OICI;FA;;;{0})(A;OICI;FA;;;{1})(A;CI;0x1200a9;;;BU)", g[0], g[1]);
    unsafe {
        let mut s = PSECURITY_DESCRIPTOR::default();
        ConvertStringSecurityDescriptorToSecurityDescriptorW(&HSTRING::from(droits), SDDL_REVISION_1, &mut s, None).map_err(dire)?;
        let a = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: s.0, bInheritHandle: false.into() };
        let r = CreateDirectoryW(&HSTRING::from(d.as_os_str()), Some(&a)).map_err(dire);
        LocalFree(Some(HLOCAL(s.0)));
        r
    }
}
fn nom(id: &str) -> Result<&str, String> {
    let bon = (1..=64).contains(&id.len()) && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-');
    if bon { Ok(id) } else { Err("nom de sauvegarde refusé".into()) }
}
/// Une sauvegarde ouverte. Tant qu'elle l'est, ses dossiers ne bougent pas.
pub struct Coffre {
    pub dossier: PathBuf,
    _tenus: [File; 2],
}
/// Là où est noté le nom du dossier, quand ce n'est pas celui de d'habitude.
const NOTE: (&str, &str) = ("HKLM\\SOFTWARE\\Opti Monor", "Sauvegardes");
/// Le dossier de toutes les sauvegardes. La note ne donne que la fin de son nom, et ne rend rien sûr à elle seule : `garde` vérifie toujours le dossier.
pub fn racine(l: &Lieux) -> PathBuf {
    let fin = l.registre.ouvrir(NOTE.0).map(|k| k.texte(NOTE.1)).filter(|s| s.len() == 16 && s.bytes().all(|c| c.is_ascii_hexdigit()));
    fin.map_or(l.coffre.clone(), |f| autre(l, &f))
}
fn autre(l: &Lieux, fin: &str) -> PathBuf {
    l.coffre.with_file_name(format!("{} {fin}", l.coffre.file_name().unwrap_or_default().to_string_lossy()))
}
/// Le même, créé s'il le faut, et tenu.
fn la_racine(l: &Lieux) -> Result<(PathBuf, File), String> {
    let r = racine(l);
    if r.symlink_metadata().is_err() {
        creer(&r, l)?;
    }
    let panne = match garde(&r, l) {
        Ok(f) => return Ok((r, f)),
        Err(m) => m,
    };
    // Pris par quelqu'un d'autre : un neuf, noté seulement une fois créé et vérifié.
    let hasard = GUID::new().map_err(dire)?.to_u128();
    let fin = format!("{:016x}", (hasard >> 64) as u64 ^ hasard as u64);
    let r = autre(l, &fin);
    creer(&r, l).map_err(|m| format!("{panne} ({m})"))?;
    let f = garde(&r, l)?;
    let note = Valeur { nom: NOTE.1.into(), genre: REG_SZ.0, octets: fin.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() };
    if let Err(m) = l.registre.ecrire(NOTE.0, &[note]) {
        // Sans la note, on ne le retrouverait pas : rien ne sera sauvegardé, donc rien ne sera supprimé.
        drop(f);
        let _ = std::fs::remove_dir(&r);
        return Err(format!("{panne} ({m})"));
    }
    Ok((r, f))
}
/// Une nouvelle sauvegarde. Il faut être administrateur.
pub fn neuf(id: &str, l: &Lieux) -> Result<Coffre, String> {
    let id = nom(id)?;
    let (racine, tenu) = la_racine(l)?;
    let d = racine.join(id);
    creer(&d, l)?;
    Ok(Coffre { _tenus: [tenu, garde(&d, l)?], dossier: d })
}
/// Une sauvegarde déjà faite.
pub fn ouvrir(id: &str, l: &Lieux) -> Result<Coffre, String> {
    let racine = racine(l);
    let d = racine.join(nom(id)?);
    Ok(Coffre { _tenus: [garde(&racine, l)?, garde(&d, l)?], dossier: d })
}
/// Y a-t-il une sauvegarde de ce nom, avec quelque chose dedans ? Sans droit particulier.
pub fn existe(id: &str, l: &Lieux) -> bool {
    let racine = racine(l);
    nom(id).is_ok_and(|n| garde(&racine, l).is_ok() && std::fs::read_dir(racine.join(n)).is_ok_and(|mut d| d.next().is_some()))
}
/// Toutes les sauvegardes du PC, de tous les comptes, et ce qu'elles prennent. Sans droit particulier : Windows donne les tailles sans laisser lire.
pub fn liste(l: &Lieux) -> Vec<(String, u64)> {
    let racine = racine(l);
    let Ok(_tenu) = garde(&racine, l) else { return vec![] };
    std::fs::read_dir(&racine).into_iter().flatten().flatten().filter_map(|e| {
        let id = e.file_name().to_string_lossy().to_string();
        nom(&id).ok()?;
        Some((id, std::fs::read_dir(e.path()).into_iter().flatten().flatten().filter_map(|f| f.metadata().ok()).map(|m| m.len()).sum()))
    }).collect()
}
/// Efface une sauvegarde pour de bon : ses fichiers à elle, puis son dossier. Il faut être administrateur.
pub fn effacer(id: &str, l: &Lieux) -> Result<(), String> {
    let c = ouvrir(id, l)?;
    for n in noms(true) {
        match std::fs::remove_file(c.dossier.join(n)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.to_string()),
            _ => {}
        }
    }
    // Lâchée d'abord : tenue, elle ne peut pas partir. Seulement si elle est vide.
    let Coffre { dossier, _tenus } = c;
    drop(_tenus);
    std::fs::remove_dir(dossier).map_err(|e| e.to_string())
}
/// Ce dossier est bien une sauvegarde du coffre, et toujours gardée.
pub(crate) fn verifier(d: &Path, l: &Lieux) -> Result<Coffre, String> {
    if !d.parent().is_some_and(|p| minuscules(p) == minuscules(&racine(l))) {
        return Err("cette sauvegarde n'est pas dans le dossier protégé".into());
    }
    ouvrir(&d.file_name().unwrap_or_default().to_string_lossy(), l)
}

#[cfg(test)]
mod essais {
    use super::*;
    /// Un faux ProgramData, jamais le vrai : ce sont les mêmes droits, avec ce compte à la place des administrateurs.
    #[test]
    fn dossier_garde() {
        let base = std::env::temp_dir().canonicalize().unwrap().join(format!("OptiMonorEssai-coffre-{}", std::process::id()));
        let base = PathBuf::from(base.to_string_lossy().trim_start_matches("\\\\?\\"));
        let cle = format!("Software\\OptiMonorEssai\\coffre-{}", std::process::id());
        let l = Lieux::essai(&base, &cle);
        assert!(l.coffre.starts_with(&base));
        std::fs::create_dir_all(l.coffre.parent().unwrap()).unwrap();
        assert!(ouvrir("un", &l).is_err() && !existe("un", &l));
        let c = neuf("un", &l).unwrap();
        std::fs::write(c.dossier.join("x"), "x").unwrap();
        // Tenu ouvert : personne ne peut le remplacer.
        assert!(std::fs::rename(&l.coffre, base.join("C\\ProgramData\\vole")).is_err());
        drop(c);
        assert!(ouvrir("un", &l).is_ok() && existe("un", &l) && verifier(&l.coffre.join("un"), &l).is_ok());
        assert!(neuf("un", &l).is_err(), "jamais par-dessus une autre");
        for n in ["", "..", "a\\b", "a/b", "a.b", "C:"] {
            assert!(neuf(n, &l).is_err() && ouvrir(n, &l).is_err(), "{n}");
        }
        assert!(verifier(&base.join("un"), &l).is_err() && verifier(&l.coffre, &l).is_err());
        // Un dossier ordinaire, avec les droits de tout le monde : ce n'est pas le nôtre.
        std::fs::create_dir(l.coffre.join("deux")).unwrap();
        assert!(ouvrir("deux", &l).is_ok(), "il hérite des droits du nôtre");
        let r = std::process::Command::new("icacls").arg(l.coffre.join("deux")).args(["/grant", "*S-1-5-32-545:(M)"]).output().unwrap();
        assert!(r.status.success() && ouvrir("deux", &l).is_err(), "un autre compte peut y écrire");
        // Le dossier du coffre était déjà là, préparé par quelqu'un d'autre : une jonction, puis un dossier ouvert à tous.
        std::fs::remove_dir_all(&l.coffre).unwrap();
        let ailleurs = base.join("ailleurs");
        std::fs::create_dir(&ailleurs).unwrap();
        assert!(std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&l.coffre).arg(&ailleurs).output().unwrap().status.success());
        // Jamais lui : un autre, au nom imprévisible, et rien n'est écrit derrière la jonction.
        assert_eq!(racine(&l), l.coffre);
        let c = neuf("trois", &l).unwrap();
        let r = racine(&l);
        assert!(r != l.coffre && c.dossier == r.join("trois") && r.parent() == l.coffre.parent() && std::fs::read_dir(&ailleurs).unwrap().next().is_none());
        std::fs::write(c.dossier.join("registre-pc.reg"), "12345").unwrap();
        drop(c);
        assert!(ouvrir("trois", &l).is_ok() && existe("trois", &l) && verifier(&r.join("trois"), &l).is_ok() && verifier(&l.coffre.join("trois"), &l).is_err());
        drop(neuf("autre", &l).unwrap());
        assert_eq!(racine(&l), r, "le même ensuite");
        // Sa taille, puis effacée pour de bon. Un fichier qui n'est pas à nous y reste, et le dossier avec.
        assert_eq!(liste(&l).into_iter().filter(|x| x.0 == "trois").collect::<Vec<_>>(), [("trois".to_string(), 5)]);
        effacer("trois", &l).unwrap();
        std::fs::write(r.join("autre\\inconnu"), "x").unwrap();
        assert!(!r.join("trois").exists() && effacer("trois", &l).is_err() && effacer("autre", &l).is_err() && r.join("autre\\inconnu").exists());
        // Le nouveau, pris à son tour : encore un autre. Une note trafiquée ne mène nulle part ailleurs.
        std::fs::remove_dir_all(&r).unwrap();
        std::fs::create_dir(&r).unwrap();
        assert!(!existe("trois", &l) && liste(&l).is_empty());
        drop(neuf("cinq", &l).unwrap());
        assert!(racine(&l) != r && existe_vide(&l, "cinq"));
        for n in ["..\\..\\ailleurs", "", "zzzzzzzzzzzzzzzz"] {
            l.registre.ecrire_texte_essai(NOTE.0, NOTE.1, n).unwrap();
            assert_eq!(racine(&l), l.coffre, "{n}");
        }
        std::fs::remove_dir(&l.coffre).unwrap();
        std::fs::create_dir(&l.coffre).unwrap();
        assert!(std::process::Command::new("icacls").arg(&l.coffre).args(["/grant", "*S-1-5-11:(OI)(CI)(M)"]).output().unwrap().status.success());
        drop(neuf("quatre", &l).unwrap());
        assert!(!l.coffre.join("quatre").exists() && existe_vide(&l, "quatre"));
        std::fs::remove_dir_all(&base).unwrap();
        crate::lieux::effacer_essai(&cle);
    }
    fn existe_vide(l: &Lieux, id: &str) -> bool {
        racine(l).join(id).is_dir()
    }
    /// Sur le vrai PC, seuls les administrateurs et Windows comptent, pas ce compte.
    #[test]
    fn gardiens_du_vrai_pc() {
        let l = Lieux::du_pc();
        assert_eq!(gardiens(&l).unwrap(), [ADMINISTRATEURS, SYSTEME]);
        assert!(l.coffre.starts_with(&l.donnees[0]) && garde(&l.profil, &l).is_err());
    }
}
