//! Le fil du son : lui seul parle aux appareils pendant que le panneau est ouvert. Un appareil lent le fait attendre lui, jamais la souris.
//! Il naît à l'ouverture et finit à la fermeture.
use crate::audio::*;
use crate::modele::*;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use windows::Win32::System::Com::*;

pub type Fabrique = fn() -> windows::core::Result<Son>;

/// Une image du niveau toutes les 33 ms.
const TOUR: Duration = Duration::from_millis(33);
/// Entre deux envois d'un même geste : au-delà, on ferait travailler Windows pour rien.
const ENVOI: Duration = Duration::from_millis(8);

#[derive(Default)]
pub struct Etat {
    pub appareils: Vec<Appareil>,
    /// Change quand la liste des appareils est refaite : les numéros de ligne d'avant ne valent plus rien.
    pub generation: u32,
    /// Demandes de la fenêtre.
    pub tout: bool,
    pub relister: bool,
    pub routes: bool,
    /// Une ligne attend que la souris se calme : redemander au tour suivant.
    pub redire: bool,
    /// Réponse à `tout` : chaque programme a son nom et son image.
    pub tout_pret: bool,
    /// La première liste est prête à être montrée.
    pret: bool,
    fin: bool,
}

pub struct Partage {
    etat: Mutex<Etat>,
    reveil: Condvar,
    pret: Condvar,
    a_regler: AtomicBool,
    /// Un avis est déjà parti vers la fenêtre.
    pub dit: AtomicBool,
}

impl Partage {
    /// Tenu quelques microsecondes de part et d'autre : personne ne parle à un appareil avec cette clé en main.
    pub fn lire(&self) -> MutexGuard<'_, Etat> {
        self.etat.lock().unwrap_or_else(|e| e.into_inner())
    }
    pub fn reveiller(&self) {
        self.reveil.notify_one();
    }
    /// Un réglage attend dans `Ordre`.
    pub fn regler(&self) {
        self.a_regler.store(true, SeqCst);
        self.reveiller();
    }
}

/// Le fil vu de la fenêtre. Le lâcher lui demande de finir ; il envoie d'abord les derniers réglages.
pub struct Fil {
    pub partage: Arc<Partage>,
    poignee: Option<JoinHandle<()>>,
}

impl Fil {
    /// `prevenir` est appelé depuis l'autre fil : poster un message, et c'est tout.
    pub fn lancer(son: Fabrique, cote: i32, souvenirs: Vec<Souvenir>, prevenir: impl Fn() + Send + 'static) -> Fil {
        let partage = Arc::new(Partage { etat: Mutex::default(), reveil: Condvar::new(), pret: Condvar::new(), a_regler: AtomicBool::new(false), dit: AtomicBool::new(false) });
        let p = partage.clone();
        let poignee = std::thread::Builder::new().stack_size(1024 * 1024).spawn(move || unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            if let Ok(son) = son() {
                Travail { son, partage: p, prises: vec![], icones: Icones::new(cote), routes: Routes::new(), souvenirs, envoye: None, prevenir: Box::new(prevenir) }.tourner();
            }
            CoUninitialize();
        });
        Fil { partage, poignee: poignee.ok() }
    }
    /// Attend la première liste. Faux si le son de Windows ne répond pas : elle arrivera plus tard.
    pub fn attendre(&self, max: Duration) -> bool {
        let e = self.partage.lire();
        self.partage.pret.wait_timeout_while(e, max, |e| !e.pret).is_ok_and(|x| !x.1.timed_out())
    }
    pub fn finir(mut self) -> Option<JoinHandle<()>> {
        self.poignee.take()
    }
}

impl Drop for Fil {
    fn drop(&mut self) {
        self.partage.lire().fin = true;
        self.partage.reveiller();
    }
}

struct Travail {
    son: Son,
    partage: Arc<Partage>,
    prises: Vec<Prise>,
    icones: Icones,
    routes: Routes,
    souvenirs: Vec<Souvenir>,
    envoye: Option<Instant>,
    prevenir: Box<dyn Fn()>,
}

/// Le niveau monte d'un coup et redescend doucement.
fn suivre(pic: &mut f32, brut: f32) -> bool {
    let n = if brut > *pic { brut } else { (*pic - 0.045).max(brut) };
    let bouge = (n - *pic).abs() > 0.004 || n == 0.0 && *pic != 0.0;
    if bouge {
        *pic = n;
    }
    bouge
}

