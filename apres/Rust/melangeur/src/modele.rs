//! Ce que le panneau sait du son, et ce qu'il en montre. Rien ici ne parle à Windows : tout s'essaie avec de faux appareils.
use crate::toile::Icone;
use std::sync::Arc;
use std::time::Instant;

/// En dessous, personne n'entend rien (environ -70 dB) : un flux ouvert mais muet ne compte pas.
pub const SEUIL: f32 = 0.0003;

/// Ce que la personne vient de régler et que Windows ne sait pas encore. Un réglage remplace le précédent : seul le dernier part.
#[derive(Default, Clone)]
pub struct Ordre {
    pub vol: Option<f32>,
    pub muet: Option<bool>,
    pub quand: Option<Instant>,
}
impl Ordre {
    /// Un appareil lent peut redonner l'ancienne valeur juste après un réglage : on ne l'écoute pas tout de suite.
    pub fn frais(&self) -> bool {
        self.vol.is_some() || self.muet.is_some() || self.quand.is_some_and(|q| q.elapsed().as_millis() < 400)
    }
}

/// Un programme sur une sortie, avec tous ses flux (Discord en ouvre plusieurs).
#[derive(Default, Clone)]
pub struct App {
    pub cle: String,
    pub nom: String,
    pub icone: Option<Arc<Icone>>,
    /// Son vrai nom et son image sont lus. Ils coûtent cher : seulement pour ceux qu'on montre.
    pub pret: bool,
    pub systeme: bool,
    pub vol: f32,
    pub muet: bool,
    /// Le niveau, tel que Windows le donne : avant le volume et la coupure. Un programme coupé qui joue se voit donc quand même.
    pub pic: f32,
    /// Son flux est ouvert, même s'il n'en sort rien.
    pub ouvert: bool,
    /// On l'a entendu depuis l'ouverture du panneau.
    pub entendu: bool,
    /// Entendu il y a peu, lors d'une ouverture précédente.
    pub recent: bool,
    /// Coupé ou mis à 0 depuis ce panneau.
    pub coupe: bool,
    /// Faux : il s'est fermé pendant que le panneau est ouvert. Sa ligne reste, éteinte.
    pub la: bool,
    /// Ses programmes : c'est à eux que Windows attache une sortie.
    pub pids: Vec<u32>,
    /// La sortie imposée à cette application ; rien : elle suit celle par défaut.
    pub sortie: Option<String>,
    /// Vrai si Windows sait lui donner une sortie à elle.
    pub dirigeable: bool,
    /// L'image de la sortie qu'elle utilise (voir `audio::forme`).
    pub forme: usize,
    pub ordre: Ordre,
    pub montre: bool,
    pub sale: bool,
}

impl App {
    pub fn eteint(&self) -> bool {
        self.muet || self.vol < 0.005
    }
    /// A-t-il sa place dans la vue simple ?
    pub fn compte(&self) -> bool {
        !copieur(&self.cle) && (self.entendu || self.recent && self.ouvert || self.coupe && self.eteint())
    }
}

#[derive(Default, Clone)]
pub struct Appareil {
    pub id: String,
    pub forme: usize,
    pub nom: String,
    pub entree: bool,
    pub vol: f32,
    pub muet: bool,
    pub pic: f32,
    pub apps: Vec<App>,
    pub ordre: Ordre,
    pub montre: bool,
    pub sale: bool,
}

fn fichier(cle: &str) -> &str {
    cle.rsplit('\\').next().unwrap_or(cle)
}
/// Le moteur audio de Windows. Des pilotes y font passer le son des autres : ce n'est jamais un programme à régler.
pub fn moteur(cle: &str) -> bool {
    fichier(cle) == "audiodg.exe"
}
/// Un mélangeur virtuel rejoue le son des autres programmes : le montrer avec eux ferait doublon. Reste dans « Tout afficher ».
pub fn copieur(cle: &str) -> bool {
    fichier(cle) == "steelseriessonar.exe"
}

/// Une ligne de programme. `membres` : le même programme sur plusieurs sorties, réglé d'un seul geste.
#[derive(Clone, PartialEq, Debug)]
pub struct Rang {
    pub membres: Vec<(usize, usize)>,
}

