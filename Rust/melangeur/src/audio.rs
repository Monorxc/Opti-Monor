//! Le son de Windows (Core Audio) : les appareils, les applications qui jouent, leurs volumes.
use crate::modele::*;
use crate::toile::Icone;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{DeleteObject, HBITMAP};
use windows::Win32::Media::Audio::Endpoints::*;
use windows::Win32::Media::Audio::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::Storage::Packaging::Appx::GetApplicationUserModelId;
use windows::Win32::System::Com::StructuredStorage::{PropVariantToStringAlloc, PropVariantToUInt32WithDefault};
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::WinRT::RoGetActivationFactory;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Un flux d'un programme.
pub struct Flux {
    ctl: IAudioSessionControl2,
    vol: ISimpleAudioVolume,
    metre: Option<IAudioMeterInformation>,
}

/// Ce que Windows prête pour un programme : le plus fort de ses flux parle pour lui, c'est lui qu'on entend.
#[derive(Default)]
pub struct PriseApp(Vec<Flux>);

impl PriseApp {
    pub fn volume(&self) -> Option<(f32, bool)> {
        let (mut v, mut m) = (None::<f32>, true);
        for f in &self.0 {
            if let (Ok(x), Ok(y)) = unsafe { (f.vol.GetMasterVolume(), f.vol.GetMute()) } {
                v = Some(v.map_or(x, |a| a.max(x)));
                m &= y.as_bool();
            }
        }
        v.map(|v| (v, m))
    }
    pub fn ouvert(&self) -> bool {
        self.0.iter().any(|f| unsafe { f.ctl.GetState() } == Ok(AudioSessionStateActive))
    }
    /// Lu par Windows avant le volume et la coupure.
    pub fn pic(&self) -> f32 {
        self.0.iter().filter_map(|f| unsafe { f.metre.as_ref()?.GetPeakValue().ok() }).fold(0.0, f32::max)
    }
    pub fn regler(&self, v: f32) {
        for f in &self.0 {
            let _ = unsafe { f.vol.SetMasterVolume(v, std::ptr::null()) };
        }
    }
    pub fn couper(&self, m: bool) {
        for f in &self.0 {
            let _ = unsafe { f.vol.SetMute(m, std::ptr::null()) };
        }
    }
}

/// Ce que Windows prête pour un appareil. `apps` suit l'ordre de `Appareil::apps`.
pub struct Prise {
    volume: IAudioEndpointVolume,
    metre: Option<IAudioMeterInformation>,
    gestion: Option<IAudioSessionManager2>,
    signature: Vec<String>,
    pub apps: Vec<PriseApp>,
}

impl Prise {
    pub fn volume(&self) -> Option<(f32, bool)> {
        unsafe { Some((self.volume.GetMasterVolumeLevelScalar().ok()?, self.volume.GetMute().ok()?.as_bool())) }
    }
    pub fn pic(&self) -> f32 {
        self.metre.as_ref().and_then(|m| unsafe { m.GetPeakValue().ok() }).unwrap_or(0.0)
    }
    pub fn regler(&self, v: f32) {
        let _ = unsafe { self.volume.SetMasterVolumeLevelScalar(v, std::ptr::null()) };
    }
    pub fn couper(&self, m: bool) {
        let _ = unsafe { self.volume.SetMute(m, std::ptr::null()) };
    }

    /// Les programmes de cet appareil, si leur liste a changé : (clé, numéros, système, flux).
    pub fn chercher(&mut self, chemin: fn(u32) -> Option<String>) -> Option<Vec<(String, Vec<u32>, PriseApp)>> {
        let trouvees = sessions(self.gestion.as_ref()?).ok()?;
        let signature: Vec<String> = trouvees.iter().map(|s| s.0.clone()).collect();
        if signature == self.signature {
            return None;
        }
        self.signature = signature;
        let mut v: Vec<(String, Vec<u32>, PriseApp)> = vec![];
        for (_, pid, systeme, ctl) in trouvees {
            let Ok(vol) = ctl.cast::<ISimpleAudioVolume>() else { continue };
            let metre = ctl.cast().ok();
            let cle = if systeme { SYSTEME.to_string() } else if let Some(c) = chemin(pid) { c.to_lowercase() } else { continue };
            if moteur(&cle) {
                continue;
            }
            let f = Flux { ctl, vol, metre };
            match v.iter_mut().find(|x| x.0 == cle) {
                Some(x) => {
                    x.2 .0.push(f);
                    if !x.1.contains(&pid) {
                        x.1.push(pid);
                    }
                }
                None => v.push((cle, vec![pid], PriseApp(vec![f]))),
            }
        }
        Some(v)
    }
}