impl Travail {
    fn tourner(mut self) {
        self.lister();
        // Une musique a des creux, une voix aussi : on écoute un court instant avant de décider qui sonne.
        for _ in 0..3 {
            if !self.partage.lire().appareils.iter().any(|x| x.apps.iter().any(|y| y.ouvert && !y.entendu)) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
            self.niveaux(1);
        }
        self.habiller();
        {
            // Si la fenêtre n'a pas attendu jusque-là, elle l'apprendra au premier tour.
            let mut e = self.partage.lire();
            (e.pret, e.redire) = (true, true);
        }
        self.partage.pret.notify_all();
        let mut tour = 0u32;
        let mut suivant = Instant::now() + TOUR;
        loop {
            {
                let mut e = self.partage.lire();
                loop {
                    let t = Instant::now();
                    if e.fin || t >= suivant || e.relister || e.routes || e.tout && !e.tout_pret {
                        break;
                    }
                    let mut limite = suivant;
                    if self.partage.a_regler.load(SeqCst) {
                        let quand = self.envoye.map_or(t, |x| x + ENVOI);
                        if t >= quand {
                            break;
                        }
                        limite = limite.min(quand);
                    }
                    e = self.partage.reveil.wait_timeout(e, limite - t).unwrap_or_else(|e| e.into_inner()).0;
                }
            }
            let (fin, relister, routes, tout) = {
                let mut e = self.partage.lire();
                (e.fin, std::mem::take(&mut e.relister), std::mem::take(&mut e.routes), e.tout && !e.tout_pret)
            };
            if fin {
                self.envoye = None;
                self.envoyer();
                return;
            }
            self.envoyer();
            let mut change = false;
            if relister {
                self.lister();
                self.habiller();
                change = true;
            }
            if routes || relister {
                self.sorties(None);
                change = true;
            }
            if tout {
                change |= self.habiller();
            }
            if Instant::now() >= suivant {
                tour = tour.wrapping_add(1);
                change |= self.niveaux(tour);
                if tour % 6 == 0 {
                    change |= self.volumes(tour % 30 == 0);
                }
                if tour % 30 == 15 {
                    change |= self.programmes();
                }
                change |= self.habiller();
                change |= std::mem::take(&mut self.partage.lire().redire);
                suivant = (suivant + TOUR).max(Instant::now() + TOUR / 4);
            }
            if change && !self.partage.dit.swap(true, SeqCst) {
                (self.prevenir)();
            }
        }
    }

    /// Envoie à Windows les réglages en attente : la dernière valeur de chaque ligne, pas toutes celles par où la souris est passée.
    /// Appelé aussi entre deux appareils : un réglage n'attend jamais la fin d'un tour.
    fn envoyer(&mut self) {
        if !self.partage.a_regler.load(SeqCst) || self.envoye.is_some_and(|t| t.elapsed() < ENVOI) {
            return;
        }
        self.partage.a_regler.store(false, SeqCst);
        let mut v = vec![];
        for (i, x) in self.partage.lire().appareils.iter_mut().enumerate() {
            v.push((i, None, x.ordre.vol.take(), x.ordre.muet.take()));
            for (j, y) in x.apps.iter_mut().enumerate() {
                v.push((i, Some(j), y.ordre.vol.take(), y.ordre.muet.take()));
            }
        }
        for (i, j, vol, muet) in v {
            let Some(p) = self.prises.get(i) else { continue };
            match j {
                None => {
                    vol.map(|v| p.regler(v));
                    muet.map(|m| p.couper(m));
                }
                Some(j) => {
                    vol.map(|v| p.apps[j].regler(v));
                    muet.map(|m| p.apps[j].couper(m));
                }
            }
        }
        self.envoye = Some(Instant::now());
    }