/// Les lignes montrées. Panneau ouvert, elle ne fait que s'allonger : rien ne disparaît, rien ne change de rang.
#[derive(Default, Clone, PartialEq, Debug)]
pub struct Vue {
    pub tout: bool,
    pub blocs: Vec<(usize, Vec<Rang>)>,
}

impl Vue {
    pub fn refaire(&mut self, a: &[Appareil]) {
        self.blocs.clear();
        self.completer(a, false);
    }

    /// Ajoute ce qui manque. `en_tete` : les nouvelles lignes se mettent sous le nom de l'appareil plutôt qu'à la fin. Vrai si une ligne s'ajoute.
    pub fn completer(&mut self, a: &[Appareil], en_tete: bool) -> bool {
        let avant = self.compter();
        for (i, x) in a.iter().enumerate() {
            // La sortie par défaut est toujours là, la première.
            if self.tout || i == 0 && !x.entree {
                self.bloc(i, en_tete);
            }
            let mut v: Vec<usize> = (0..x.apps.len()).filter(|j| x.apps[*j].pret && (self.tout || x.apps[*j].compte()) && !self.a((i, *j))).collect();
            v.sort_by_key(|j| (x.apps[*j].systeme, x.apps[*j].nom.to_lowercase()));
            for j in v {
                // Le même programme, réglé pareil sur une autre sortie : une seule ligne règle les deux, et ce qu'elle dit est vrai pour les deux.
                // Réglé autrement, il garde sa ligne sous l'autre appareil : un seul chiffre mentirait.
                let app = &x.apps[j];
                let pareil = |r: &Rang| {
                    let y = &a[r.membres[0].0].apps[r.membres[0].1];
                    y.cle == app.cle && y.muet == app.muet && (y.vol - app.vol).abs() < 0.005
                };
                if !self.tout {
                    if let Some(r) = self.blocs.iter_mut().flat_map(|b| &mut b.1).find(|r| pareil(r)) {
                        r.membres.push((i, j));
                        continue;
                    }
                }
                let b = self.bloc(i, en_tete);
                let r = Rang { membres: vec![(i, j)] };
                if en_tete { b.insert(0, r) } else { b.push(r) }
            }
        }
        self.compter() != avant
    }

    /// Les lignes d'un appareil ; sa carte se crée s'il le faut, après celle de la sortie par défaut.
    fn bloc(&mut self, i: usize, en_tete: bool) -> &mut Vec<Rang> {
        let n = self.blocs.iter().position(|b| b.0 == i).unwrap_or_else(|| {
            let n = if en_tete { self.blocs.len().min(1) } else { self.blocs.len() };
            self.blocs.insert(n, (i, vec![]));
            n
        });
        &mut self.blocs[n].1
    }

    fn a(&self, m: (usize, usize)) -> bool {
        self.blocs.iter().flat_map(|b| &b.1).any(|r| r.membres.contains(&m))
    }
    /// Lignes et sorties réunies : une sortie de plus dans une ligne change aussi ce qui est écrit.
    fn compter(&self) -> usize {
        self.blocs.iter().map(|b| 1 + b.1.iter().map(|r| r.membres.len()).sum::<usize>()).sum()
    }
    pub fn rang(&self, m: (usize, usize)) -> Option<&Rang> {
        self.blocs.iter().flat_map(|b| &b.1).find(|r| r.membres[0] == m)
    }
    /// Dit au fil du son ce qui est à l'écran : lui seul est lu à chaque image.
    pub fn marquer(&self, a: &mut [Appareil]) {
        for (i, x) in a.iter_mut().enumerate() {
            x.montre = self.blocs.iter().any(|b| b.0 == i);
            for (j, y) in x.apps.iter_mut().enumerate() {
                y.montre = self.a((i, j));
            }
        }
    }
}

/// Ce qu'on garde d'une ouverture à l'autre, en mémoire seulement.
pub struct Souvenir {
    pub appareil: String,
    pub cle: String,
    pub coupe: bool,
    pub quand: Instant,
}