/// La clé des sons de Windows, qui n'ont pas de programme.
pub const SYSTEME: &str = "*systeme";

type Session = (String, u32, bool, IAudioSessionControl2);

fn sessions(g: &IAudioSessionManager2) -> Result<Vec<Session>> {
    let mut v = vec![];
    unsafe {
        let e = g.GetSessionEnumerator()?;
        for i in 0..e.GetCount()? {
            let Ok(c) = e.GetSession(i) else { continue };
            if c.GetState().map_or(true, |s| s == AudioSessionStateExpired) {
                continue;
            }
            let Ok(c) = c.cast::<IAudioSessionControl2>() else { continue };
            let systeme = c.IsSystemSoundsSession() == S_OK;
            let pid = c.GetProcessId().unwrap_or(0);
            if pid == 0 && !systeme {
                continue;
            }
            let id = c.GetSessionInstanceIdentifier().map(prendre).unwrap_or_default();
            v.push((id, pid, systeme, c));
        }
    }
    v.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(v)
}

/// Lit un texte donné par Windows, puis le libère.
fn prendre(p: PWSTR) -> String {
    if p.is_null() {
        return String::new();
    }
    unsafe {
        let t = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as _));
        t
    }
}

pub fn chemin(pid: u32) -> Option<String> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut t, mut n) = ([0u16; 1024], 1024u32);
        let r = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(t.as_mut_ptr()), &mut n);
        let _ = CloseHandle(p);
        r.ok()?;
        Some(String::from_utf16_lossy(&t[..n as usize]))
    }
}

/// Le nom que le programme se donne (« Google Chrome »), sinon celui de son fichier.
pub fn nom_programme(chemin: &str) -> String {
    let fichier = chemin.rsplit('\\').next().unwrap_or(chemin).trim_end_matches(".exe").to_string();
    description(chemin).filter(|t| !t.trim().is_empty() && t.chars().count() < 48).map_or(fichier, |t| t.trim().to_string())
}

fn description(chemin: &str) -> Option<String> {
    unsafe {
        let c = HSTRING::from(chemin);
        let n = GetFileVersionInfoSizeW(&c, None);
        if n == 0 {
            return None;
        }
        let mut o = vec![0u8; n as usize];
        GetFileVersionInfoW(&c, None, n, o.as_mut_ptr() as _).ok()?;
        let lire = |bloc: &str| {
            let (mut p, mut l) = (std::ptr::null_mut(), 0u32);
            VerQueryValueW(o.as_ptr() as _, &HSTRING::from(bloc), &mut p, &mut l).as_bool().then_some((p, l)).filter(|x| !x.0.is_null() && x.1 > 0)
        };
        let (p, l) = lire(r"\VarFileInfo\Translation")?;
        if l < 4 {
            return None;
        }
        let (langue, page) = (*(p as *const u16), *(p as *const u16).add(1));
        let (p, l) = lire(&format!(r"\StringFileInfo\{langue:04x}{page:04x}\FileDescription"))?;
        let t = String::from_utf16_lossy(std::slice::from_raw_parts(p as *const u16, l as usize));
        Some(t.trim_end_matches('\0').to_string())
    }
}

/// Les images des programmes, gardées tant que le panneau est ouvert.
pub struct Icones {
    pub cote: i32,
    connues: HashMap<String, Option<Arc<Icone>>>,
}

impl Icones {
    pub fn new(cote: i32) -> Icones {
        Icones { cote, connues: HashMap::new() }
    }
    pub fn de(&mut self, chemin: &str, pid: u32) -> Option<Arc<Icone>> {
        let cote = self.cote;
        self.connues.entry(chemin.to_lowercase()).or_insert_with(|| du_magasin(pid, cote).or_else(|| du_fichier(chemin, cote)).map(Arc::new)).clone()
    }
}