    /// Les appareils et leurs programmes, de zéro.
    fn lister(&mut self) {
        let (mut appareils, mut prises): (Vec<Appareil>, Vec<Prise>) = self.son.ouvrir().into_iter().unzip();
        for (x, p) in appareils.iter_mut().zip(&mut prises) {
            for (cle, pids, prise) in p.chercher(self.son.chemin).unwrap_or_default() {
                x.apps.push(self.nouveau(&x.id, cle, pids, &prise));
                p.apps.push(prise);
            }
        }
        // Débrancher un casque ne fait oublier ni qui jouait, ni un réglage encore en attente.
        let mut e = self.partage.lire();
        let mut attente = false;
        for x in &mut appareils {
            let Some(z) = e.appareils.iter_mut().find(|z| z.id == x.id) else { continue };
            let mut suite = |vol: &mut f32, muet: &mut bool, ordre: &mut Ordre, avant: &mut Ordre| {
                *ordre = std::mem::take(avant);
                (*vol, *muet) = (ordre.vol.unwrap_or(*vol), ordre.muet.unwrap_or(*muet));
                attente |= ordre.vol.is_some() || ordre.muet.is_some();
            };
            suite(&mut x.vol, &mut x.muet, &mut x.ordre, &mut z.ordre);
            for y in &mut x.apps {
                let Some(z) = z.apps.iter_mut().find(|z| z.cle == y.cle) else { continue };
                suite(&mut y.vol, &mut y.muet, &mut y.ordre, &mut z.ordre);
                (y.entendu, y.coupe, y.recent) = (y.entendu || z.entendu, z.coupe, z.recent);
                if z.pret {
                    (y.nom, y.icone, y.pret) = (z.nom.clone(), z.icone.clone(), true);
                    (y.sortie, y.dirigeable, y.forme) = (z.sortie.clone(), z.dirigeable, z.forme);
                }
            }
        }
        e.appareils = appareils;
        e.generation += 1;
        self.prises = prises;
        if attente {
            self.partage.a_regler.store(true, SeqCst);
        }
    }

    fn nouveau(&self, appareil: &str, cle: String, pids: Vec<u32>, p: &PriseApp) -> App {
        let systeme = cle == SYSTEME;
        let nom = if systeme { crate::langue::t("Sons système").into() } else { cle.clone() };
        let (vol, muet) = p.volume().unwrap_or((1.0, false));
        let ouvert = p.ouvert();
        let pic = if ouvert { p.pic() } else { 0.0 };
        let mut y = App { cle, nom, systeme, pret: systeme, vol, muet, pic, ouvert, entendu: pic > SEUIL, la: true, pids, ..Default::default() };
        rappeler(&self.souvenirs, appareil, &mut y);
        y
    }

    /// Les programmes arrivés ou partis. Les numéros de ceux qui restent ne changent pas.
    fn programmes(&mut self) -> bool {
        let mut change = false;
        for i in 0..self.prises.len() {
            self.envoyer();
            let Some(v) = self.prises[i].chercher(self.son.chemin) else { continue };
            change = true;
            let id = self.partage.lire().appareils[i].id.clone();
            let cles: Vec<String> = v.iter().map(|x| x.0.clone()).collect();
            for (cle, pids, prise) in v {
                let neuf = self.nouveau(&id, cle, pids, &prise);
                let mut e = self.partage.lire();
                let apps = &mut e.appareils[i].apps;
                match apps.iter().position(|y| y.cle == neuf.cle) {
                    Some(j) => {
                        let y = &mut apps[j];
                        (y.la, y.ouvert, y.entendu, y.sale) = (true, neuf.ouvert, y.entendu || neuf.entendu, true);
                        // Un flux de plus arrive avec son propre volume : la ligne redit ce que Windows a.
                        if !y.ordre.frais() {
                            (y.vol, y.muet) = (neuf.vol, neuf.muet);
                        }
                        y.pids = neuf.pids;
                        self.prises[i].apps[j] = prise;
                    }
                    None => {
                        apps.push(neuf);
                        self.prises[i].apps.push(prise);
                    }
                }
            }
            for (j, y) in self.partage.lire().appareils[i].apps.iter_mut().enumerate() {
                if y.la && !cles.contains(&y.cle) {
                    (y.la, y.ouvert, y.pic, y.sale) = (false, false, 0.0, true);
                    self.prises[i].apps[j] = PriseApp::default();
                }
            }
        }
        change
    }

