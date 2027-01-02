//! Une application et tout ce qu'elle a lancé pour elle : une seule ligne, comme dans Windows. Rien ici ne regarde le PC.
use crate::releve::{Cle, Proc};
use crate::vital::dossier_de_windows;
use std::collections::HashMap;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Section {
    Applis,
    Fond,
    Windows,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Total {
    pub cpu: f32,
    pub memoire: u64,
    pub disque: f64,
    pub reseau: Option<f64>,
    pub gpu: f32,
}
impl Total {
    pub fn de(p: &Proc) -> Total {
        Total { cpu: p.cpu, memoire: p.memoire, disque: p.disque, reseau: p.reseau, gpu: p.gpu }
    }
    fn plus(&mut self, p: &Proc) {
        self.cpu = (self.cpu + p.cpu).min(100.0);
        self.memoire += p.memoire;
        self.disque += p.disque;
        self.reseau = match (self.reseau, p.reseau) {
            (None, x) | (x, None) => x,
            (Some(a), Some(b)) => Some(a + b),
        };
        self.gpu = (self.gpu + p.gpu).min(100.0);
    }
}
#[derive(Clone, Debug)]
pub struct Groupe {
    pub section: Section,
    /// Le premier est celui qui a lancé les autres ; ils suivent dans l'ordre de leur ouverture.
    pub membres: Vec<usize>,
    pub total: Total,
}
impl Groupe {
    pub fn cle(&self, v: &[Proc]) -> Cle {
        v[self.membres[0]].cle
    }
}
fn meme_chemin(a: &Proc, b: &Proc) -> bool {
    match (&a.chemin, &b.chemin) {
        (Some(x), Some(y)) => x.as_os_str().eq_ignore_ascii_case(y.as_os_str()),
        _ => false,
    }
}
fn chez_windows(p: &Path) -> bool {
    p.to_string_lossy().to_lowercase().starts_with(&format!("{}\\", dossier_de_windows()))
}
/// Nos programmes : chacun a sa ligne, même quand l'un a lancé l'autre. Sinon « Fin de tâche » sur Opti Monor emporterait la barre avec lui.
fn a_nous(p: &Proc) -> bool {
    ["optimonorrust.exe", "barre.exe", "batteries.exe", "taches.exe", "melangeur.exe", "dossiers.exe"].iter().any(|n| p.nom.eq_ignore_ascii_case(n))
}
/// Celui-ci fait-il partie de l'application de son père ?
fn avec_son_pere(e: &Proc, p: &Proc) -> bool {
    // Tout part de l'Explorateur et des services : ce ne sont pas des applications.
    if e.session != p.session || ["explorer.exe", "services.exe", "svchost.exe", "winlogon.exe", "wininit.exe", "userinit.exe", "sihost.exe", "taskhostw.exe", "taches-relais.exe"].iter().any(|n| p.nom.eq_ignore_ascii_case(n)) {
        return false;
    }
    // Un autre exemplaire du même programme reste avec lui.
    if a_nous(e) && a_nous(p) && !meme_chemin(e, p) {
        return false;
    }
    if ["conhost.exe", "openconsole.exe", "msedgewebview2.exe"].iter().any(|n| e.nom.eq_ignore_ascii_case(n)) || meme_chemin(e, p) || e.paquet.is_some() && e.paquet == p.paquet {
        return true;
    }
    // Rangé dans le dossier de son père, ou plus bas.
    let (Some(e), Some(p)) = (&e.chemin, &p.chemin) else { return false };
    let Some(d) = p.parent().filter(|d| d.parent().is_some() && !chez_windows(p)) else { return false };
    e.to_string_lossy().to_lowercase().starts_with(&format!("{}\\", d.to_string_lossy().to_lowercase().trim_end_matches('\\')))
}
pub fn grouper(v: &[Proc]) -> Vec<Groupe> {
    let par_pid: HashMap<u32, usize> = v.iter().enumerate().map(|(i, p)| (p.cle.pid, i)).collect();
    let pere = |i: usize| par_pid.get(&v[i].pere).copied().filter(|p| *p != i && v[*p].cle.cree <= v[i].cle.cree && avec_son_pere(&v[i], &v[*p]));
    let mut chefs: HashMap<usize, usize> = HashMap::new();
    let mut g: Vec<Groupe> = vec![];
    let mut ordre: Vec<usize> = (0..v.len()).collect();
    ordre.sort_by_key(|i| (v[*i].cle.cree, v[*i].cle.pid));
    for i in ordre {
        // Les pères sont plus anciens : ils sont déjà rangés.
        match pere(i).and_then(|p| chefs.get(&p).copied()) {
            Some(n) => {
                g[n].membres.push(i);
                g[n].total.plus(&v[i]);
                chefs.insert(i, n);
            }
            None => {
                chefs.insert(i, g.len());
                g.push(Groupe { section: Section::Fond, membres: vec![i], total: Total::de(&v[i]) });
            }
        }
    }
    for g in &mut g {
        let chef = &v[g.membres[0]];
        g.section = if g.membres.iter().any(|m| !v[*m].fenetres.is_empty()) {
            Section::Applis
        } else if chef.vital || chef.chemin.as_ref().is_none_or(|c| chez_windows(c)) {
            Section::Windows
        } else {
            Section::Fond
        };
    }
    g
}

#[cfg(test)]
pub mod essais {
    use super::*;
    use crate::releve::Fenetre;
    use std::sync::Arc;
    pub fn proc(pid: u32, pere: u32, chemin: &str) -> Proc {
        let nom = chemin.rsplit('\\').next().unwrap();
        Proc { cle: Cle { pid, cree: pid as i64 }, pere, nom: nom.into(), session: 1, cpu: 1.0, memoire: 10, chemin: chemin.contains('\\').then(|| Arc::new(chemin.into())), ..Default::default() }
    }
    fn montrer(v: &[Proc]) -> Vec<(Section, Vec<u32>)> {
        grouper(v).iter().map(|g| (g.section, g.membres.iter().map(|m| v[*m].cle.pid).collect())).collect()
    }
    #[test]
    fn nos_programmes_restent_separes() {
        let l = "D:\\Opti Monor\\Application\\Lanceur";
        let mut v = vec![proc(10, 1, "D:\\Opti Monor\\OptiMonorRust.exe")];
        v.extend(["Barre.exe", "Batteries.exe", "Taches.exe", "Melangeur.exe", "Dossiers.exe"].iter().enumerate().map(|(i, n)| proc(20 + i as u32, 10, &format!("{l}\\{n}"))));
        // La barre a ouvert les logos ; le gestionnaire, une aide à lui.
        v.push(proc(30, 20, &format!("{l}\\Batteries.exe")));
        v.push(proc(31, 22, &format!("{l}\\Taches.exe")));
        v.push(proc(32, 10, &format!("{l}\\outil.exe")));
        assert_eq!(montrer(&v).into_iter().map(|g| g.1).collect::<Vec<_>>(), [vec![10, 32], vec![20], vec![21], vec![22, 31], vec![23], vec![24], vec![30]]);
    }
    #[test]
    fn comme_windows() {
        let w = dossier_de_windows();
        let mut v = vec![
            proc(10, 1, &format!("{w}\\explorer.exe")),
            proc(20, 10, "C:\\Jeux\\Nav\\nav.exe"),
            proc(21, 20, "C:\\Jeux\\Nav\\nav.exe"),
            proc(22, 21, "C:\\Jeux\\Nav\\outils\\aide.exe"),
            proc(23, 20, "C:\\Autre\\lecteur.exe"),
            proc(24, 23, &format!("{w}\\System32\\conhost.exe")),
            proc(30, 1, "Registry"),
            proc(40, 10, "C:\\Jeux\\Nav\\nav.exe"),
        ];
        v[2].fenetres.push(Fenetre { f: 1, titre: "x".into(), figee: false });
        assert_eq!(montrer(&v), [(Section::Windows, vec![10]), (Section::Applis, vec![20, 21, 22]), (Section::Fond, vec![23, 24]), (Section::Windows, vec![30]), (Section::Fond, vec![40])]);
        let g = grouper(&v);
        assert_eq!((g[1].total.cpu, g[1].total.memoire, g[1].total.reseau), (3.0, 30, None));
        // Un numéro qui a resservi : ce « père » est né après lui.
        v[1].cle.cree = 1000;
        assert_eq!(montrer(&v).iter().find(|g| g.1.contains(&21)).unwrap().1, [21, 22]);
        // Un programme à la racine d'un disque n'est pas le père de tout le disque.
        let v = [proc(1, 0, "D:\\a.exe"), proc(2, 1, "D:\\Jeux\\b.exe")];
        assert_eq!(grouper(&v).len(), 2);
    }
}
