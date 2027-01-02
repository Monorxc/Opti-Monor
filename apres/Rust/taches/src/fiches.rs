//! Le vrai nom, l'éditeur et l'icône de chaque programme, lus sur un fil à part : la liste s'ouvre sans les attendre, et un disque lent ne la retient pas.
use crate::appli::{Messager, Nouvelle};
use crate::toile::Image;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{channel, Sender};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::Graphics::Imaging::*;
use windows::Win32::Security::{LookupAccountSidW, PSID, SID_NAME_USE};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::Storage::Packaging::Appx::GetPackagePathByFullName;
use windows::Win32::System::Com::*;
use windows::Win32::UI::Shell::SHLoadIndirectString;
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Debug, Default)]
pub struct Fiche {
    pub nom: String,
    pub editeur: String,
    pub image: Option<Rc<Image>>,
}
/// Ce que le fil rend : l'image n'y est pas encore partagée.
#[derive(Debug, Default)]
pub struct Lue {
    pub nom: String,
    pub editeur: String,
    pub image: Option<Image>,
}
/// Le programme, et son paquet s'il vient du Store.
pub type Qui = (Arc<PathBuf>, Option<Arc<str>>);
pub enum Demande {
    Programme(Qui, u32),
    Compte(Arc<Vec<u8>>),
}
#[derive(Default)]
pub struct Fiches {
    connues: HashMap<Qui, Option<Fiche>>,
    comptes: HashMap<Arc<Vec<u8>>, Option<String>>,
    vers: Option<Sender<Demande>>,
    /// Le côté d'une icône, en points de l'écran.
    pub cote: u32,
}
impl Fiches {
    pub fn nouvelles(cote: u32) -> Fiches {
        Fiches { cote, ..Default::default() }
    }
    fn demander(&mut self, m: &Messager, d: Demande) {
        let v = self.vers.get_or_insert_with(|| {
            let (vers, de) = channel();
            let m = m.clone();
            std::thread::spawn(move || {
                let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
                for d in de {
                    match d {
                        Demande::Programme(q, cote) => {
                            #[cfg(feature = "scenario")]
                            let lue = crate::faux::fiche(&q.0, cote).unwrap_or_else(|| lire(&q, cote));
                            #[cfg(not(feature = "scenario"))]
                            let lue = lire(&q, cote);
                            m.dire(Nouvelle::Fiche(q, lue));
                        }
                        Demande::Compte(s) => {
                            #[cfg(feature = "scenario")]
                            let nom = crate::faux::compte(&s).unwrap_or_else(|| compte(&s));
                            #[cfg(not(feature = "scenario"))]
                            let nom = compte(&s);
                            m.dire(Nouvelle::Compte(s, nom));
                        }
                    }
                }
            });
            vers
        });
        let _ = v.send(d);
    }
    /// Ce qu'on en sait déjà. Sinon, c'est demandé.
    pub fn de(&mut self, m: &Messager, chemin: &Arc<PathBuf>, paquet: &Option<Arc<str>>) -> Option<&Fiche> {
        let q = (chemin.clone(), paquet.clone());
        if !self.connues.contains_key(&q) {
            self.connues.insert(q.clone(), None);
            let cote = self.cote;
            self.demander(m, Demande::Programme(q.clone(), cote));
        }
        self.connues.get(&q).and_then(Option::as_ref)
    }
    pub fn compte(&mut self, m: &Messager, s: &Arc<Vec<u8>>) -> &str {
        if !self.comptes.contains_key(s) {
            self.comptes.insert(s.clone(), None);
            self.demander(m, Demande::Compte(s.clone()));
        }
        self.comptes[s].as_deref().unwrap_or("")
    }
    pub fn arrivee(&mut self, q: Qui, l: Lue) {
        self.connues.insert(q, Some(Fiche { nom: l.nom, editeur: l.editeur, image: l.image.map(Rc::new) }));
    }
    pub fn compte_arrive(&mut self, s: Arc<Vec<u8>>, nom: String) {
        self.comptes.insert(s, Some(nom));
    }
    /// L'écran a changé d'échelle : les icônes sont à refaire.
    pub fn vider(&mut self) {
        self.connues.clear();
    }
    /// Seuls ceux qui sont encore là gardent leur fiche.
    pub fn garder(&mut self, la: impl Fn(&Qui) -> bool) {
        if self.connues.len() > 400 {
            self.connues.retain(|q, _| la(q));
        }
    }
    #[cfg(feature = "scenario")]
    pub fn attend(&self) -> bool {
        self.connues.values().any(Option::is_none)
    }
}

