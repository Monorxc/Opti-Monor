//! Ce qui parle aux pilotes AMD (ADLX) et NVIDIA (NVAPI) : lire et changer leurs réglages, et les résolutions sur mesure des cartes AMD.
//! Le même code sert à l'application (gpu.rs) et à `Carte.exe`, le petit programme de la version normale (Rust/carte).
use std::ffi::c_void;
use windows::core::*;
use windows::Win32::System::LibraryLoader::*;

/// Ce qui est demandé, ou pourquoi ça n'a pas marché, à dire à la personne.
pub type Rendu<T> = std::result::Result<T, String>;

/// Un réglage, comme le pilote le donne.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reglage {
    pub cle: String,
    pub possible: bool,
    /// 0 ou 1 pour un interrupteur, sinon la valeur du menu.
    pub valeur: i64,
    pub mini: i64,
    pub maxi: i64,
}
/// Une résolution sur mesure : largeur, hauteur, fréquence.
pub type Taille = (i32, i32, i32);

/// Les minutages d'une image envoyée à l'écran, comme le pilote les attend. Même ordre que `ADLX_CustomResolution`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Minutage {
    pub largeur: i32,
    pub hauteur: i32,
    pub frequence: i32,
    pub entrelace: i32,
    /// 1 : CVT-RB, la norme des écrans plats.
    pub norme: i32,
    /// En kHz.
    pub horloge: i32,
    pub options: i32,
    pub total_h: i32,
    pub total_v: i32,
    pub visible_h: i32,
    pub visible_v: i32,
    pub avant_h: i32,
    pub avant_v: i32,
    pub synchro_h: i32,
    pub synchro_v: i32,
    pub polarite_h: i32,
    pub polarite_v: i32,
}
/// La norme CVT-RB de VESA : l'horloge et les marges pour cette taille et cette fréquence.
pub fn calculer(largeur: i32, hauteur: i32, frequence: i32) -> Minutage {
    let format = |l: i32, h: i32| hauteur * l % h == 0 && (hauteur * l / h - largeur).abs() < 8;
    // La norme reconnaît les formats courants à cette valeur.
    let synchro = match () {
        _ if format(4, 3) => 4,
        _ if format(16, 9) => 5,
        _ if format(16, 10) => 6,
        _ if format(5, 4) || format(15, 9) => 7,
        _ => 10,
    };
    // La durée d'une ligne, en microsecondes.
    let ligne = (1_000_000.0 / frequence as f64 - 460.0) / hauteur as f64;
    let vide = ((460.0 / ligne) as i32 + 1).max(3 + synchro + 6);
    let (total_h, total_v) = (largeur + 160, hauteur + vide);
    let horloge = (frequence as i64 * total_v as i64 * total_h as i64 / 250_000) as i32 * 250;
    Minutage { largeur, hauteur, frequence, norme: 1, horloge, total_h, total_v, visible_h: largeur, visible_v: hauteur, avant_h: 48, avant_v: 3, synchro_h: 32, synchro_v: synchro, polarite_v: 1, ..Default::default() }
}

