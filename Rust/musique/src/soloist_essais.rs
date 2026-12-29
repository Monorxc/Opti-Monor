//! Contre le faux Soloist (`examples/faux_soloist.rs`), fabriqué au premier essai : de vrais programmes, de vraies prises, aucun compte.
use super::*;
use crate::obtenir::essais::archive;
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Threading::{OpenProcess, WaitForSingleObject, PROCESS_SYNCHRONIZE};

const CLE: &str = "cle-d-essai-0123456789-ABCDEF";
struct Banc {
    d: PathBuf,
    o: Option<Officiel>,
    de: Receiver<Nouvelle>,
    m: Messager<Nouvelle>,
}
fn faux() -> Vec<u8> {
    static FAUX: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    FAUX.get_or_init(|| {
        // « target\essai\... » : le même profil que ces essais.
        let ici = std::env::current_exe().unwrap();
        let d = ici.ancestors().find(|a| a.join("examples").is_dir()).unwrap();
        let profil = d.file_name().unwrap().to_str().unwrap().replace("debug", "dev");
        let c = Command::new(std::env::var_os("CARGO").unwrap_or("cargo".into())).current_dir(env!("CARGO_MANIFEST_DIR")).args(["build", "--quiet", "--no-default-features", "--example", "faux_soloist", "--profile", &profil]).status().unwrap();
        assert!(c.success());
        std::fs::read(d.join("examples").join("faux_soloist.exe")).unwrap()
    }).clone()
}
impl Banc {
    fn neuf(n: &str) -> Banc {
        let d = std::env::temp_dir().join(format!("opti-musique-soloist-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let (m, de) = Messager::nouveau(HWND::default());
        Banc { o: Officiel::avec(m.clone(), &d, 60, Moyens { controle: false }), d, de, m }
    }
    /// Installé, avec sa clé et déjà choisi dans Spotify.
    fn pret(n: &str) -> Banc {
        let b = Banc::neuf(n);
        b.installer("");
        b.etape(|e| *e == Etape::SansCle);
        b.cle(CLE);
        b.etape(|e| *e == Etape::Jumelage);
        b.telephone("choisir");
        b.etape(|e| *e == Etape::Pret);
        b
    }
    fn dire(&self, o: Ordre) {
        self.o.as_ref().unwrap().dire(o);
    }
    fn installer(&self, reglages: &str) {
        let z = self.d.join("paquet.zip");
        std::fs::write(&z, archive(&[("soloist_release/soloist.exe", &faux(), true), ("soloist_release/faux.txt", reglages.as_bytes(), false)])).unwrap();
        self.dire(Ordre::Fichier(z));
    }
    fn cle(&self, s: &str) {
        self.dire(Ordre::Cle(Cle::nouvelle(s.as_bytes()).unwrap()));
    }
    fn telephone(&self, s: &str) {
        let f = chez(&self.d, "donnees").join("telephone.neuf");
        std::fs::write(&f, s).unwrap();
        std::fs::rename(&f, f.with_file_name("telephone.txt")).unwrap();
    }
    fn journal(&self) -> Vec<String> {
        std::fs::read_to_string(chez(&self.d, "donnees").join("journal.txt")).unwrap_or_default().lines().map(str::to_string).collect()
    }
    /// Les commandes reçues, sans ce qui ne change rien.
    fn commandes(&self) -> Vec<String> {
        self.journal().iter().filter_map(|l| serde_json::from_str::<Value>(l).ok()).filter(|v| v["command"] != "set_volume" && v["command"] != "get_state").map(|v| {
            let x = [&v["uri"], &v["position_ms"]].into_iter().find(|x| !x.is_null()).map_or(String::new(), |x| format!(" {}", x.to_string().trim_matches('"').trim_start_matches("spotify:track:")));
            format!("{}{x}", v["command"].as_str().unwrap())
        }).collect()
    }
    fn lances(&self) -> Vec<u32> {
        self.journal().iter().filter_map(|l| l.strip_prefix("lance ")).filter(|l| !l.contains("setup-api-key")).map(|l| l.split(' ').next().unwrap().parse().unwrap()).collect()
    }
    /// La première nouvelle qui convient ; les autres passent.
    fn attendre<T>(&self, quoi: &str, f: impl Fn(Nouvelle) -> Option<T>) -> T {
        let fin = Instant::now() + Duration::from_secs(25);
        while let Ok(n) = self.de.recv_timeout(fin.saturating_duration_since(Instant::now())) {
            if let Some(x) = f(n) {
                return x;
            }
        }
        panic!("jamais arrivé : {quoi} ; {:?}", self.journal());
    }
    fn etape(&self, f: impl Fn(&Etape) -> bool) -> Etape {
        self.attendre("une étape", |n| if let Nouvelle::Soloist(e, _) = n { Some(e).filter(&f) } else { None })
    }
    fn son(&self, quoi: &str, numero: u64, f: impl Fn(&Dit) -> bool) -> Dit {
        self.attendre(quoi, |n| if let Nouvelle::Son(m, d) = n { Some(d).filter(|d| m == numero && f(d)) } else { None })
    }
    fn joue(&self, numero: u64) -> u32 {
        let Dit::Joue(ms) = self.son("il joue", numero, |d| matches!(d, Dit::Joue(_))) else { panic!() };
        ms
    }
    fn ailleurs(&self) -> Titre {
        self.attendre("un titre d'ailleurs", |n| if let Nouvelle::Ailleurs(t) = n { Some(t) } else { None })
    }
    fn jouer(&self, numero: u64, uri: &str, debut: u32) {
        self.dire(Ordre::Lecture(Demande::Jouer { numero, uri: format!("spotify:track:{uri}").as_str().into(), debut, en_pause: false, fondu: Duration::ZERO }));
    }
    fn fermer(mut self) {
        self.o = None;
        std::fs::remove_dir_all(&self.d).unwrap();
    }
}
/// Vrai si ce programme ne tourne plus.
fn parti(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let r = WaitForSingleObject(p, 3000).0 == 0;
        let _ = CloseHandle(p);
        r
    }
}
fn fichiers(d: &Path, v: &mut Vec<PathBuf>) {
    for f in std::fs::read_dir(d).unwrap().flatten().map(|f| f.path()) {
        if f.is_dir() { fichiers(&f, v) } else { v.push(f) }
    }
}

#[test]
fn la_mise_en_route() {
    let mut b = Banc::neuf("route");
    assert_eq!((sur_place(&b.d), jalons(&b.d)), ((Etape::Absent, None), [false; 3]));
    b.installer("");
    b.etape(|e| *e == Etape::SansCle);
    let (e, v) = sur_place(&b.d);
    assert!(e == Etape::SansCle && v.as_ref().unwrap().nom == "2.1.0" && matches!(v.unwrap().jours(), Some(89 | 90)));
    assert!(b.lances().is_empty(), "sans clé, il n'est pas ouvert");
    // Un titre demandé avant la fin : il attend, sans se perdre en essais.
    b.jouer(1, "a90000", 0);
    b.son("pas prêt", 1, |d| matches!(d, Dit::Coupe(_)));
    b.cle("REFUSE-cette-cle");
    b.etape(|e| matches!(e, Etape::Souci(Panne::Autre, _)));
    b.cle(CLE);
    b.etape(|e| *e == Etape::Demarre);
    b.etape(|e| *e == Etape::Jumelage);
    assert_eq!(jalons(&b.d), [true, true, false]);
    b.jouer(2, "a90000", 0);
    b.son("à choisir", 2, |d| matches!(d, Dit::Coupe(_)));
    b.telephone("choisir");
    b.etape(|e| *e == Etape::Pret);
    assert_eq!(jalons(&b.d), [true; 3]);
    b.jouer(3, "a90000", 0);
    assert!(b.joue(3) < 1500);

    // La clé : jamais dans une ligne de commande, ni écrite par nous.
    let journal = b.journal().join("\n");
    assert!(journal.contains("setup-api-key") && !journal.contains(CLE));
    let mut v = vec![];
    fichiers(&b.d, &mut v);
    let avec: Vec<_> = v.iter().filter(|f| std::fs::read(f).is_ok_and(|o| o.windows(CLE.len()).any(|w| w == CLE.as_bytes()))).map(|f| f.file_name().unwrap().to_owned()).collect();
    assert_eq!(avec, ["cle-du-faux.txt"], "seulement chez Soloist");
    // Sur ce PC seulement, et sans fenêtre de plus.
    assert!(journal.contains("-w 127.0.0.1:0") && journal.contains("-n Opti Monor -D"));
    // Il s'arrête avec nous, et ce qu'il gardait des titres s'en va.
    let pid = b.lances()[0];
    assert!(!parti_vite(pid));
    b.o = None;
    assert!(parti(pid) && !chez(&b.d, "cache").exists());

    // La fois d'après, il retrouve sa connexion tout seul, au premier titre.
    b.o = Officiel::avec(b.m.clone(), &b.d, 60, Moyens { controle: false });
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(b.lances().len(), 1, "rien ne s'ouvre avant");
    b.jouer(4, "b90000", 0);
    b.joue(4);
    b.o = None;
    effacer(&b.d).unwrap();
    assert!(sur_place(&b.d).0 == Etape::SansCle && !chez(&b.d, "donnees").exists());
    b.fermer();
}
fn parti_vite(pid: u32) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let r = WaitForSingleObject(p, 0).0 == 0;
        let _ = CloseHandle(p);
        r
    }
}
/// D'un titre à l'autre sans rien redemander, et rien que Spotify choisirait à notre place.
#[test]
fn les_titres_s_enchainent() {
    let b = Banc::pret("suite");
    b.jouer(1, "a1800", 0);
    b.attendre("bientôt", |n| matches!(n, Nouvelle::Bientot(1)).then_some(()));
    b.dire(Ordre::Lecture(Demande::Preparer("spotify:track:b1500".into())));
    b.son("la fin", 1, |d| *d == Dit::Fini);
    b.jouer(2, "b1500", 0);
    assert!(b.joue(2) < 400, "la position repart de zéro");
    b.attendre("bientôt", |n| matches!(n, Nouvelle::Bientot(2)).then_some(()));
    b.son("la fin", 2, |d| *d == Dit::Fini);
    b.dire(Ordre::Lecture(Demande::Arreter(Duration::ZERO)));
    std::thread::sleep(Duration::from_millis(400));
    let c = b.commandes();
    assert_eq!(c[..3], ["play a1800", "add_to_queue b1500", "pause"], "{c:?}");
    // Il ne s'annonce pas comme un choix fait ailleurs.
    assert!(!b.de.try_iter().any(|n| matches!(n, Nouvelle::Ailleurs(_))));
    // Répéter dans l'application Spotify : éteint avant de jouer, et une fin reste une fin.
    b.telephone("repete");
    std::thread::sleep(Duration::from_millis(100));
    b.jouer(3, "c1500", 0);
    b.son("la fin", 3, |d| *d == Dit::Fini);
    assert!(b.commandes().contains(&"set_repeat_track".into()));
    b.fermer();
}
#[test]
fn pause_position_et_volume() {
    let b = Banc::pret("pause");
    b.jouer(1, "a90000", 40_000);
    b.son("repris au milieu", 1, |d| matches!(d, Dit::Joue(40_000..42_000)));
    b.dire(Ordre::Lecture(Demande::Aller(60_000)));
    b.son("plus loin", 1, |d| matches!(d, Dit::Joue(60_000..62_000)));
    for v in 10..=50 {
        b.dire(Ordre::Volume(v));
    }
    b.dire(Ordre::Lecture(Demande::Pause(true)));
    std::thread::sleep(Duration::from_millis(1700));
    let v: Vec<String> = b.journal().into_iter().filter(|l| l.contains("set_volume")).collect();
    assert!(v.len() < 6 && v.last().unwrap().contains("50"), "{v:?}");
    b.dire(Ordre::Lecture(Demande::Pause(false)));
    b.joue(1);
    assert_eq!(b.commandes(), ["play a90000", "seek 40000", "seek 60000", "pause", "play"]);
    // Depuis l'application Spotify.
    std::thread::sleep(Duration::from_millis(1700));
    b.telephone("pause");
    b.son("en pause là-bas", 1, |d| matches!(d, Dit::Pause(60_000..66_000)));
    b.telephone("lecture");
    b.son("reprise là-bas", 1, |d| matches!(d, Dit::Reprend(60_000..66_000)));
    b.telephone("volume 33");
    assert_eq!(b.attendre("volume", |n| if let Nouvelle::Volume(v) = n { Some(v) } else { None }), 0.33);
    // Un autre appareil prend la musique ; « Lecture » la ramène ici, au même endroit.
    std::thread::sleep(Duration::from_millis(600));
    b.telephone("autre");
    b.son("partie ailleurs", 1, |d| matches!(d, Dit::Pause(_)));
    b.dire(Ordre::Lecture(Demande::Pause(false)));
    b.son("ramenée", 1, |d| matches!(d, Dit::Joue(60_000..70_000)));
    let c = b.commandes();
    assert!(c[c.len() - 2] == "play a90000" && c[c.len() - 1].starts_with("seek 6"), "{c:?}");
    b.fermer();
}
#[test]
fn choisi_dans_spotify() {
    let b = Banc::pret("ailleurs");
    b.telephone("joue spotify:track:x90000");
    let x = b.ailleurs();
    assert_eq!((&*x.uri, &*x.nom, &*x.artistes, &*x.album, x.duree), ("spotify:track:x90000", "Titre spotify:track:x90000", "Zoé, Max", "Album", 90_000));
    assert_eq!(&*x.pochette, "image:300=ab67616d00001e02", "seulement depuis le serveur d'images de Spotify");
    b.dire(Ordre::Suivre(7, x.uri));
    b.joue(7);
    b.dire(Ordre::Passer(true));
    let y = b.ailleurs();
    assert_eq!(&*y.uri, "spotify:track:auto90000");
    b.dire(Ordre::Suivre(8, y.uri));
    b.joue(8);
    // Un titre demandé ici, puis un autre choisi là-bas.
    b.jouer(9, "a90000", 0);
    b.joue(9);
    b.telephone("joue spotify:track:z90000");
    assert_eq!(&*b.ailleurs().uri, "spotify:track:z90000");
    b.fermer();
}
#[test]
fn refuse_ou_range_ailleurs() {
    let b = Banc::pret("refus");
    b.jouer(1, "refus", 0);
    b.son("refusé", 1, |d| matches!(d, Dit::Souci(_)));
    for n in 2..4 {
        b.jouer(n, "relie90000", 0);
        let x = b.attendre("sa fiche", |n| if let Nouvelle::Titres(mut v) = n { v.pop() } else { None });
        assert_eq!((&*x.uri, &*x.nom), ("spotify:track:relie90000", "Titre spotify:track:ici90000"), "sous l'adresse demandée");
        b.joue(n);
    }
    b.fermer();
}
/// Il tombe : relancé, et le titre reprend où il en était. Sans cesse : on arrête, et on le dit.
#[test]
fn il_tombe() {
    let b = Banc::pret("tombe");
    b.jouer(1, "a90000", 50_000);
    b.son("il joue", 1, |d| matches!(d, Dit::Joue(50_000..)));
    std::thread::sleep(Duration::from_millis(500));
    b.telephone("tombe");
    b.son("il attend", 1, |d| matches!(d, Dit::Attend(50_000..)));
    b.etape(|e| *e == Etape::Pret);
    b.son("il reprend", 1, |d| matches!(d, Dit::Joue(50_400..56_000)));
    assert_eq!(b.lances().len(), 2);
    std::fs::write(chez(&b.d, "programme").join("faux.txt"), "sortie=1").unwrap();
    b.telephone("tombe");
    b.etape(|e| matches!(e, Etape::Souci(Panne::Chute, _)));
    b.son("arrêté", 1, |d| matches!(d, Dit::Coupe(_)));
    assert_eq!(b.lances().len(), 4, "la limite");
    b.fermer();
}
#[test]
fn une_version_expiree() {
    let b = Banc::pret("expire");
    b.jouer(1, "a90000", 0);
    b.joue(1);
    // Le code 10, annoncé par la documentation : aucune relance.
    std::fs::write(chez(&b.d, "programme").join("faux.txt"), "sortie=10").unwrap();
    b.telephone("tombe");
    b.etape(|e| matches!(e, Etape::Souci(Panne::Expire, _)));
    b.son("arrêté", 1, |d| matches!(d, Dit::Coupe(_)));
    let n = b.lances().len();
    std::thread::sleep(Duration::from_millis(1300));
    assert_eq!(b.lances().len(), n);
    // La nouvelle version garde la clé et la connexion.
    b.installer("");
    b.etape(|e| *e == Etape::Repos);
    assert_eq!(jalons(&b.d), [true; 3]);
    b.jouer(2, "b90000", 0);
    b.joue(2);
    // Une archive déjà expirée ne remplace pas celle qui marche, et ne coupe pas la musique.
    let vieille = maintenant_s() - 91 * 86_400;
    b.installer(&format!("faite={vieille}"));
    b.etape(|e| matches!(e, Etape::Souci(Panne::Autre, _)));
    b.etape(|e| *e == Etape::Pret);
    assert!(!parti_vite(*b.lances().last().unwrap()));
    // Gardée trop longtemps sur ce PC : dit sans même la lancer.
    std::fs::write(chez(&b.d, "programme").join("version.txt"), format!("2.0.0 {vieille}")).unwrap();
    assert!(matches!(sur_place(&b.d).0, Etape::Souci(Panne::Expire, _)));
    b.fermer();
}
fn maintenant_s() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_secs()
}
#[test]
fn une_cle() {
    assert_eq!(Cle::nouvelle(b"  abc-DEF_1=\r\n"), Some(Cle(b"abc-DEF_1=".to_vec())));
    for non in ["", "  ", "deux mots", "cl\u{e9}", &"x".repeat(4097)] {
        assert!(Cle::nouvelle(non.as_bytes()).is_none());
    }
    assert_eq!(format!("{:?}", Ordre::Cle(Cle::nouvelle(b"secret").unwrap())), "Cle(Cle(***))", "jamais dans un message");
    let mut o = *b"secret";
    oublier(&mut o);
    assert_eq!(o, [0; 6]);
}
/// Le dossier de Soloist : à cette personne et à Windows, à personne d'autre.
#[test]
fn un_dossier_prive() {
    let d = std::env::temp_dir().join(format!("opti-musique-prive-{}", std::process::id()));
    dossier_prive(&d.join("donnees")).unwrap();
    std::fs::write(d.join("donnees").join("x"), "x").unwrap();
    let s = Command::new("icacls").arg(d.join("donnees")).output().unwrap().stdout;
    assert_eq!(String::from_utf8_lossy(&s).matches("(F)").count(), 2, "{}", String::from_utf8_lossy(&s));
    std::fs::remove_dir_all(&d).unwrap();
}