    /// Les niveaux. Ce qui est à l'écran à chaque tour ; le reste un tour sur trois, juste pour savoir qui se met à sonner.
    fn niveaux(&mut self, tour: u32) -> bool {
        let mut change = false;
        for i in 0..self.prises.len() {
            self.envoyer();
            let (montre, apps): (bool, Vec<(bool, bool)>) = {
                let e = self.partage.lire();
                let x = &e.appareils[i];
                (x.montre, x.apps.iter().map(|y| (y.montre, y.ouvert)).collect())
            };
            let p = &self.prises[i];
            let general = montre.then(|| p.pic());
            let lus: Vec<Option<(bool, f32)>> = apps
                .iter()
                .enumerate()
                .map(|(j, (montre, ouvert))| {
                    let relire = tour % 3 == 1;
                    (*montre || relire).then(|| {
                        let ouvert = if relire { p.apps[j].ouvert() } else { *ouvert };
                        (ouvert, if ouvert { p.apps[j].pic() } else { 0.0 })
                    })
                })
                .collect();
            // Il vient de se mettre à sonner : son volume, pas relu depuis un moment, décide s'il rejoint une ligne.
            let neufs: Vec<Option<(f32, bool)>> = lus.iter().enumerate().map(|(j, l)| if l.is_some_and(|l| l.1 > SEUIL) && !apps[j].0 { p.apps[j].volume() } else { None }).collect();
            let mut e = self.partage.lire();
            let x = &mut e.appareils[i];
            if let Some(g) = general {
                x.sale |= suivre(&mut x.pic, g);
                change |= x.sale;
            }
            for ((y, lu), neuf) in x.apps.iter_mut().zip(lus).zip(neufs) {
                let Some((ouvert, pic)) = lu else { continue };
                y.ouvert = ouvert;
                if pic > SEUIL && !y.entendu {
                    y.entendu = true;
                    if let Some(v) = neuf.filter(|_| !y.ordre.frais()) {
                        (y.vol, y.muet) = v;
                    }
                    change = true;
                }
                y.sale |= suivre(&mut y.pic, pic);
                change |= y.montre && y.sale;
            }
        }
        change
    }

    /// Volumes et coupures changés ailleurs.
    fn volumes(&mut self, tous: bool) -> bool {
        let mut change = false;
        for i in 0..self.prises.len() {
            self.envoyer();
            let (general, apps): (bool, Vec<bool>) = {
                let e = self.partage.lire();
                (e.appareils[i].montre || tous, e.appareils[i].apps.iter().map(|y| y.montre || tous).collect())
            };
            let p = &self.prises[i];
            let g = general.then(|| p.volume()).flatten();
            let lus: Vec<_> = apps.iter().enumerate().map(|(j, m)| m.then(|| p.apps[j].volume()).flatten()).collect();
            let mut e = self.partage.lire();
            let x = &mut e.appareils[i];
            let mut poser = |v: &mut f32, m: &mut bool, sale: &mut bool, ordre: &Ordre, lu: Option<(f32, bool)>| {
                if let Some(lu) = lu.filter(|lu| !ordre.frais() && ((lu.0 - *v).abs() > 0.0005 || lu.1 != *m)) {
                    (*v, *m, *sale) = (lu.0, lu.1, true);
                    change = true;
                }
            };
            poser(&mut x.vol, &mut x.muet, &mut x.sale, &x.ordre, g);
            for (y, lu) in x.apps.iter_mut().zip(lus) {
                poser(&mut y.vol, &mut y.muet, &mut y.sale, &y.ordre, lu);
            }
        }
        change
    }

    /// Donne leur nom, leur image et leur sortie aux programmes qu'on va montrer, et à eux seuls.
    fn habiller(&mut self) -> bool {
        let (tout, v): (bool, Vec<(usize, usize, u32)>) = {
            let e = self.partage.lire();
            let v = e.appareils.iter().enumerate().flat_map(|(i, x)| x.apps.iter().enumerate().filter(|(_, y)| !y.pret && (e.tout || y.compte())).map(move |(j, y)| (i, j, y.pids[0])));
            (e.tout, v.collect())
        };
        for &(i, j, pid) in &v {
            self.envoyer();
            let chemin = (self.son.chemin)(pid);
            let nom = chemin.as_deref().map(nom_programme);
            let icone = chemin.as_deref().and_then(|c| self.icones.de(c, pid));
            let mut e = self.partage.lire();
            let y = &mut e.appareils[i].apps[j];
            // Parti entre-temps : le nom de son fichier suffit.
            y.nom = nom.unwrap_or_else(|| nom_programme(&y.cle));
            y.icone = icone;
        }
        if !v.is_empty() {
            self.sorties(Some(&v));
        }
        let mut e = self.partage.lire();
        // En dernier, d'un coup : une ligne n'arrive qu'entière.
        v.iter().for_each(|(i, j, _)| e.appareils[*i].apps[*j].pret = true);
        let fini = tout && !e.tout_pret;
        e.tout_pret |= tout;
        !v.is_empty() || fini
    }

