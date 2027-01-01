//! Le moteur JavaScript de Windows (chakra.dll), juste ce qu'il faut pour les pilotes de Battery Hub. Il n'est chargé que si un de leurs appareils est branché, et ne sert que depuis un seul fil.
use crate::base::{large, p};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use windows::core::{w, PCSTR, PCWSTR};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};

type Val = *mut c_void;
type Fonction = unsafe extern "system" fn(Val, bool, *const Val, u16, *mut c_void) -> Val;
type Suite = unsafe extern "system" fn(Val, *mut c_void);

macro_rules! chakra {
    ($($nom:ident($($t:ty),*);)*) => {
        #[allow(non_snake_case)]
        struct Api { $($nom: unsafe extern "system" fn($($t),*) -> i32,)* }
        impl Api {
            /// `None` : ce Windows n'a plus ce moteur.
            fn charger() -> Option<Api> {
                unsafe {
                    let m = LoadLibraryExW(w!("chakra.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
                    let f = |nom: PCSTR| GetProcAddress(m, nom);
                    Some(Api { $($nom: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "system" fn($($t),*) -> i32>(f(PCSTR(concat!(stringify!($nom), "\0").as_ptr()))?),)* })
                }
            }
        }
    };
}
chakra! {
    JsCreateRuntime(i32, *mut c_void, *mut Val);
    JsDisposeRuntime(Val);
    JsCreateContext(Val, *mut Val);
    JsSetCurrentContext(Val);
    JsRunScript(PCWSTR, usize, PCWSTR, *mut Val);
    JsGetGlobalObject(*mut Val);
    JsGetUndefinedValue(*mut Val);
    JsCreateObject(*mut Val);
    JsCreateFunction(Fonction, *mut c_void, *mut Val);
    JsGetPropertyIdFromName(PCWSTR, *mut Val);
    JsSetProperty(Val, Val, Val, bool);
    JsGetProperty(Val, Val, *mut Val);
    JsCallFunction(Val, *const Val, u16, *mut Val);
    JsPointerToString(*const u16, usize, *mut Val);
    JsStringToPointer(Val, *mut *const u16, *mut usize);
    JsConvertValueToString(Val, *mut Val);
    JsConvertValueToNumber(Val, *mut Val);
    JsNumberToDouble(Val, *mut f64);
    JsDoubleToNumber(f64, *mut Val);
    JsBoolToBoolean(bool, *mut Val);
    JsGetAndClearException(*mut Val);
    JsSetPromiseContinuationCallback(Suite, *mut c_void);
    JsAddRef(Val, *mut u32);
    JsRelease(Val, *mut u32);
}
fn api() -> Option<&'static Api> {
    static API: std::sync::OnceLock<Option<Api>> = std::sync::OnceLock::new();
    API.get_or_init(Api::charger).as_ref()
}

/// Ce qu'une de nos fonctions rend à JavaScript.
pub enum Rendu {
    Rien,
    Oui(bool),
    Nombre(i32),
    /// Un caractère par octet.
    Octets(Vec<u8>),
}
/// Ce que JavaScript donne à une de nos fonctions.
pub struct Donnes<'a> {
    a: &'static Api,
    v: &'a [Val],
}
impl Donnes<'_> {
    fn unites(&self, i: usize) -> Vec<u16> {
        self.v.get(i + 1).map_or(vec![], |v| self.a.texte(*v))
    }
    pub fn texte(&self, i: usize) -> String {
        String::from_utf16_lossy(&self.unites(i))
    }
    pub fn octets(&self, i: usize) -> Vec<u8> {
        self.unites(i).iter().map(|c| *c as u8).collect()
    }
    pub fn nombre(&self, i: usize) -> i32 {
        let Some(v) = self.v.get(i + 1) else { return 0 };
        let (mut n, mut d) = (std::ptr::null_mut(), 0.0);
        unsafe { if (self.a.JsConvertValueToNumber)(*v, &mut n) == 0 && (self.a.JsNumberToDouble)(n, &mut d) == 0 { d as i32 } else { 0 } }
    }
}
type Geste = Box<dyn Fn(&Donnes) -> Rendu>;
struct Pont {
    a: &'static Api,
    rien: Val,
    geste: Geste,
}
/// Aucune erreur de notre côté ne traverse Chakra.
unsafe extern "system" fn passer(_: Val, _: bool, arguments: *const Val, combien: u16, etat: *mut c_void) -> Val {
    let pont = &*(etat as *const Pont);
    let d = Donnes { a: pont.a, v: if arguments.is_null() { &[] } else { std::slice::from_raw_parts(arguments, combien as usize) } };
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (pont.geste)(&d))).unwrap_or(Rendu::Rien);
    let mut v = pont.rien;
    match r {
        Rendu::Rien => 0,
        Rendu::Oui(b) => (pont.a.JsBoolToBoolean)(b, &mut v),
        Rendu::Nombre(n) => (pont.a.JsDoubleToNumber)(n as f64, &mut v),
        Rendu::Octets(o) => {
            let t: Vec<u16> = o.into_iter().map(|o| o as u16).collect();
            (pont.a.JsPointerToString)(t.as_ptr(), t.len(), &mut v)
        }
    };
    v
}
unsafe extern "system" fn retenir(tache: Val, etat: *mut c_void) {
    let taches = &*(etat as *const RefCell<VecDeque<Val>>);
    if let Some(a) = api() {
        (a.JsAddRef)(tache, &mut 0);
        taches.borrow_mut().push_back(tache);
    }
}
impl Api {
    fn texte(&self, v: Val) -> Vec<u16> {
        let (mut t, mut p, mut n) = (std::ptr::null_mut(), std::ptr::null(), 0);
        unsafe {
            if (self.JsConvertValueToString)(v, &mut t) == 0 && (self.JsStringToPointer)(t, &mut p, &mut n) == 0 && !p.is_null() { std::slice::from_raw_parts(p, n).to_vec() } else { vec![] }
        }
    }
    fn verifier(&self, code: i32) -> Result<(), String> {
        if code == 0 {
            return Ok(());
        }
        let mut e = std::ptr::null_mut();
        // Une erreur dans le script, en le lisant ou en le lançant : elle s'explique elle-même. Il faut la prendre, sinon le moteur refuse la suite.
        Err(if code & 0xF0000 == 0x30000 && unsafe { (self.JsGetAndClearException)(&mut e) } == 0 { String::from_utf16_lossy(&self.texte(e)) } else { format!("JavaScript : erreur 0x{code:X}") })
    }
}