fn du_fichier(chemin: &str, cote: i32) -> Option<Icone> {
    let mut t = [0u16; 260];
    let u: Vec<u16> = chemin.encode_utf16().collect();
    if u.len() >= 260 {
        return None;
    }
    t[..u.len()].copy_from_slice(&u);
    unsafe {
        let mut i = [HICON::default()];
        PrivateExtractIconsW(&t, 0, cote, cote, Some(&mut i), None, 0);
        if i[0].is_invalid() {
            return None;
        }
        let mut f = ICONINFO::default();
        let r = GetIconInfo(i[0], &mut f);
        let _ = DestroyIcon(i[0]);
        r.ok()?;
        let image = Icone::de_hbitmap(f.hbmColor);
        let _ = DeleteObject(f.hbmColor.into());
        let _ = DeleteObject(f.hbmMask.into());
        let mut image = image?;
        // Ces couleurs-là ne sont pas prémultipliées. Une vieille icône sans transparence est prise pleine.
        let pleine = image.px.iter().all(|p| p >> 24 == 0);
        for p in &mut image.px {
            let a = if pleine { 255 } else { *p >> 24 };
            let k = |d: u32| (((*p >> d) & 255) * a / 255) << d;
            *p = a << 24 | k(16) | k(8) | k(0);
        }
        Some(image)
    }
}

/// Les applications du Microsoft Store n'ont pas d'icône dans leur fichier : Windows la donne à part.
fn du_magasin(pid: u32, cote: i32) -> Option<Icone> {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut t, mut n) = ([0u16; 256], 256u32);
        let r = GetApplicationUserModelId(p, &mut n, Some(PWSTR(t.as_mut_ptr())));
        let _ = CloseHandle(p);
        if r != ERROR_SUCCESS || n < 2 {
            return None;
        }
        let nom = format!("shell:AppsFolder\\{}", String::from_utf16_lossy(&t[..n as usize - 1]));
        let f: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(nom), None).ok()?;
        let b: HBITMAP = f.GetImage(SIZE { cx: cote, cy: cote }, SIIGBF_ICONONLY).ok()?;
        let i = Icone::de_hbitmap(b);
        let _ = DeleteObject(b.into());
        i
    }
}

pub struct Son {
    liste: IMMDeviceEnumerator,
    pub chemin: fn(u32) -> Option<String>,
}

impl Son {
    pub fn new() -> Result<Son> {
        Ok(Son::avec(unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)? }, chemin))
    }
    /// Pour les essais : d'autres appareils que ceux du PC.
    pub fn avec(liste: IMMDeviceEnumerator, chemin: fn(u32) -> Option<String>) -> Son {
        Son { liste, chemin }
    }

    fn id_defaut(&self, entree: bool) -> Option<String> {
        unsafe { self.liste.GetDefaultAudioEndpoint(if entree { eCapture } else { eRender }, eConsole).ok()?.GetId().ok().map(prendre) }
    }

    /// Les appareils branchés : (identifiant, nom, choisi par défaut).
    pub fn noms(&self, entree: bool) -> Vec<(String, String, bool)> {
        self.branches(entree).into_iter().map(|(_, i, n, d)| (i, n, d)).collect()
    }

    fn branches(&self, entree: bool) -> Vec<(IMMDevice, String, String, bool)> {
        let defaut = self.id_defaut(entree).unwrap_or_default();
        let mut v = vec![];
        unsafe {
            let Ok(c) = self.liste.EnumAudioEndpoints(if entree { eCapture } else { eRender }, DEVICE_STATE_ACTIVE) else { return v };
            for i in 0..c.GetCount().unwrap_or(0) {
                let Ok(d) = c.Item(i) else { continue };
                let Ok(id) = d.GetId().map(prendre) else { continue };
                let nom = nom(&d).unwrap_or_else(|| crate::langue::t("Appareil sans nom").into());
                let choisi = id == defaut;
                v.push((d, id, nom, choisi));
            }
        }
        v.sort_by_key(|x| (!x.3, x.2.to_lowercase()));
        v
    }

    /// Toutes les sorties, celle par défaut d'abord, puis le micro par défaut. Sans leurs programmes.
    pub fn ouvrir(&self) -> Vec<(Appareil, Prise)> {
        let mut v = vec![];
        let entrees = self.branches(true).into_iter().filter(|x| x.3).map(|x| (true, x));
        for (entree, (d, id, nom, _)) in self.branches(false).into_iter().map(|x| (false, x)).chain(entrees) {
            unsafe {
                let Ok(volume) = d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None) else { continue };
                let gestion = if entree { None } else { d.Activate(CLSCTX_ALL, None).ok() };
                let p = Prise { volume, metre: d.Activate(CLSCTX_ALL, None).ok(), gestion, signature: vec![], apps: vec![] };
                let (vol, muet) = p.volume().unwrap_or((0.0, false));
                v.push((Appareil { id, forme: forme(&d), nom, entree, vol, muet, ..Default::default() }, p));
            }
        }
        v
    }

    pub fn volume_defaut(&self) -> Option<(IAudioEndpointVolume, String)> {
        unsafe {
            let d = self.liste.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
            Some((d.Activate(CLSCTX_ALL, None).ok()?, nom(&d)?))
        }
    }

    pub fn suivre(&self, c: &IMMNotificationClient) {
        let _ = unsafe { self.liste.RegisterEndpointNotificationCallback(c) };
    }
}