/// À la fermeture. Un programme coupé d'ici puis fermé reste coupé pour Windows : on s'en souvient aussi.
pub fn retenir(avant: Vec<Souvenir>, a: &[Appareil]) -> Vec<Souvenir> {
    let mut v: Vec<Souvenir> = avant.into_iter().filter(|s| s.coupe && !a.iter().any(|x| x.id == s.appareil && x.apps.iter().any(|y| y.cle == s.cle))).collect();
    for x in a {
        for y in &x.apps {
            let coupe = y.coupe && y.eteint();
            if coupe || y.entendu {
                v.push(Souvenir { appareil: x.id.clone(), cle: y.cle.clone(), coupe, quand: Instant::now() });
            }
        }
    }
    let trop = v.len().saturating_sub(40);
    v.drain(..trop);
    v
}
/// À l'ouverture : dix minutes, le temps d'un appel où l'on revient baisser quelqu'un entre deux phrases.
pub fn rappeler(s: &[Souvenir], appareil: &str, app: &mut App) {
    if let Some(s) = s.iter().find(|s| s.appareil == appareil && s.cle == app.cle) {
        app.coupe = s.coupe;
        app.recent = s.quand.elapsed().as_secs() < 600;
    }
}

#[cfg(test)]
pub mod essais {
    use super::*;

    fn app(nom: &str, vol: f32, entendu: bool) -> App {
        let cle = if nom == "*" { "*systeme".into() } else { format!(r"c:\p\{}.exe", nom.to_lowercase()) };
        App { cle, nom: nom.into(), systeme: nom == "*", vol, entendu, ouvert: entendu, pret: true, la: true, ..Default::default() }
    }
    fn sortie(nom: &str, apps: Vec<App>) -> Appareil {
        Appareil { id: nom.into(), nom: nom.into(), vol: 1.0, apps, ..Default::default() }
    }
    /// La capture de la personne qui a testé : Discord et Spotify jouent sur Sonar, qui recopie tout vers le casque.
    pub fn capture() -> Vec<Appareil> {
        let sys = || vec![app("*", 1.0, false)];
        let mut v = vec![
            sortie("Sonar", vec![app("Claude", 1.0, false), app("Discord", 1.0, true), app("Spotify", 0.42, true), app("SteelSeriesSonar", 1.0, true), app("wallpaper64", 1.0, false), app("*", 1.0, false)]),
            sortie("NVIDIA", sys()),
            sortie("DualSense", sys()),
            sortie("PD100X", sys()),
            sortie("PRO X 2", vec![app("Claude", 1.0, false), app("Discord", 1.0, false), app("Spotify", 0.42, false), app("Steam", 1.0, false), app("SteelSeriesSonar", 1.0, true), app("wallpaper64", 1.0, false), app("*", 0.96, false)]),
            sortie("NVIDIA 2", sys()),
            sortie("Sonar 2", sys()),
            sortie("Sonar 3", sys()),
            sortie("Sonar 4", sys()),
            sortie("Sonar 5", sys()),
        ];
        v.push(Appareil { entree: true, ..sortie("Micro", vec![]) });
        v
    }
    fn noms(v: &Vue, a: &[Appareil]) -> Vec<String> {
        v.blocs.iter().flat_map(|(i, r)| std::iter::once(format!("[{}]", a[*i].nom)).chain(r.iter().map(|r| a[r.membres[0].0].apps[r.membres[0].1].nom.clone()))).collect()
    }
    fn vue(a: &[Appareil]) -> Vue {
        let mut v = Vue::default();
        v.refaire(a);
        v
    }