    /// La sortie imposée à ces programmes, ou à tous ceux qui sont habillés.
    fn sorties(&mut self, ceux: Option<&[(usize, usize, u32)]>) {
        let voulu = |i: usize, j: usize, y: &App| !y.systeme && ceux.map_or(y.pret, |c| c.iter().any(|c| (c.0, c.1) == (i, j)));
        let v: Vec<(usize, usize, Vec<u32>)> = {
            let e = self.partage.lire();
            let mut v = vec![];
            for (i, x) in e.appareils.iter().enumerate() {
                v.extend(x.apps.iter().enumerate().filter(|(j, y)| voulu(i, *j, y)).map(|(j, y)| (i, j, y.pids.clone())));
            }
            v
        };
        let lues: Vec<Option<String>> = v.iter().map(|x| x.2.iter().find_map(|p| self.routes.lire(*p, false))).collect();
        let mut e = self.partage.lire();
        let formes: Vec<(String, usize)> = e.appareils.iter().filter(|x| !x.entree).map(|x| (x.id.clone(), x.forme)).collect();
        for ((i, j, _), sortie) in v.into_iter().zip(lues) {
            let ici = e.appareils[i].forme;
            let y = &mut e.appareils[i].apps[j];
            y.forme = sortie.as_ref().map_or(ici, |s| formes.iter().find(|f| f.0.eq_ignore_ascii_case(s)).map_or(0, |f| f.1));
            (y.sortie, y.dirigeable, y.sale) = (sortie, self.routes.marche(), true);
        }
    }
}

#[cfg(test)]
mod essais {
    use super::*;
    use crate::faux::{self, Jeu};

    /// Toute la chaîne, du faux Windows jusqu'aux lignes : dix sorties, vingt-deux flux, trois lignes.
    #[test]
    fn dix_appareils_dont_un_lent() {
        *faux::trouver(0, "Discord").jeu.lock().unwrap() = Jeu::Musique;
        faux::LENT.store(4, SeqCst);
        faux::LENTEUR.store(5000, SeqCst);
        let fil = Fil::lancer(|| Ok(Son::avec(faux::liste(), faux::chemin)), 24, vec![], || {});
        assert!(fil.attendre(Duration::from_secs(10)));
        let mut vue = Vue::default();
        let mut e = fil.partage.lire();
        assert_eq!((e.appareils.len(), e.appareils.iter().map(|x| x.apps.len()).sum::<usize>()), (11, 21), "audiodg n'y est pas");
        vue.refaire(&e.appareils);
        vue.marquer(&mut e.appareils);
        assert_eq!(vue.blocs.len(), 1);
        let v: Vec<&str> = vue.blocs[0].1.iter().map(|r| e.appareils[0].apps[r.membres[0].1].cle.rsplit('\\').next().unwrap()).collect();
        assert_eq!(v, ["discord.exe", "spotify.exe"]);
        drop(e);

        // Un geste : mille positions en une demi-seconde. Windows n'en reçoit qu'une petite partie, mais toujours la dernière.
        let avant = faux::REGLAGES.load(SeqCst);
        for n in 0..=500 {
            let mut e = fil.partage.lire();
            let y = e.appareils[0].apps.iter_mut().find(|y| y.cle.contains("spotify")).unwrap();
            y.vol = n as f32 / 1000.0;
            (y.ordre.vol, y.ordre.quand) = (Some(y.vol), Some(Instant::now()));
            drop(e);
            fil.partage.regler();
            std::thread::sleep(Duration::from_millis(1));
        }
        fil.finir().unwrap().join().unwrap();
        let envois = faux::REGLAGES.load(SeqCst) - avant;
        assert_eq!(*faux::trouver(0, "Spotify").volume.lock().unwrap(), 0.5);
        assert!((2..200).contains(&envois), "{envois} envois");
        faux::LENT.store(u32::MAX, SeqCst);
    }
}