fn nom(d: &IMMDevice) -> Option<String> {
    unsafe {
        let p = d.OpenPropertyStore(STGM_READ).ok()?;
        let v = p.GetValue(&PKEY_Device_FriendlyName).ok()?;
        PropVariantToStringAlloc(&v).ok().map(prendre).filter(|t| !t.is_empty())
    }
}

/// 0 enceintes, 1 casque, 2 casque avec micro, 3 écran ou téléviseur.
#[allow(non_upper_case_globals)]
fn forme(d: &IMMDevice) -> usize {
    let f = unsafe { d.OpenPropertyStore(STGM_READ).and_then(|p| p.GetValue(&PKEY_AudioEndpoint_FormFactor)).map_or(1, |v| PropVariantToUInt32WithDefault(&v, 1)) };
    match EndpointFormFactor(f as i32) {
        Headphones => 1,
        Headset => 2,
        DigitalAudioDisplayDevice => 3,
        // Beaucoup de casques sans fil se déclarent comme des enceintes : leur nom les trahit.
        _ if nom(d).is_some_and(|n| ["cloud", "casque", "headset", "headphone", "écouteur", "buds", "airpods"].iter().any(|m| n.to_lowercase().contains(m))) => 2,
        _ => 0,
    }
}

// ---- Choisir l'appareil par défaut : Windows n'a pas de fonction publique, tous les mélangeurs passent par celle-ci.

#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    unsafe fn r1(&self) -> HRESULT;
    unsafe fn r2(&self) -> HRESULT;
    unsafe fn r3(&self) -> HRESULT;
    unsafe fn r4(&self) -> HRESULT;
    unsafe fn r5(&self) -> HRESULT;
    unsafe fn r6(&self) -> HRESULT;
    unsafe fn r7(&self) -> HRESULT;
    unsafe fn r8(&self) -> HRESULT;
    unsafe fn r9(&self) -> HRESULT;
    unsafe fn r10(&self) -> HRESULT;
    unsafe fn definir(&self, id: PCWSTR, role: i32) -> HRESULT;
}

pub fn choisir(id: &str) {
    let classe = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
    unsafe {
        if let Ok(p) = CoCreateInstance::<_, IPolicyConfig>(&classe, None, CLSCTX_ALL) {
            let id = HSTRING::from(id);
            for role in 0..3 {
                let _ = p.definir(PCWSTR(id.as_ptr()), role);
            }
        }
    }
}

// ---- La sortie de chaque application : la même porte que les réglages de Windows, elle non plus pas publique.

