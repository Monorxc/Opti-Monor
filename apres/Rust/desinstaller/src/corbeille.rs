//! Mettre un dossier ou un raccourci à la Corbeille, et jamais autrement : si Windows allait l'effacer pour de bon, on arrête tout.
use crate::refus::Refus;
use crate::{dire, Lieux};
use std::cell::Cell;
use std::fs::File;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use windows::Win32::Foundation::{E_ABORT, S_OK};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::*;
use windows_core::{implement, Ref, Result, HRESULT, HSTRING, PCWSTR};

const REGLAGES: &str = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\BitBucket\\Volume";

/// La Corbeille d'un disque, telle que Windows la règle.
#[derive(Clone, Debug, PartialEq)]
pub struct Place {
    pub disque: String,
    pub capacite: u64,
    /// Ce qu'elle contient déjà.
    pub pris: u64,
}
impl Place {
    /// Au-delà de sa place, Windows efface pour de bon ce qu'elle contient de plus vieux, sans rien dire.
    pub fn tient(&self, octets: u64) -> bool {
        self.pris.checked_add(octets).is_some_and(|n| n <= self.capacite)
    }
}
/// La Corbeille du disque de ce fichier. Un réglage que Windows ne donne pas est un refus.
pub fn place(p: &Path, l: &Lieux) -> std::result::Result<Place, Refus> {
    let racine: PathBuf = p.components().take(2).collect();
    let disque = p.to_string_lossy().chars().take(2).collect();
    if let Some(f) = &l.faux {
        // Un faux PC a sa fausse Corbeille, avec un vrai réglage.
        let c = crate::dossiers::regarder(&f.join("Corbeille"), std::time::Duration::from_secs(9), &false.into());
        return Ok(Place { disque, capacite: capacite("faux", l)?, pris: c.octets });
    }
    let r = HSTRING::from(racine.as_os_str());
    let mut nom = [0u16; 64];
    unsafe {
        // 3 : un disque du PC. Une clé USB ou un partage n'ont pas de Corbeille.
        if GetDriveTypeW(&r) != 3 || GetVolumeNameForVolumeMountPointW(&r, &mut nom).is_err() {
            return Err(Refus::Corbeille);
        }
    }
    let politique = |nom: &str| ["HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer"].iter().find_map(|c| l.registre.ouvrir(c)?.nombre(nom));
    if politique("NoRecycleFiles").unwrap_or(0) != 0 {
        return Err(Refus::Corbeille);
    }
    let nom = crate::u16z(&nom);
    let id = nom.split_once('{').and_then(|x| x.1.split_once('}')).map(|x| x.0).unwrap_or_default();
    let mut capacite = capacite(&format!("{{{id}}}"), l)?;
    unsafe {
        let mut total = 0;
        if let Some(n) = politique("RecycleBinSize") {
            // Un pourcentage du disque, imposé par une entreprise.
            GetDiskFreeSpaceExW(&r, None, Some(&mut total), None).map_err(|_| Refus::Corbeille)?;
            capacite = capacite.min(total / 100 * n.min(100) as u64);
        }
        let mut q = SHQUERYRBINFO { cbSize: size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        SHQueryRecycleBinW(&r, &mut q).map_err(|_| Refus::Corbeille)?;
        Ok(Place { disque, capacite, pris: q.i64Size.max(0) as u64 })
    }
}
/// Sa place, réglée par la personne, en mégaoctets. Pas de réglage lisible, ou « supprimer immédiatement » : refusé.
fn capacite(disque: &str, l: &Lieux) -> std::result::Result<u64, Refus> {
    let k = l.registre.essayer(&format!("{REGLAGES}\\{disque}")).ok().flatten().ok_or(Refus::Corbeille)?;
    if k.nombre("NukeOnDelete").unwrap_or(0) != 0 {
        return Err(Refus::Corbeille);
    }
    k.nombre("MaxCapacity").map(|m| (m as u64) << 20).ok_or(Refus::Corbeille)
}
/// Peut-elle garder tout ça, ensemble ? À demander avant la confirmation, pour le dire sur l'écran, puis juste avant de jeter. Un dossier dont la taille n'est pas connue est refusé.
pub fn prete(v: &[(&Path, Option<u64>)], l: &Lieux) -> std::result::Result<(), Refus> {
    let mut disques: Vec<(Place, u64)> = vec![];
    for (p, octets) in v {
        let octets = octets.ok_or(Refus::Corbeille)?;
        let nom = p.to_string_lossy().chars().take(2).collect::<String>();
        let i = match disques.iter().position(|x| x.0.disque.eq_ignore_ascii_case(&nom)) {
            Some(i) => i,
            None => {
                disques.push((place(p, l)?, 0));
                disques.len() - 1
            }
        };
        disques[i].1 = disques[i].1.saturating_add(octets);
    }
    match disques.iter().find(|x| !x.0.tient(x.1)) {
        Some(x) => Err(Refus::Place(x.0.disque.clone())),
        None => Ok(()),
    }
}

/// Surveille Windows : `parti` passe à vrai quand l'élément est vraiment dans la Corbeille.
#[implement(IFileOperationProgressSink)]
struct Garde {
    parti: Rc<Cell<bool>>,
}
/// Sans ce mot, Windows effacerait au lieu de mettre à la Corbeille.
fn permis(mots: u32) -> bool {
    mots & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0
}
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Garde_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostMoveItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<IShellItem>, _: Ref<IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, mots: u32, _: Ref<IShellItem>) -> Result<()> {
        if permis(mots) { Ok(()) } else { Err(E_ABORT.into()) }
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<IShellItem>, r: HRESULT, neuf: Ref<IShellItem>) -> Result<()> {
        if r.is_ok() && neuf.is_some() {
            self.parti.set(true);
        }
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(E_ABORT.into())
    }
    fn PostNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<IShellItem>) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}