/// `cote` : zéro, l'image n'est pas voulue.
pub fn lire(q: &Qui, cote: u32) -> Lue {
    let mut l = Lue::default();
    if let Some(p) = &q.1 {
        if let Some(x) = du_store(&q.0, p, cote) {
            l = x;
        }
    }
    if l.nom.is_empty() || l.editeur.is_empty() {
        let (nom, editeur) = version(&q.0);
        if l.nom.is_empty() {
            l.nom = nom;
        }
        if l.editeur.is_empty() {
            l.editeur = editeur;
        }
    }
    if l.image.is_none() && cote > 0 {
        l.image = icone(&q.0, cote);
    }
    l
}
/// La description et l'éditeur, tels que le programme se présente, dans la langue de Windows si elle y est.
fn version(p: &Path) -> (String, String) {
    unsafe {
        let f = HSTRING::from(p.as_os_str());
        let drap = FILE_VER_GET_LOCALISED;
        let n = GetFileVersionInfoSizeExW(drap, &f, &mut 0);
        let mut o = vec![0u8; n as usize];
        if n == 0 || GetFileVersionInfoExW(drap, &f, None, n, o.as_mut_ptr() as _).is_err() {
            return Default::default();
        }
        let lire = |quoi: &str| -> Option<&[u16]> {
            let (mut a, mut n) = (std::ptr::null_mut(), 0);
            (VerQueryValueW(o.as_ptr() as _, &HSTRING::from(quoi), &mut a, &mut n).as_bool() && n > 0).then(|| std::slice::from_raw_parts(a as *const u16, n as usize))
        };
        // Des octets, pas des lettres : deux nombres par langue.
        let mut langues: Vec<(u16, u16)> = lire("\\VarFileInfo\\Translation").map(|v| std::slice::from_raw_parts(v.as_ptr(), v.len() / 2).chunks_exact(2).map(|c| (c[0], c[1])).collect()).unwrap_or_default();
        langues.extend([(0x040c, 1200), (0x0409, 1200), (0x0409, 1252), (0, 1200)]);
        let lire_mot = |quoi: &str| langues.iter().find_map(|(l, c)| {
            let v = lire(&format!("\\StringFileInfo\\{l:04x}{c:04x}\\{quoi}"))?;
            Some(String::from_utf16_lossy(&v[..v.iter().position(|c| *c == 0).unwrap_or(v.len())]).trim().to_string()).filter(|s| !s.is_empty())
        }).unwrap_or_default();
        (lire_mot("FileDescription"), lire_mot("CompanyName"))
    }
}
fn icone(p: &Path, cote: u32) -> Option<Image> {
    let mut nom = [0u16; 260];
    let u: Vec<u16> = p.to_string_lossy().encode_utf16().collect();
    if u.len() >= nom.len() {
        return None;
    }
    nom[..u.len()].copy_from_slice(&u);
    unsafe {
        let mut h = [HICON::default()];
        if PrivateExtractIconsW(&nom, 0, cote as i32, cote as i32, Some(&mut h), None, 0) != 1 || h[0].is_invalid() {
            return None;
        }
        let i = pixels(h[0], cote);
        let _ = DestroyIcon(h[0]);
        i
    }
}
unsafe fn pixels(h: HICON, cote: u32) -> Option<Image> {
    unsafe {
        let mut i = ICONINFO::default();
        GetIconInfo(h, &mut i).ok()?;
        let dc = CreateCompatibleDC(None);
        let points = |b: HBITMAP| -> Option<(u32, u32, Vec<u32>)> {
            let mut m = BITMAP::default();
            if b.is_invalid() || GetObjectW(b.into(), size_of::<BITMAP>() as i32, Some(&mut m as *mut _ as _)) == 0 || !(1..=512).contains(&m.bmWidth) || !(1..=1024).contains(&m.bmHeight) {
                return None;
            }
            let mut e = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: m.bmWidth, biHeight: -m.bmHeight, biPlanes: 1, biBitCount: 32, ..Default::default() }, ..Default::default() };
            let mut o = vec![0u32; (m.bmWidth * m.bmHeight) as usize];
            (GetDIBits(dc, b, 0, m.bmHeight as u32, Some(o.as_mut_ptr() as _), &mut e, DIB_RGB_COLORS) != 0).then_some((m.bmWidth as u32, m.bmHeight as u32, o))
        };
        let (couleurs, masque) = (points(i.hbmColor), points(i.hbmMask));
        let _ = DeleteDC(dc);
        let _ = DeleteObject(i.hbmColor.into());
        let _ = DeleteObject(i.hbmMask.into());
        let (w, h, mut px) = couleurs?;
        // Une vieille icône n'a pas d'opacité : son masque dit ce qui se voit.
        if px.iter().all(|p| p >> 24 == 0) {
            let m = masque.filter(|m| (m.0, m.1) == (w, h))?.2;
            px.iter_mut().zip(m).for_each(|(p, m)| *p = if m & 0xffffff == 0 { *p | 0xff00_0000 } else { 0 });
        } else {
            px.iter_mut().for_each(|p| {
                let a = *p >> 24;
                let m = |s: u32| ((*p >> s & 255) * a + 127) / 255;
                *p = a << 24 | m(16) << 16 | m(8) << 8 | m(0);
            });
        }
        Some(Image { w, h, px }).filter(|i| i.w == cote)
    }
}

