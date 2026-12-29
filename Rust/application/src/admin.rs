//! Ce qui demande l'autorisation de Windows. Opti Monor se relance lui-même, avec les droits, pour un seul travail nommé dans la liste `ADMIN` d'un onglet, puis s'arrête.
//! Le résultat revient par un fichier du dossier de données, une ligne à la fois : les étapes, puis la fin.
use crate::donnees::{Dossier, Value};
use crate::langue::t;
use crate::pc::{self, Rendu};
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::SW_HIDE;

/// Un travail : ce qu'on lui demande, le dossier d'Opti Monor, et de quoi dire où il en est.
pub type Travail = fn(&Value, &Dossier, &mut dyn FnMut(Value)) -> Rendu<Value>;
const REFUS: &str = "Autorisation administrateur refusée : rien n'a été changé.";

fn trouver(nom: &str) -> Option<Travail> {
    crate::onglets::ADMIN.iter().copied().chain([crate::moteur::ADMIN, crate::jeu::ADMIN, crate::manettes::ADMIN, crate::sans_ghub::ADMIN, crate::sans_recherche::ADMIN, crate::visual::ADMIN]).flatten().find(|x| x.0 == nom).map(|x| x.1)
}
/// La personne a répondu non à la question de Windows.
pub fn refuse(e: &str) -> bool {
    e == t(REFUS)
}
fn sauf(f: impl FnOnce() -> Rendu<Value>) -> Rendu<Value> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).unwrap_or_else(|_| Err(t("Ce travail s'est arrêté avant la fin.")))
}

/// Fait un travail avec les droits. `suivre(None)` : l'autorisation est donnée, le travail commence. À appeler depuis un travail à part, jamais depuis la fenêtre.
pub fn demander(nom: &str, arg: Value, d: &Dossier, suivre: &mut dyn FnMut(Option<Value>)) -> Rendu<Value> {
    // Un seul à la fois : ils partagent le même fichier.
    static TOUR: Mutex<()> = Mutex::new(());
    let _tour = TOUR.lock().unwrap_or_else(|e| e.into_inner());
    if pc::a_blanc() || pc::administrateur() {
        let f = trouver(nom).ok_or_else(|| format!("travail inconnu : {nom}"))?;
        suivre(None);
        return sauf(|| f(&arg, d, &mut |v| suivre(Some(v))));
    }
    let reponse = d.donnee(&format!("admin-{}.txt", std::process::id()));
    let _ = std::fs::remove_file(&reponse);
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let q = |s: &str| pc::citer(s);
    let ligne = format!("--admin {} --arg {} --dossier {} --sid {} --reponse {}", q(nom), q(&arg.to_string()), q(&d.0.display().to_string()), q(&pc::sid()), q(&reponse.display().to_string()));
    let lancer = || unsafe {
        let (exe, ligne) = (HSTRING::from(exe.as_os_str()), HSTRING::from(ligne));
        let mut i = SHELLEXECUTEINFOW { cbSize: size_of::<SHELLEXECUTEINFOW>() as u32, fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC, lpVerb: w!("runas"), lpFile: PCWSTR(exe.as_ptr()), lpParameters: PCWSTR(ligne.as_ptr()), nShow: SW_HIDE.0, ..Default::default() };
        ShellExecuteExW(&mut i).map(|_| i.hProcess)
    };
    let h = lancer().map_err(|e| if e.code() == ERROR_CANCELLED.to_hresult() { t(REFUS) } else { e.message() })?;
    suivre(None);
    let (mut lues, mut fin) = (0, None);
    loop {
        let arrete = unsafe { WaitForSingleObject(h, 120) } == WAIT_OBJECT_0;
        let texte = std::fs::read_to_string(&reponse).unwrap_or_default();
        // Une ligne sans fin est encore en train de s'écrire.
        let entieres = texte.matches('\n').count();
        for l in texte.lines().take(entieres).skip(lues) {
            let v: Value = serde_json::from_str(l).unwrap_or_default();
            if let Some(x) = v.get("fin") {
                fin = Some(Ok(x.clone()));
            } else if let Some(x) = v.get("erreur") {
                fin = Some(Err(x.as_str().unwrap_or_default().to_string()));
            } else if let Some(x) = v.get("etape") {
                suivre(Some(x.clone()));
            }
        }
        lues = entieres;
        if arrete {
            break;
        }
    }
    unsafe {
        let _ = CloseHandle(h);
    }
    let _ = std::fs::remove_file(&reponse);
    fin.unwrap_or_else(|| Err(t("Ce travail s'est arrêté avant la fin.")))
}

/// Opti Monor relancé avec les droits : fait son travail et rend vrai. Sinon, ce lancement est ordinaire.
pub fn executer(args: &[String]) -> bool {
    let apres = |nom: &str| args.iter().position(|a| a == nom).and_then(|i| args.get(i + 1)).cloned();
    let Some(nom) = apres("--admin") else { return false };
    let (Some(d), Some(reponse)) = (apres("--dossier").map(|d| Dossier(PathBuf::from(d))), apres("--reponse").map(PathBuf::from)) else { return true };
    // Seulement dans le dossier de données d'Opti Monor : ces droits n'écrivent pas ailleurs pour quelqu'un d'autre.
    // Et toujours un fichier neuf, jamais un qui serait déjà là.
    if reponse.parent() != d.donnee("x").parent() || std::fs::OpenOptions::new().write(true).create_new(true).open(&reponse).is_err() {
        return true;
    }
    crate::langue::charger(&d.0);
    if let Some(s) = apres("--sid") {
        *pc::COMPTE.write().unwrap_or_else(|e| e.into_inner()) = s;
    }
    let arg = apres("--arg").and_then(|a| serde_json::from_str(&a).ok()).unwrap_or(Value::Null);
    let noter = |v: Value| {
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).open(&reponse) {
            let _ = f.write_all(format!("{v}\n").as_bytes());
        }
    };
    let r = match trouver(&nom) {
        Some(f) => sauf(|| f(&arg, &d, &mut |v| noter(json!({ "etape": v })))),
        None => Err(format!("travail inconnu : {nom}")),
    };
    noter(match r {
        Ok(v) => json!({ "fin": v }),
        Err(e) => json!({ "erreur": e }),
    });
    // Le temps que l'autre lise la dernière ligne, même si l'antivirus la regarde.
    std::thread::sleep(Duration::from_millis(30));
    true
}