/// Tient ouverts les dossiers au-dessus : personne ne peut les remplacer par un lien pendant qu'on supprime. `None` : l'un d'eux en est un.
fn tenir(p: &Path) -> Option<Vec<File>> {
    p.ancestors().skip(1).filter(|a| a.parent().is_some()).map(|a| {
        let f = std::fs::OpenOptions::new().access_mode(FILE_READ_ATTRIBUTES.0 | FILE_LIST_DIRECTORY.0).share_mode(FILE_SHARE_READ.0 | FILE_SHARE_WRITE.0).custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0).open(a);
        match f {
            Ok(f) => (f.metadata().ok()?.file_attributes() & crate::dossiers::LIEN == 0).then_some(Some(f)),
            // Un dossier au-dessus qu'on n'a pas le droit d'ouvrir : on ne peut pas non plus le remplacer.
            Err(_) => a.symlink_metadata().ok().filter(|m| m.file_attributes() & crate::dossiers::LIEN == 0).map(|_| None),
        }
    }).collect::<Option<Vec<_>>>().map(|v| v.into_iter().flatten().collect())
}
/// À la Corbeille. À n'appeler qu'après `refus::dossier` ou `refus::raccourci`.
pub fn jeter(p: &Path, l: &Lieux) -> std::result::Result<(), String> {
    let _tenus = tenir(p).ok_or("un lien sur le chemin")?;
    if let Some(f) = &l.faux {
        // Un faux PC a sa fausse Corbeille.
        let c = f.join("Corbeille");
        std::fs::create_dir_all(&c).map_err(|e| e.to_string())?;
        let n = std::fs::read_dir(&c).map_err(|e| e.to_string())?.count();
        return std::fs::rename(p, c.join(format!("{n} {}", p.file_name().unwrap_or_default().to_string_lossy()))).map_err(|e| e.to_string());
    }
    // Windows veut un fil à lui pour ça (« STA »), et celui qui appelle est peut-être déjà réglé autrement.
    let parti = std::thread::scope(|s| s.spawn(|| a_la_corbeille(p)).join()).map_err(|_| "la Corbeille ne répond pas")??;
    // Windows dit que tout va bien : le dossier doit quand même être parti, et être dans la Corbeille.
    if p.symlink_metadata().is_ok() || !parti { Err("Windows ne l'a pas mis à la Corbeille".into()) } else { Ok(()) }
}
/// Un fil neuf, réglé en STA, et rendu propre à la fin.
struct Sta;
impl Sta {
    fn neuf() -> Result<Sta> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) }.ok().map(|_| Sta)
    }
}
impl Drop for Sta {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
fn a_la_corbeille(p: &Path) -> std::result::Result<bool, String> {
    let _sta = Sta::neuf().map_err(dire)?;
    let parti = Rc::new(Cell::new(false));
    let f = || -> Result<()> {
        unsafe {
            let o: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
            o.SetOperationFlags(FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_NO_CONNECTED_ELEMENTS | FOFX_RECYCLEONDELETE | FOFX_EARLYFAILURE)?;
            let i: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(p.as_os_str()), None)?;
            let garde: IFileOperationProgressSink = Garde { parti: parti.clone() }.into();
            o.DeleteItem(&i, &garde)?;
            o.PerformOperations()?;
            if o.GetAnyOperationsAborted()?.as_bool() { Err(E_ABORT.into()) } else { S_OK.ok() }
        }
    };
    f().map_err(dire)?;
    Ok(parti.get())
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn jamais_efface_pour_de_bon() {
        assert!(!permis(0) && permis(TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32));
        let parti = Rc::new(Cell::new(false));
        let g: IFileOperationProgressSink = Garde { parti: parti.clone() }.into();
        unsafe {
            assert!(g.PreDeleteItem(0, None).is_err(), "Windows allait l'effacer : tout s'arrête");
            assert!(g.PreDeleteItem(TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32, None).is_ok());
            g.PostDeleteItem(0, None, S_OK, None).unwrap();
        }
        assert!(!parti.get(), "supprimé, mais pas dans la Corbeille : ce n'est pas réussi");
    }
    #[test]
    fn place_dans_la_corbeille() {
        // Le vrai PC, en lecture seule.
        let l = Lieux::du_pc();
        assert!(prete(&[(&l.windows, Some(u64::MAX))], &l).is_err());
        assert_eq!(prete(&[(Path::new("\\\\serveur\\x\\y"), Some(1))], &l), Err(Refus::Corbeille));
        let p = |capacite, pris| Place { disque: "C:".into(), capacite, pris };
        assert!(p(100, 0).tient(100) && !p(100, 1).tient(100) && !p(100, 1).tient(u64::MAX));
        assert!(std::thread::spawn(|| { let _un = Sta::neuf().unwrap(); Sta::neuf().is_ok() }).join().unwrap());
        assert!(std::thread::spawn(|| unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).is_ok() && Sta::neuf().is_err() }).join().unwrap(), "un fil réglé autrement est refusé : d'où le fil à part");
    }
}
