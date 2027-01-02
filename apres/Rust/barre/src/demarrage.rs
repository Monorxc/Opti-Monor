//! L'Explorateur ouvre les programmes du démarrage un par un, et note dès le début que c'est fait : fermé au milieu, ceux qui restent ne
//! s'ouvriraient pas de la journée (mesuré : douze programmes s'ouvrent entre 24 et 39 secondes, les huit derniers perdus). On le laisse
//! donc finir. Rien ne dit quand il a fini ; ses derniers programmes ouverts, si.
use windows::Win32::Foundation::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
use windows::Win32::System::Threading::*;

/// En secondes après l'ouverture de la session.
const AU_MOINS: u64 = 90;
const AU_PLUS: u64 = 600;
/// Entre deux programmes, un PC lent peut en mettre huit.
const CALME: u64 = 25;

/// Peut-il encore avoir des programmes à ouvrir ?
pub fn en_cours(session: u64, explorateur: u32) -> bool {
    encore(session, || dernier_ouvert(explorateur))
}
fn encore(session: u64, dernier: impl Fn() -> Option<u64>) -> bool {
    session < AU_MOINS || session < AU_PLUS && dernier().is_some_and(|d| d < CALME)
}
/// Depuis combien de secondes il a ouvert son dernier programme encore là.
fn dernier_ouvert(explorateur: u32) -> Option<u64> {
    let nombre = |t: FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
    unsafe {
        let s = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let (mut encore, mut dernier) = (Process32FirstW(s, &mut e).is_ok(), None);
        while encore {
            if e.th32ParentProcessID == explorateur {
                if let Ok(p) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, e.th32ProcessID) {
                    let (mut ne, mut x) = (FILETIME::default(), [FILETIME::default(); 3]);
                    let [a, b, c] = &mut x;
                    if GetProcessTimes(p, &mut ne, a, b, c).is_ok() {
                        dernier = dernier.max(Some(nombre(ne)));
                    }
                    let _ = CloseHandle(p);
                }
            }
            encore = Process32NextW(s, &mut e).is_ok();
        }
        let _ = CloseHandle(s);
        dernier.map(|d| nombre(GetSystemTimeAsFileTime()).saturating_sub(d) / 10_000_000)
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    #[test]
    fn on_attend_le_dernier_programme() {
        assert!(encore(30, || None), "jamais avant une minute et demie");
        assert!(encore(100, || Some(3)), "il vient d'en ouvrir un");
        assert!(!encore(100, || Some(40)) && !encore(100, || None));
        assert!(!encore(700, || Some(3)), "bien après, c'est la personne qui ouvre des programmes");
    }
    #[test]
    fn le_dernier_ouvert_se_lit() {
        let mut p = std::process::Command::new("cmd").args(["/c", "ping -n 3 127.0.0.1 >nul"]).spawn().unwrap();
        assert!(dernier_ouvert(std::process::id()).is_some_and(|d| d < 5));
        let _ = p.kill();
    }
}