// ------------------------------------------------------------- Ceux du Store ------
/// La valeur de cet attribut dans une balise.
fn attribut<'a>(balise: &'a str, nom: &str) -> Option<&'a str> {
    let d = balise.match_indices(nom).find(|(i, _)| balise[..*i].ends_with(char::is_whitespace) && balise[i + nom.len()..].starts_with("=\""))?.0 + nom.len() + 2;
    balise[d..].split('"').next()
}
/// Le nom et le logo de l'application du manifeste qui lance ce fichier.
fn du_manifeste(m: &str, exe: &str) -> Option<(String, String)> {
    let applis: Vec<&str> = m.split("<Application ").skip(1).map(|a| a.split("</Application>").next().unwrap_or(a)).collect();
    let celle = applis.iter().find(|a| attribut(&format!(" {a}"), "Executable").is_some_and(|e| e.rsplit(['\\', '/']).next().is_some_and(|n| n.eq_ignore_ascii_case(exe)))).or(applis.first())?;
    let v = celle.find("VisualElements").map(|i| &celle[i..])?;
    Some((attribut(v, "DisplayName")?.to_string(), attribut(v, "Square44x44Logo").unwrap_or("").to_string()))
}
fn du_store(exe: &Path, paquet: &str, cote: u32) -> Option<Lue> {
    let d = unsafe {
        let (mut o, mut n) = ([0u16; 600], 600);
        GetPackagePathByFullName(&HSTRING::from(paquet), &mut n, Some(PWSTR(o.as_mut_ptr()))).ok().ok()?;
        PathBuf::from(String::from_utf16_lossy(&o[..(n as usize).saturating_sub(1).min(600)]))
    };
    let m = std::fs::read_to_string(d.join("AppxManifest.xml")).ok()?;
    let (nom, logo) = du_manifeste(&m, &exe.file_name()?.to_string_lossy())?;
    let identite = m.split("<Identity").nth(1).and_then(|i| attribut(i, "Name")).unwrap_or("");
    let nom = match nom.strip_prefix("ms-resource:") {
        // « AppName », « Resources/AppName » ou « //Paquet/Resources/AppName ».
        Some(r) => [format!("@{{{paquet}?ms-resource://{identite}/resources/{}}}", r.trim_start_matches('/')), format!("@{{{paquet}?ms-resource://{identite}/{}}}", r.trim_start_matches('/')), format!("@{{{paquet}?ms-resource:{r}}}")].iter().find_map(|s| {
            let mut o = [0u16; 300];
            unsafe { SHLoadIndirectString(&HSTRING::from(s), &mut o, None) }.ok()?;
            Some(String::from_utf16_lossy(&o[..o.iter().position(|c| *c == 0).unwrap_or(0)])).filter(|s| !s.is_empty())
        }).unwrap_or_default(),
        None => nom.replace("&amp;", "&"),
    };
    let image = (cote > 0).then(|| logo_du_store(&d, &logo, cote)).flatten();
    Some(Lue { nom, editeur: String::new(), image })
}
/// Le logo existe en plusieurs tailles ; celle qu'il faut, ou la première plus grande.
fn logo_du_store(d: &Path, logo: &str, cote: u32) -> Option<Image> {
    let p = d.join(logo);
    let (debut, fin) = (p.file_stem()?.to_string_lossy().to_lowercase(), p.extension()?.to_string_lossy().to_lowercase());
    let mut v: Vec<(u32, PathBuf)> = std::fs::read_dir(p.parent()?).ok()?.flatten().filter_map(|f| {
        let n = f.file_name().to_string_lossy().to_lowercase();
        let r = n.strip_prefix(&debut)?.strip_suffix(&format!(".{fin}"))?.to_string();
        if r.contains("contrast") {
            return None;
        }
        let nombre = |cle: &str| r.split_once(cle).and_then(|(_, x)| x.split(['_', '.']).next()?.parse::<u32>().ok());
        let t = nombre("targetsize-").map(|t| t * 10 + if r.contains("unplated") && !r.contains("light") { 0 } else { 5 }).or_else(|| nombre("scale-").map(|s| 44 * s / 10 + 7)).unwrap_or(447);
        Some((t, f.path()))
    }).collect();
    v.sort();
    let p = v.iter().find(|x| x.0 >= cote * 10).or(v.last())?.1.clone();
    unsafe {
        let u: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).ok()?;
        let i = u.CreateDecoderFromFilename(&HSTRING::from(p.as_os_str()), None, GENERIC_READ, WICDecodeMetadataCacheOnDemand).ok()?.GetFrame(0).ok()?;
        let e = u.CreateBitmapScaler().ok()?;
        e.Initialize(&i, cote, cote, WICBitmapInterpolationModeFant).ok()?;
        let c = u.CreateFormatConverter().ok()?;
        c.Initialize(&e, &GUID_WICPixelFormat32bppPBGRA, WICBitmapDitherTypeNone, None, 0.0, WICBitmapPaletteTypeCustom).ok()?;
        let mut o = vec![0u32; (cote * cote) as usize];
        c.CopyPixels(std::ptr::null(), cote * 4, std::slice::from_raw_parts_mut(o.as_mut_ptr() as *mut u8, o.len() * 4)).ok()?;
        Some(Image { w: cote, h: cote, px: o })
    }
}
/// « Système », « SERVICE LOCAL » ou le nom de la personne.
fn compte(s: &[u8]) -> String {
    let (mut n, mut d) = ([0u16; 200], [0u16; 200]);
    let (mut ln, mut ld, mut genre) = (200, 200, SID_NAME_USE::default());
    match unsafe { LookupAccountSidW(None, PSID(s.as_ptr() as _), Some(PWSTR(n.as_mut_ptr())), &mut ln, Some(PWSTR(d.as_mut_ptr())), &mut ld, &mut genre) } {
        Ok(()) => String::from_utf16_lossy(&n[..ln as usize]),
        Err(_) => String::new(),
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn manifeste() {
        let m = r#"<Package><Identity Name="A.B" Version="1"/><Applications>
          <Application Id="X" Executable="x\un.exe" EntryPoint="e"><uap:VisualElements DisplayName="Un &amp; deux" Square150x150Logo="g.png" Square44x44Logo="Assets\Petit.png"/></Application>
          <Application Id="Y" Executable="deux.exe"><uap:VisualElements DisplayName="ms-resource:Nom" Square44x44Logo="b.png"></uap:VisualElements></Application></Applications></Package>"#;
        assert_eq!(du_manifeste(m, "UN.exe").unwrap(), ("Un &amp; deux".into(), "Assets\\Petit.png".into()));
        assert_eq!(du_manifeste(m, "deux.exe").unwrap().0, "ms-resource:Nom");
        assert!(du_manifeste("", "a").is_none());
    }
    /// Lecture seule : un programme que tout Windows a.
    #[test]
    fn de_windows() {
        let w = std::env::var("SystemRoot").unwrap();
        let l = lire(&(Arc::new(format!("{w}\\explorer.exe").into()), None), 32);
        assert!(!l.nom.is_empty() && l.editeur.contains("Microsoft"), "{l:?}");
        let i = l.image.unwrap();
        assert!(i.w == 32 && i.px.iter().any(|p| p >> 24 == 255) && i.px.iter().all(|p| [16, 8, 0].iter().all(|s| p >> s & 255 <= p >> 24)));
        assert!(!compte(&[1, 1, 0, 0, 0, 0, 0, 5, 18, 0, 0, 0]).is_empty(), "le compte Système");
    }
}