type Objet = *mut c_void;
/// Le pilote de la carte, cherché seulement dans System32 : jamais un fichier du même nom posé ailleurs.
fn bibliotheque(nom: PCWSTR) -> Rendu<windows::Win32::Foundation::HMODULE> {
    unsafe { LoadLibraryExW(nom, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.map_err(|_| "Le pilote de la carte graphique n'est pas installé, ou il est trop ancien.".to_string())
}
const TROP_ANCIEN: &str = "Le pilote de la carte graphique est trop ancien.";

/// Les objets ADLX sont des interfaces C++ : on appelle leurs fonctions par leur rang dans la table.
pub mod adlx {
    use super::*;

    macro_rules! appel {
        ($o:expr, $rang:expr, ($($t:ty),*) -> $r:ty $(, $a:expr)*) => {{
            let o: Objet = $o;
            let f: unsafe extern "system" fn(Objet $(, $t)*) -> $r = std::mem::transmute(*(*(o as *const *const *const c_void)).add($rang));
            f(o $(, $a)*)
        }};
    }
    /// Un objet du pilote, rendu quand on n'en a plus besoin.
    struct Ob(Objet);
    impl Drop for Ob {
        fn drop(&mut self) {
            unsafe { appel!(self.0, 1, () -> i32) };
        }
    }
    fn ok(code: i32) -> bool {
        (0..=2).contains(&code) // réussi, déjà activé, déjà démarré
    }
    fn verifier(code: i32, quoi: &str) -> Rendu<()> {
        if ok(code) { Ok(()) } else { Err(format!("Le pilote AMD a refusé : {quoi} (code {code}).")) }
    }
    fn garder(code: i32, r: Objet) -> std::result::Result<Ob, i32> {
        if ok(code) && !r.is_null() { Ok(Ob(r)) } else { Err(code) }
    }
    /// Un objet demandé à un autre, seul, puis pour une carte ou un écran, puis par son numéro.
    unsafe fn objet(o: Objet, rang: usize) -> std::result::Result<Ob, i32> {
        let mut r: Objet = std::ptr::null_mut();
        let code = unsafe { appel!(o, rang, (*mut Objet) -> i32, &mut r) };
        garder(code, r)
    }
    unsafe fn objet_de(o: Objet, rang: usize, de: &Ob) -> std::result::Result<Ob, i32> {
        let mut r: Objet = std::ptr::null_mut();
        let code = unsafe { appel!(o, rang, (Objet, *mut Objet) -> i32, de.0, &mut r) };
        garder(code, r)
    }
    unsafe fn chacun(l: &Ob) -> Vec<Ob> {
        let un = |i: u32| unsafe {
            let mut r: Objet = std::ptr::null_mut();
            let code = appel!(l.0, 11, (u32, *mut Objet) -> i32, i, &mut r);
            garder(code, r).ok()
        };
        (0..unsafe { appel!(l.0, 3, () -> u32) }).filter_map(un).collect()
    }
    unsafe fn oui(o: &Ob, rang: usize) -> bool {
        let mut b = 0u8;
        ok(unsafe { appel!(o.0, rang, (*mut u8) -> i32, &mut b) }) && b != 0
    }
    unsafe fn entier(o: &Ob, rang: usize) -> Option<i32> {
        let mut v = 0;
        ok(unsafe { appel!(o.0, rang, (*mut i32) -> i32, &mut v) }).then_some(v)
    }

    /// ADLX, ouvert le temps d'une demande. Tout ce qu'il a donné doit être rendu avant lui.
    struct Systeme(Objet, unsafe extern "C" fn() -> i32);
    impl Drop for Systeme {
        fn drop(&mut self) {
            unsafe { (self.1)() };
        }
    }
    fn ouvrir() -> Rendu<Systeme> {
        unsafe {
            let m = bibliotheque(w!("amdadlx64.dll"))?;
            let chercher = |nom| GetProcAddress(m, nom).ok_or_else(|| TROP_ANCIEN.to_string());
            let version: unsafe extern "C" fn(*mut u64) -> i32 = std::mem::transmute(chercher(s!("ADLXQueryFullVersion"))?);
            let ouvrir: unsafe extern "C" fn(u64, *mut Objet) -> i32 = std::mem::transmute(chercher(s!("ADLXInitialize"))?);
            let fermer: unsafe extern "C" fn() -> i32 = std::mem::transmute(chercher(s!("ADLXTerminate"))?);
            let (mut v, mut o) = (0u64, std::ptr::null_mut());
            verifier(version(&mut v), "version")?;
            verifier(ouvrir(v, &mut o), "ouverture")?;
            Ok(Systeme(o, fermer))
        }
    }

    // ----------------------------------------------------- Réglages 3D ------

    struct Genre {
        cle: &'static str,
        /// Sa place dans les services, et celle de sa fonction qui écrit.
        rang: usize,
        ecrire: usize,
        /// Il se demande pour une carte.
        carte: bool,
        /// Seulement dans les pilotes récents.
        recent: bool,
    }
    const fn genre(cle: &'static str, rang: usize, ecrire: usize, carte: bool, recent: bool) -> Genre {
        Genre { cle, rang, ecrire, carte, recent }
    }
    const TOUS: [Genre; 9] = [
        genre("AntiLag", 3, 5, true, false),
        genre("FluidMotion", 17, 5, false, true),
        genre("SuperResolution", 14, 5, false, false),
        genre("Nettete", 6, 7, true, false),
        genre("Boost", 5, 7, true, false),
        genre("Chill", 4, 8, true, false),
        genre("SynchroAmelioree", 7, 5, true, false),
        genre("Verticale", 8, 6, true, false),
        genre("LimiteFps", 9, 7, true, false),
    ];
    /// Les services 3D (et ceux des pilotes récents), sur la carte dédiée qui a le plus de mémoire.
    struct Services {
        recents: Option<Ob>,
        services: Ob,
        carte: Ob,
        _systeme: Systeme,
    }
    fn services() -> Rendu<Services> {
        unsafe {
            let s = ouvrir()?;
            let liste = objet(s.0, 1).map_err(|c| verifier(c, "liste des cartes").err().unwrap_or_default())?;
            // Le genre 2 : une carte dédiée. À égalité, la première.
            let score = |c: &Ob| (entier(c, 5) == Some(2), entier(c, 11).unwrap_or(0) as u32);
            let mut carte: Option<((bool, u32), Ob)> = None;
            for c in chacun(&liste) {
                let n = score(&c);
                if carte.as_ref().is_none_or(|x| n > x.0) {
                    carte = Some((n, c));
                }
            }
            let carte = carte.ok_or("Le pilote AMD ne voit aucune carte.")?.1;
            let services = objet(s.0, 7).map_err(|c| verifier(c, "réglages 3D").err().unwrap_or_default())?;
            let mut r: Objet = std::ptr::null_mut();
            let code = appel!(services.0, 2, (PCWSTR, *mut Objet) -> i32, w!("IADLX3DSettingsServices1"), &mut r);
            Ok(Services { recents: garder(code, r).ok(), services, carte, _systeme: s })
        }
    }
    fn trouver(g: &Genre, s: &Services) -> Option<Ob> {
        let source = if g.recent { s.recents.as_ref()? } else { &s.services };
        unsafe { if g.carte { objet_de(source.0, g.rang, &s.carte) } else { objet(source.0, g.rang) } }.ok()
    }
    pub fn lire() -> Rendu<Vec<Reglage>> {
        let s = services()?;
        let un = |g: &Genre| unsafe {
            let mut r = Reglage { cle: g.cle.into(), ..Default::default() };
            let Some(o) = trouver(g, &s).filter(|o| oui(o, 3)) else { return r };
            r.possible = true;
            if g.cle == "Verticale" {
                let v = entier(&o, 5);
                (r.possible, r.valeur) = (v.is_some(), v.unwrap_or(0) as i64);
                return r;
            }
            let actif = oui(&o, 4);
            r.valeur = actif as i64;
            if g.cle == "LimiteFps" {
                let mut p = [0i32; 3]; // du plus petit au plus grand, et le pas
                appel!(o.0, 5, (*mut [i32; 3]) -> i32, &mut p);
                (r.mini, r.maxi) = (p[0] as i64, p[1] as i64);
                if let Some(v) = entier(&o, 6).filter(|_| actif) {
                    r.valeur = v as i64;
                }
            }
            r
        };
        Ok(TOUS.iter().map(un).collect())
    }
    pub fn regler(cle: &str, valeur: i32) -> Rendu<()> {
        let g = TOUS.iter().find(|g| g.cle == cle).ok_or_else(|| format!("Réglage inconnu : {cle}"))?;
        let s = services()?;
        let o = trouver(g, &s).ok_or("Ce réglage n'existe pas sur cette carte.")?;
        unsafe {
            if cle == "Verticale" {
                return verifier(appel!(o.0, g.ecrire, (i32) -> i32, valeur), cle);
            }
            verifier(appel!(o.0, g.ecrire, (u8) -> i32, (valeur != 0) as u8), cle)?;
            if cle == "LimiteFps" && valeur != 0 {
                verifier(appel!(o.0, 8, (i32) -> i32, valeur), cle)?;
            }
        }
        Ok(())
    }

    // ------------------------------------------- Résolutions sur mesure ------

    /// Ouvre ce que le pilote propose pour cet écran, le temps de l'action. Deux moniteurs identiques ont le même EDID : tous les deux sont servis.
    fn pour_ecran(edid: &str, action: &mut dyn FnMut(&Ob) -> Rendu<()>) -> Rendu<()> {
        let (mut vu, mut possible) = (false, false);
        unsafe {
            let s = ouvrir()?;
            let services = objet(s.0, 3).map_err(|c| verifier(c, "écrans").err().unwrap_or_default())?;
            let ecrans = objet(services.0, 4).map_err(|c| verifier(c, "liste des écrans").err().unwrap_or_default())?;
            for ecran in chacun(&ecrans) {
                let mut texte = PCSTR::null();
                if !ok(appel!(ecran.0, 7, (*mut PCSTR) -> i32, &mut texte)) || texte.is_null() || !meme(&String::from_utf8_lossy(texte.as_bytes()), edid) {
                    continue;
                }
                vu = true;
                let Some(sur) = objet_de(services.0, 18, &ecran).ok().filter(|x| oui(x, 3)) else { continue };
                possible = true;
                action(&sur)?;
            }
        }
        match (vu, possible) {
            (false, _) => Err("Le pilote AMD ne reconnaît pas cet écran.".into()),
            (_, false) => Err("Le pilote AMD ne permet pas de résolution sur mesure sur cet écran.".into()),
            _ => Ok(()),
        }
    }
    /// Le pilote peut écrire l'EDID avec des espaces, et n'en donner que le premier bloc (128 octets).
    pub fn meme(un: &str, deux: &str) -> bool {
        let net = |s: &str| s.replace("0x", "").chars().filter(|c| !matches!(c, ' ' | '-' | ',')).collect::<String>().to_uppercase();
        let (a, b) = (net(un), net(deux));
        a.get(..256).is_some_and(|a| b.get(..256) == Some(a))
    }
    unsafe fn minutage(r: &Ob) -> Option<Minutage> {
        let mut m = Minutage::default();
        ok(unsafe { appel!(r.0, 3, (*mut Minutage) -> i32, &mut m) }).then_some(m)
    }
    pub fn resolutions(edid: &str) -> Rendu<Vec<Minutage>> {
        let mut toutes: Vec<Minutage> = vec![];
        pour_ecran(edid, &mut |sur| unsafe {
            for r in objet(sur.0, 4).iter().flat_map(|l| chacun(l)) {
                toutes.extend(minutage(&r).filter(|m| !toutes.contains(m)));
            }
            Ok(())
        })?;
        Ok(toutes)
    }
    fn en_cours(sur: &Ob) -> Rendu<Ob> {
        unsafe { objet(sur.0, 5) }.map_err(|c| verifier(c, "résolution en cours").err().unwrap_or_default())
    }
    /// Ce que le pilote envoie en ce moment : sert à vérifier que la lecture tombe juste.
    #[cfg(test)]
    pub fn actuelle(edid: &str) -> Rendu<Minutage> {
        let mut m = Minutage::default();
        pour_ecran(edid, &mut |sur| {
            m = unsafe { minutage(&en_cours(sur)?) }.unwrap_or_default();
            Ok(())
        })?;
        Ok(m)
    }
    pub fn creer(edid: &str, (l, h, hz): Taille) -> Rendu<()> {
        pour_ecran(edid, &mut |sur| {
            let r = en_cours(sur)?;
            unsafe {
                verifier(appel!(r.0, 4, (Minutage) -> i32, calculer(l, h, hz)), "ces dimensions")?;
                verifier(appel!(sur.0, 6, (Objet) -> i32, r.0), &format!("{l} × {h} à {hz} Hz"))
            }
        })
    }
    pub fn enlever(edid: &str, t: Taille) -> Rendu<()> {
        let mut trouvee = false;
        pour_ecran(edid, &mut |sur| unsafe {
            for r in objet(sur.0, 4).iter().flat_map(|l| chacun(l)) {
                if minutage(&r).is_some_and(|m| (m.largeur, m.hauteur, m.frequence) == t) {
                    trouvee = true;
                    verifier(appel!(sur.0, 7, (Objet) -> i32, r.0), "enlever cette résolution")?;
                }
            }
            Ok(())
        })?;
        if trouvee { Ok(()) } else { Err("Cette résolution n'est plus dans le pilote.".into()) }
    }
}

pub mod nvapi {
    use super::*;

    /// La fiche d'un réglage, telle que le pilote la veut : sa taille et sa version, puis des nombres à des places fixes.
    const TAILLE: usize = 12320;
    const VERSION: u32 = 0x0001_3020;
    const PLACE_ID: usize = 4100;
    const PLACE_TYPE: usize = 4104;
    const PLACE_VALEUR: usize = 8220;
    /// Jamais réglé : il vaut sa valeur d'origine.
    const ABSENT: i32 = -160;

    /// Clé, numéro chez NVIDIA, valeur d'origine, plus grande valeur.
    pub const TOUS: [(&str, u32, i32, i64); 5] = [
        ("Latence", 0x007B_A09E, 0, 0),
        ("Alimentation", 0x1057_EB71, 5, 0),
        ("Verticale", 0x00A8_79CF, 0x6092_5292, 0),
        ("LimiteFps", 0x1083_5002, 0, 1000),
        ("Textures", 0x00CE_2691, 0, 0),
    ];
    type Trouver = unsafe extern "C" fn(u32) -> *const c_void;
    type Simple = unsafe extern "C" fn() -> i32;
    type Session = unsafe extern "C" fn(Objet) -> i32;

    fn verifier(code: i32) -> Rendu<()> {
        match code {
            0 => Ok(()),
            -137 => Err("Le pilote NVIDIA demande les droits administrateur pour ce réglage.".into()),
            _ => Err(format!("Le pilote NVIDIA a refusé (code {code}).")),
        }
    }
    struct Bloc(Vec<u8>);
    impl Bloc {
        fn nouveau() -> Bloc {
            let mut b = Bloc(vec![0; TAILLE]);
            b.mettre(0, VERSION);
            b
        }
        fn mettre(&mut self, ou: usize, v: u32) {
            self.0[ou..ou + 4].copy_from_slice(&v.to_le_bytes());
        }
        fn mot(&self, ou: usize) -> u32 {
            u32::from_le_bytes(self.0[ou..ou + 4].try_into().unwrap_or_default())
        }
    }
    /// NVAPI, ouvert le temps d'une demande sur le profil général.
    struct Pilote {
        trouver: Trouver,
        session: Objet,
        profil: Objet,
    }
    impl Drop for Pilote {
        fn drop(&mut self) {
            unsafe {
                if !self.session.is_null() {
                    if let Ok(p) = self.f(0xdad9_cff8) {
                        std::mem::transmute::<*const c_void, Session>(p)(self.session);
                    }
                }
                if let Ok(p) = self.f(0xd22b_dd7e) {
                    std::mem::transmute::<*const c_void, Simple>(p)();
                }
            }
        }
    }
    impl Pilote {
        fn f(&self, id: u32) -> Rendu<*const c_void> {
            let p = unsafe { (self.trouver)(id) };
            if p.is_null() { Err("Ce pilote NVIDIA ne propose pas cette fonction.".into()) } else { Ok(p) }
        }
        fn ouvrir() -> Rendu<Pilote> {
            unsafe {
                let m = bibliotheque(w!("nvapi64.dll"))?;
                let trouver: Trouver = std::mem::transmute(GetProcAddress(m, s!("nvapi_QueryInterface")).ok_or(TROP_ANCIEN)?);
                let mut p = Pilote { trouver, session: std::ptr::null_mut(), profil: std::ptr::null_mut() };
                verifier(std::mem::transmute::<*const c_void, Simple>(p.f(0x0150_e828)?)())?;
                let creer: unsafe extern "C" fn(*mut Objet) -> i32 = std::mem::transmute(p.f(0x0694_d52e)?);
                verifier(creer(&mut p.session))?;
                verifier(std::mem::transmute::<*const c_void, Session>(p.f(0x375d_bd6b)?)(p.session))?;
                let general: unsafe extern "C" fn(Objet, *mut Objet) -> i32 = std::mem::transmute(p.f(0x617b_ff9f)?);
                verifier(general(p.session, &mut p.profil))?;
                Ok(p)
            }
        }
        /// Vérifie que le pilote a bien répondu sur le réglage demandé, avec un nombre : sinon rien n'est montré ni changé.
        fn lire(&self, id: u32, defaut: i32) -> Rendu<Option<i32>> {
            let mut b = Bloc::nouveau();
            let f: unsafe extern "C" fn(Objet, Objet, u32, *mut u8) -> i32 = unsafe { std::mem::transmute(self.f(0x73bf_8338)?) };
            Ok(match unsafe { f(self.session, self.profil, id, b.0.as_mut_ptr()) } {
                ABSENT => Some(defaut),
                0 if b.mot(PLACE_ID) == id && b.mot(PLACE_TYPE) == 0 => Some(b.mot(PLACE_VALEUR) as i32),
                _ => None,
            })
        }
    }
    pub fn lire() -> Rendu<Vec<Reglage>> {
        let p = Pilote::ouvrir()?;
        TOUS.iter()
            .map(|(cle, id, defaut, maxi)| {
                let v = p.lire(*id, *defaut)?;
                Ok(Reglage { cle: cle.to_string(), possible: v.is_some(), valeur: v.unwrap_or(*defaut) as i64, mini: 20, maxi: *maxi })
            })
            .collect()
    }
    pub fn regler(cle: &str, valeur: i32) -> Rendu<()> {
        let (_, id, defaut, _) = *TOUS.iter().find(|r| r.0 == cle).ok_or_else(|| format!("Réglage inconnu : {cle}"))?;
        let p = Pilote::ouvrir()?;
        if p.lire(id, defaut)?.is_none() {
            return Err("Le pilote NVIDIA n'a pas reconnu ce réglage : rien n'a été changé.".into());
        }
        let mut b = Bloc::nouveau();
        b.mettre(PLACE_ID, id);
        b.mettre(PLACE_VALEUR, valeur as u32);
        unsafe {
            let ecrire: unsafe extern "C" fn(Objet, Objet, *mut u8) -> i32 = std::mem::transmute(p.f(0x577d_d202)?);
            verifier(ecrire(p.session, p.profil, b.0.as_mut_ptr()))?;
            if p.lire(id, defaut)? != Some(valeur) {
                return Err("Le pilote NVIDIA n'a pas gardé ce réglage.".into());
            }
            // Enregistre.
            verifier(std::mem::transmute::<*const c_void, Session>(p.f(0xfcbc_7e14)?)(p.session))
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn la_norme() {
        // Les valeurs publiées par VESA pour CVT-RB.
        let m = calculer(1920, 1080, 60);
        assert_eq!((m.horloge, m.total_h, m.total_v, m.synchro_v, m.avant_h, m.avant_v, m.synchro_h), (138_500, 2080, 1111, 5, 48, 3, 32));
        let m = calculer(2560, 1440, 60);
        assert_eq!((m.horloge, m.total_h, m.total_v), (241_500, 2720, 1481));
        let m = calculer(1680, 1050, 60);
        assert_eq!((m.horloge, m.total_v, m.synchro_v), (119_000, 1080, 6));
        assert_eq!((calculer(1280, 1024, 60).synchro_v, calculer(1024, 768, 60).synchro_v, calculer(1720, 1080, 144).synchro_v), (7, 4, 10));
        assert_eq!(size_of::<Minutage>(), 68);
    }
    #[test]
    fn deux_edid() {
        let a: String = (0..128).map(|i| format!("{i:02X}")).collect();
        let b: String = (0..128).map(|i| format!("0x{i:02x}, ")).collect();
        assert!(adlx::meme(&a, &b) && adlx::meme(&format!("{a}FFFF"), &a));
        assert!(!adlx::meme(&a[..200], &a[..200]) && !adlx::meme(&a, &a.replace("7F", "7E")));
    }
    #[test]
    fn les_reglages_nvidia() {
        assert_eq!(nvapi::TOUS.len(), 5);
    }
}