pub struct Moteur {
    a: &'static Api,
    moteur: Val,
    rien: Val,
    taches: Box<RefCell<VecDeque<Val>>>,
    ponts: Vec<*mut Pont>, // Chakra les appelle : ils restent en vie autant que lui
}
impl Drop for Moteur {
    fn drop(&mut self) {
        unsafe {
            (self.a.JsSetCurrentContext)(std::ptr::null_mut());
            (self.a.JsDisposeRuntime)(self.moteur);
            for p in self.ponts.drain(..) {
                drop(Box::from_raw(p));
            }
        }
    }
}
macro_rules! rendre {
    ($m:expr, $f:ident($($x:expr),*)) => {{
        let mut v: Val = std::ptr::null_mut();
        let code = unsafe { ($m.a.$f)($($x,)* &mut v) };
        $m.a.verifier(code).map(|_| v)
    }};
}
impl Moteur {
    pub fn neuf() -> Result<Moteur, String> {
        let a = api().ok_or("chakra.dll absent")?;
        let mut m = Moteur { a, moteur: std::ptr::null_mut(), rien: std::ptr::null_mut(), taches: Box::default(), ponts: vec![] };
        m.moteur = rendre!(m, JsCreateRuntime(1, std::ptr::null_mut()))?; // 1 : sans travail en arrière-plan
        let contexte = rendre!(m, JsCreateContext(m.moteur))?;
        a.verifier(unsafe { (a.JsSetCurrentContext)(contexte) })?;
        m.rien = rendre!(m, JsGetUndefinedValue())?;
        a.verifier(unsafe { (a.JsSetPromiseContinuationCallback)(retenir, &*m.taches as *const _ as *mut c_void) })?;
        Ok(m)
    }
    fn cle(&self, nom: &str) -> Result<Val, String> {
        rendre!(self, JsGetPropertyIdFromName(p(&large(nom))))
    }
    fn poser(&self, objet: Val, nom: &str, v: Val) -> Result<(), String> {
        self.a.verifier(unsafe { (self.a.JsSetProperty)(objet, self.cle(nom)?, v, true) })
    }
    /// Donne à JavaScript un objet `nom` avec ces fonctions.
    pub fn donner(&mut self, nom: &str, fonctions: Vec<(&str, Geste)>) -> Result<(), String> {
        let objet = rendre!(self, JsCreateObject())?;
        // Rangé tout de suite dans l'objet général : rien ne le jette en route.
        let general = rendre!(self, JsGetGlobalObject())?;
        self.poser(general, nom, objet)?;
        for (f, geste) in fonctions {
            let pont = Box::into_raw(Box::new(Pont { a: self.a, rien: self.rien, geste }));
            self.ponts.push(pont);
            let v = rendre!(self, JsCreateFunction(passer, pont as *mut c_void))?;
            self.poser(objet, f, v)?;
        }
        Ok(())
    }
    pub fn executer(&self, code: &str, nom: &str) -> Result<(), String> {
        rendre!(self, JsRunScript(p(&large(code)), 0, p(&large(nom))))?;
        self.vider();
        Ok(())
    }
    /// Appelle « fonction », ou « objet.fonction ».
    pub fn appeler(&self, chemin: &str, arguments: &[&str]) -> Result<String, String> {
        let mut objet = rendre!(self, JsGetGlobalObject())?;
        let (objets, fonction) = chemin.rsplit_once('.').map_or((None, chemin), |(o, f)| (Some(o), f));
        for nom in objets.into_iter().flat_map(|o| o.split('.')) {
            objet = rendre!(self, JsGetProperty(objet, self.cle(nom)?))?;
        }
        let f = rendre!(self, JsGetProperty(objet, self.cle(fonction)?))?;
        let mut tous = vec![objet];
        for a in arguments {
            let t: Vec<u16> = a.encode_utf16().collect();
            tous.push(rendre!(self, JsPointerToString(t.as_ptr(), t.len()))?);
        }
        let v = rendre!(self, JsCallFunction(f, tous.as_ptr(), tous.len() as u16))?;
        let texte = String::from_utf16_lossy(&self.a.texte(v));
        self.vider();
        Ok(texte)
    }
    fn vider(&self) {
        loop {
            // Sortie de la file avant l'appel : il peut en ajouter d'autres.
            let Some(t) = self.taches.borrow_mut().pop_front() else { return };
            if rendre!(self, JsCallFunction(t, [self.rien].as_ptr(), 1)).is_err() { /* l'erreur vient d'être effacée : le pilote la voit de son côté */ }
            unsafe { (self.a.JsRelease)(t, &mut 0) };
        }
    }
}
