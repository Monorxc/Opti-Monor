//! Les tâches planifiées. Un faux PC les range en fichiers .xml : le même texte que Windows.
use crate::{dire, etendre, Lieux};
use std::path::{Path, PathBuf};
use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED};
use windows::Win32::System::TaskScheduler::*;
use windows::Win32::System::Variant::VARIANT;
use windows_core::{Result, BSTR};

#[derive(Clone, Debug, PartialEq)]
pub struct Tache {
    /// « \Éditeur\Mise à jour ».
    pub chemin: String,
    pub xml: String,
}
impl Tache {
    /// Ses actions qui ne sont pas des programmes (un composant de Windows, un message) : elle fait donc autre chose que lancer celui-là.
    pub fn autre_chose(&self) -> bool {
        let actions = self.xml.split_once("<Actions").map_or(self.xml.as_str(), |x| x.1);
        let actions = actions.split("</Actions>").next().unwrap_or("");
        ["<ComHandler", "<SendEmail", "<ShowMessage"].iter().any(|a| actions.contains(a)) || actions.matches("<Exec").count() != self.programmes().len()
    }
    /// Elle s'ouvre avec le mot de passe d'un compte : Windows ne le donne à personne, donc elle ne pourrait pas être remise.
    pub fn mot_de_passe(&self) -> bool {
        let Some((_, r)) = self.xml.split_once("<LogonType>") else { return false };
        ["Password", "InteractiveTokenOrPassword"].contains(&r.split('<').next().unwrap_or("").trim())
    }
    /// Les programmes qu'elle lance.
    pub fn programmes(&self) -> Vec<PathBuf> {
        let mut v = vec![];
        let mut s = self.xml.as_str();
        while let Some((_, r)) = s.split_once("<Command>") {
            let Some((c, suite)) = r.split_once("</Command>") else { break };
            let c = c.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
            v.push(PathBuf::from(etendre(c.trim().trim_matches('"'))));
            s = suite;
        }
        v
    }
}
fn service() -> Result<ITaskService> {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let s: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let v = VARIANT::default();
        s.Connect(&v, &v, &v, &v)?;
        Ok(s)
    }
}
/// Toutes, sauf celles de Windows : elles ne nous regardent pas, et c'est le plus gros. Un planificateur qui ne répond pas est une erreur, pas un PC sans tâches.
pub fn lire(l: &Lieux) -> std::result::Result<Vec<Tache>, String> {
    let mut v = vec![];
    if let Some(f) = &l.faux {
        return match f.join("Taches").symlink_metadata() {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(v),
            _ => faux(&f.join("Taches"), "", &mut v).map(|_| v).map_err(|e| e.to_string()),
        };
    }
    /// Une tâche seule que ce compte ne peut pas lire est à un autre : elle n'est pas proposée, c'est tout.
    fn dossier(d: &ITaskFolder, v: &mut Vec<Tache>) -> Result<()> {
        unsafe {
            let l = d.GetTasks(TASK_ENUM_HIDDEN.0)?;
            for i in 1..=l.Count()? {
                if let Ok(t) = l.get_Item(&VARIANT::from(i)) {
                    if let (Ok(chemin), Ok(xml)) = (t.Path(), t.Xml()) {
                        v.push(Tache { chemin: chemin.to_string(), xml: xml.to_string() });
                    }
                }
            }
            let l = d.GetFolders(0)?;
            for i in 1..=l.Count()? {
                let f = l.get_Item(&VARIANT::from(i))?;
                if !f.Path()?.to_string().eq_ignore_ascii_case("\\Microsoft") {
                    dossier(&f, v)?;
                }
            }
        }
        Ok(())
    }
    service().and_then(|s| unsafe { s.GetFolder(&BSTR::from("\\")) }).and_then(|d| dossier(&d, &mut v)).map_err(dire)?;
    Ok(v)
}
fn faux(d: &Path, avant: &str, v: &mut Vec<Tache>) -> std::io::Result<()> {
    for e in std::fs::read_dir(d)?.flatten() {
        let (p, nom) = (e.path(), e.file_name().to_string_lossy().to_string());
        if p.is_dir() {
            faux(&p, &format!("{avant}\\{nom}"), v)?;
        } else if let (Some(nom), Ok(xml)) = (nom.strip_suffix(".xml"), std::fs::read_to_string(&p)) {
            v.push(Tache { chemin: format!("{avant}\\{nom}"), xml });
        }
    }
    Ok(())
}
fn faux_fichier(f: &Path, chemin: &str) -> PathBuf {
    f.join("Taches").join(format!("{}.xml", chemin.trim_start_matches('\\')))
}
pub fn supprimer(l: &Lieux, chemin: &str) -> std::result::Result<(), String> {
    if let Some(f) = &l.faux {
        return std::fs::remove_file(faux_fichier(f, chemin)).map_err(|e| e.to_string());
    }
    let (d, nom) = chemin.rsplit_once('\\').ok_or("chemin refusé")?;
    unsafe { service().and_then(|s| s.GetFolder(&BSTR::from(if d.is_empty() { "\\" } else { d }))).and_then(|d| d.DeleteTask(&BSTR::from(nom), 0)) }.map_err(dire)
}
/// Celle-là, si elle existe.
pub(crate) fn une(l: &Lieux, chemin: &str) -> std::result::Result<Option<Tache>, String> {
    let tache = |xml| Some(Tache { chemin: chemin.into(), xml });
    if let Some(f) = &l.faux {
        return match std::fs::read_to_string(faux_fichier(f, chemin)) {
            Ok(x) => Ok(tache(x)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.to_string()),
        };
    }
    let absente = [ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND].map(|e| e.to_hresult());
    match unsafe { service().and_then(|s| s.GetFolder(&BSTR::from("\\"))).and_then(|d| d.GetTask(&BSTR::from(chemin))).and_then(|t| t.Xml()) } {
        Ok(x) => Ok(tache(x.to_string())),
        Err(e) if absente.contains(&e.code()) => Ok(None),
        Err(e) => Err(dire(e)),
    }
}
/// La remet comme elle était. Une tâche qui avait besoin d'un mot de passe ne revient pas : voir `mot_de_passe`.
pub fn remettre(l: &Lieux, t: &Tache) -> std::result::Result<(), String> {
    if let Some(f) = &l.faux {
        let f = faux_fichier(f, &t.chemin);
        return std::fs::create_dir_all(f.parent().unwrap_or(&f)).and_then(|_| std::fs::write(&f, &t.xml)).map_err(|e| e.to_string());
    }
    let v = VARIANT::default();
    unsafe { service().and_then(|s| s.GetFolder(&BSTR::from("\\"))).and_then(|d| d.RegisterTask(&BSTR::from(t.chemin.as_str()), &BSTR::from(t.xml.as_str()), TASK_CREATE.0, &v, &v, TASK_LOGON_NONE, &v)) }.map(|_| ()).map_err(dire)
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn programmes_lances() {
        let t = Tache { chemin: "\\x".into(), xml: "<Task><Exec><Command>\"C:\\A &amp; B\\x.exe\"</Command></Exec><Exec><Command>%windir%\\notepad.exe</Command></Exec></Task>".into() };
        assert_eq!(t.programmes()[0], PathBuf::from("C:\\A & B\\x.exe"));
        assert!(t.programmes()[1].is_file() && !t.autre_chose() && !t.mot_de_passe());
    }
    #[test]
    fn autre_chose_qu_un_programme() {
        let t = |xml: &str| Tache { chemin: "\\x".into(), xml: xml.into() };
        for a in ["<ComHandler><ClassId>{X}</ClassId></ComHandler>", "<ComHandler id=\"a\"><ClassId>{X}</ClassId></ComHandler>", "<ShowMessage><Title>x</Title></ShowMessage>", "<Exec id=\"b\"><Arguments>x</Arguments></Exec>"] {
            let t = t(&format!("<Task><Triggers/><Actions Context=\"Author\"><Exec><Command>C:\\x.exe</Command></Exec>{a}</Actions></Task>"));
            assert!(t.autre_chose() && t.programmes().len() == 1, "{a}");
        }
        for (genre, oui) in [("Password", true), ("InteractiveTokenOrPassword", true), ("InteractiveToken", false), ("S4U", false)] {
            assert_eq!(t(&format!("<Task><Principals><Principal><LogonType>{genre}</LogonType></Principal></Principals></Task>")).mot_de_passe(), oui, "{genre}");
        }
    }
    #[test]
    fn celles_du_pc() {
        assert!(lire(&Lieux::du_pc()).unwrap().iter().all(|t| t.chemin.starts_with('\\') && !t.chemin.starts_with("\\Microsoft\\") && t.xml.contains("<Task")));
    }
}