    #[test]
    fn la_capture_tient_en_trois_lignes() {
        let a = capture();
        assert_eq!(noms(&vue(&a), &a), ["[Sonar]", "Discord", "Spotify"]);
    }
    #[test]
    fn sans_rien_qui_joue_il_reste_la_sortie_par_defaut() {
        let mut a = capture();
        a.iter_mut().flat_map(|x| &mut x.apps).for_each(|y| y.entendu = false);
        assert_eq!(noms(&vue(&a), &a), ["[Sonar]"]);
    }
    #[test]
    fn tout_afficher_montre_chaque_appareil_et_le_micro() {
        let a = capture();
        let mut v = Vue { tout: true, ..Default::default() };
        v.refaire(&a);
        assert_eq!(v.blocs.len(), 11);
        assert_eq!(v.blocs.iter().map(|b| b.1.len()).sum::<usize>(), 21);
        assert!(v.blocs.iter().flat_map(|b| &b.1).all(|r| r.membres.len() == 1), "chaque ligne ne règle que sa sortie");
    }
    #[test]
    fn un_programme_sur_deux_sorties_reglees_pareil_fait_une_ligne() {
        let mut a = capture();
        a[4].apps[1].entendu = true;
        let v = vue(&a);
        assert_eq!(noms(&v, &a), ["[Sonar]", "Discord", "Spotify"]);
        assert_eq!(v.rang((0, 1)).unwrap().membres, [(0, 1), (4, 1)]);
        // Spotify ne sonne que sur Sonar : sa ligne ne touche pas à l'autre.
        assert_eq!(v.rang((0, 2)).unwrap().membres, [(0, 2)]);
    }
    #[test]
    fn regle_autrement_il_garde_deux_lignes() {
        let mut a = capture();
        (a[4].apps[1].entendu, a[4].apps[1].vol) = (true, 0.3);
        assert_eq!(noms(&vue(&a), &a), ["[Sonar]", "Discord", "Spotify", "[PRO X 2]", "Discord"]);
    }
    #[test]
    fn une_ligne_montree_ne_bouge_plus() {
        for en_tete in [false, true] {
            let mut a = capture();
            let mut v = vue(&a);
            let avant: Vec<Rang> = v.blocs[0].1.clone();
            // Discord se tait, Spotify se ferme : rien ne change.
            (a[0].apps[1].pic, a[0].apps[2].la) = (0.0, false);
            assert!(!v.completer(&a, en_tete));
            // Claude se met à sonner, puis Steam sur l'autre sortie.
            a[0].apps[0].entendu = true;
            a[4].apps[3].entendu = true;
            assert!(v.completer(&a, en_tete));
            let apres = &v.blocs[0].1;
            assert_eq!(apres.len(), 3);
            assert_eq!(if en_tete { &apres[1..] } else { &apres[..2] }, avant, "les anciennes lignes restent ensemble, dans l'ordre");
            assert_eq!((v.blocs[0].0, v.blocs[1].0), (0, 4), "la sortie par défaut reste la première");
        }
    }
    #[test]
    fn un_programme_sans_nom_ni_image_attend() {
        let mut a = capture();
        a[0].apps[2].pret = false;
        assert_eq!(noms(&vue(&a), &a), ["[Sonar]", "Discord"]);
    }
    #[test]
    fn coupe_d_ici_on_le_retrouve_meme_arrete() {
        let mut a = capture();
        (a[0].apps[2].muet, a[0].apps[2].coupe) = (true, true);
        // Coupé ailleurs et à l'arrêt : il reste dans « Tout afficher ».
        a[0].apps[0].muet = true;
        let s = retenir(vec![], &a);
        let mut b = capture();
        b[0].apps[0].muet = true;
        for y in &mut b[0].apps {
            y.entendu = false;
            y.ouvert = false;
            y.muet |= y.nom == "Spotify";
            rappeler(&s, "Sonar", y);
        }
        assert_eq!(noms(&vue(&b), &b), ["[Sonar]", "Spotify"]);
        // Rétabli ailleurs entre-temps : il n'a plus de raison d'être là.
        b[0].apps[2].muet = false;
        assert_eq!(noms(&vue(&b), &b), ["[Sonar]"]);
        // Fermé : on s'en souvient quand même, Windows aussi.
        b[0].apps.remove(2);
        assert!(retenir(s, &b).iter().any(|s| s.coupe && s.cle.contains("spotify")));
    }
    #[test]
    fn entendu_il_y_a_peu_et_encore_ouvert_il_revient() {
        let s = retenir(vec![], &capture());
        let mut b = capture();
        for y in &mut b[0].apps {
            // Discord est toujours en appel, mais personne ne parle ; Spotify est en pause.
            (y.entendu, y.ouvert) = (false, y.nom == "Discord");
            rappeler(&s, "Sonar", y);
        }
        assert_eq!(noms(&vue(&b), &b), ["[Sonar]", "Discord"]);
    }
    #[test]
    fn audiodg_n_est_pas_un_programme() {
        assert!(moteur(r"c:\windows\system32\audiodg.exe") && !moteur(r"c:\p\discord.exe"));
    }
}