#[interface("ab3d4648-e242-459f-b02f-541c70306324")]
unsafe trait IAudioPolicyConfig: IUnknown {
    unsafe fn s1(&self) -> HRESULT;
    unsafe fn s2(&self) -> HRESULT;
    unsafe fn s3(&self) -> HRESULT;
    unsafe fn s4(&self) -> HRESULT;
    unsafe fn s5(&self) -> HRESULT;
    unsafe fn s6(&self) -> HRESULT;
    unsafe fn s7(&self) -> HRESULT;
    unsafe fn s8(&self) -> HRESULT;
    unsafe fn s9(&self) -> HRESULT;
    unsafe fn s10(&self) -> HRESULT;
    unsafe fn s11(&self) -> HRESULT;
    unsafe fn s12(&self) -> HRESULT;
    unsafe fn s13(&self) -> HRESULT;
    unsafe fn s14(&self) -> HRESULT;
    unsafe fn s15(&self) -> HRESULT;
    unsafe fn s16(&self) -> HRESULT;
    unsafe fn s17(&self) -> HRESULT;
    unsafe fn s18(&self) -> HRESULT;
    unsafe fn s19(&self) -> HRESULT;
    unsafe fn s20(&self) -> HRESULT;
    unsafe fn s21(&self) -> HRESULT;
    unsafe fn s22(&self) -> HRESULT;
    unsafe fn ecrire(&self, pid: u32, sens: i32, role: i32, id: *mut std::ffi::c_void) -> HRESULT;
    unsafe fn lire(&self, pid: u32, sens: i32, role: i32, id: *mut HSTRING) -> HRESULT;
}

const AVANT: &str = r"\\?\SWD#MMDEVAPI#";

pub struct Routes(Option<IAudioPolicyConfig>);

impl Routes {
    pub fn new() -> Routes {
        Routes(unsafe { RoGetActivationFactory(h!("Windows.Media.Internal.AudioPolicyConfig")).ok() })
    }

    /// L'appareil imposé à ce programme, ou rien s'il suit celui par défaut.
    pub fn lire(&self, pid: u32, entree: bool) -> Option<String> {
        let mut t = HSTRING::new();
        unsafe { self.0.as_ref()?.lire(pid, entree as i32, eMultimedia.0, &mut t).ok().ok()? };
        let t = t.to_string();
        let t = t.strip_prefix(AVANT)?;
        Some(t.rsplit_once('#').map_or(t, |x| x.0).to_string())
    }

    /// Impose un appareil à ces programmes, ou les rend à celui par défaut. Faux si Windows a refusé.
    pub fn ecrire(&self, pids: &[u32], entree: bool, id: Option<&str>) -> bool {
        let Some(p) = &self.0 else { return false };
        let fin = if entree { "{2eef81be-33fa-4800-9670-1cd474972c3f}" } else { "{e6327cad-dcec-4949-ae8a-991e976a79d2}" };
        let t = HSTRING::from(id.map_or(String::new(), |i| format!("{AVANT}{i}#{fin}")));
        let mut bon = true;
        for pid in pids {
            for role in [eMultimedia, eConsole] {
                bon &= unsafe { p.ecrire(*pid, entree as i32, role.0, std::mem::transmute_copy(&t)) }.is_ok();
            }
        }
        bon
    }

    pub fn marche(&self) -> bool {
        self.0.is_some()
    }
}

// ---- Windows prévient quand le volume ou l'appareil par défaut change. Appelé depuis un autre fil : on poste, c'est tout.

#[implement(IAudioEndpointVolumeCallback, IMMNotificationClient)]
pub struct Veilleur {
    pub fenetre: isize,
    pub volume: u32,
    pub appareils: u32,
}

/// Un avis de volume est déjà en route : pendant qu'on glisse, Windows en envoie des centaines par seconde.
pub static VOLUME_DIT: AtomicBool = AtomicBool::new(false);

impl Veilleur {
    fn dire(&self, m: u32) {
        let _ = unsafe { PostMessageW(Some(HWND(self.fenetre as _)), m, WPARAM(0), LPARAM(0)) };
    }
}

impl IAudioEndpointVolumeCallback_Impl for Veilleur_Impl {
    fn OnNotify(&self, _: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> Result<()> {
        if !VOLUME_DIT.swap(true, SeqCst) {
            self.dire(self.volume);
        }
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Veilleur_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.dire(self.appareils);
        Ok(())
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        Ok(())
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.dire(self.appareils);
        Ok(())
    }
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
