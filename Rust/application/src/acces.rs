//! Ce que les lecteurs d'écran voient de la fenêtre. Rien n'est fait tant qu'aucun ne le demande.
use crate::app::*;
use crate::batteries::TAILLE;
use crate::elements::*;
use crate::fenetre::avec;
use accesskit::{Action as Geste, ActionData, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Role as Genre, Toggled, TreeId, TreeInfo, TreeUpdate};
use accesskit_windows::Adapter;
use std::cell::RefCell;
use std::sync::Mutex;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::WindowsAndMessaging::*;

pub const M_ACCES: u32 = WM_APP + 3;
const RACINE: NodeId = NodeId(1);
const MESSAGE: NodeId = NodeId(9);
const VUES: [Quoi; 7] = [Quoi::Bandeau, Quoi::Menu, Quoi::Page, Quoi::Pied, Quoi::Volet, Quoi::Dedans, Quoi::Liste];
const PAR_VUE: u64 = 100_000;
const TEXTES: u64 = 50_000;

thread_local! { static LECTEUR: RefCell<Option<Adapter>> = const { RefCell::new(None) }; }
/// Ce que le lecteur d'écran a demandé ; il parle depuis un autre fil.
static DEMANDES: Mutex<Vec<ActionRequest>> = Mutex::new(vec![]);

struct Facteur(isize);
impl ActionHandler for Facteur {
    fn do_action(&mut self, r: ActionRequest) {
        DEMANDES.lock().unwrap_or_else(|e| e.into_inner()).push(r);
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as _)), M_ACCES, WPARAM(0), LPARAM(0)) };
    }
}
struct Premier;
impl ActivationHandler for Premier {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        avec(|a| arbre(a))
    }
}

/// La réponse à WM_GETOBJECT.
pub fn demande(f: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let r = LECTEUR.with(|x| {
        let mut x = x.try_borrow_mut().ok()?;
        x.get_or_insert_with(|| Adapter::new(f, unsafe { GetForegroundWindow() } == f, Facteur(f.0 as isize))).handle_wm_getobject(w, l, &mut Premier)
    });
    r.map(|r| r.into())
}
/// La fenêtre a changé : le dire, si quelqu'un écoute.
pub fn dire() {
    let quoi = LECTEUR.with(|x| {
        let mut x = x.try_borrow_mut().ok()?;
        let a = x.as_mut()?;
        avec(|a| std::mem::take(&mut a.change)).filter(|c| *c)?;
        let neuf = avec(|a| arbre(a))?;
        a.update_if_active(|| neuf)
    });
    if let Some(q) = quoi {
        q.raise();
    }
}
pub fn activer(oui: bool) {
    let quoi = LECTEUR.with(|x| x.try_borrow_mut().ok()?.as_mut()?.update_window_focus_state(oui));
    if let Some(q) = quoi {
        q.raise();
    }
}
pub fn fermer() {
    LECTEUR.with(|x| x.borrow_mut().take());
}
/// Fait ce que le lecteur d'écran a demandé.
pub fn obeir(a: &mut App) -> Result<()> {
    let v = std::mem::take(&mut *DEMANDES.lock().unwrap_or_else(|e| e.into_inner()));
    for d in v {
        let n = d.target_node.0;
        let Some(q) = (n / PAR_VUE).checked_sub(1).and_then(|i| VUES.get(i as usize)) else { continue };
        let n = (n % PAR_VUE) as usize;
        let Some(z) = a.vue(*q).dessin.zones.get(n).cloned() else { continue };
        match (d.action, d.data) {
            (Geste::Focus, _) if z.role == Role::Champ => a.activer(*q, n)?,
            (Geste::Focus, _) => a.viser_clavier(*q, n)?,
            (Geste::Click, _) => a.activer(*q, n)?,
            (Geste::SetValue, Some(ActionData::Value(s))) if z.role == Role::Champ => {
                a.activer(*q, n)?;
                a.ecrire(s.to_string(), s.chars().count())?;
            }
            (Geste::SetValue, Some(ActionData::NumericValue(v))) if z.role == Role::Curseur => {
                let (_, mini, maxi) = bornes(a, &z);
                a.regler(&z.action, ((v - mini) / (maxi - mini)).clamp(0.0, 1.0) as f32, true)?;
            }
            (g @ (Geste::Increment | Geste::Decrement), _) if z.role == Role::Curseur => {
                let (v, mini, maxi) = bornes(a, &z);
                let pas = if let Action::Curseur(g) = &z.action { g.pas.max(1) as f64 } else if z.action == Action::Verre { 5.0 } else { 1.0 } * if g == Geste::Increment { 1.0 } else { -1.0 };
                a.regler(&z.action, ((v + pas - mini) / (maxi - mini)).clamp(0.0, 1.0) as f32, true)?;
            }
            _ => {}
        }
    }
    Ok(())
}
fn bornes(a: &App, z: &Zone) -> (f64, f64, f64) {
    if let Action::Curseur(g) = &z.action {
        return (g.valeur as f64, g.mini as f64, g.maxi as f64);
    }
    if z.action == Action::Verre { (a.e.prefs.verre as f64, 0.0, 100.0) } else { (a.e.taille_logos as f64, TAILLE.0 as f64, TAILLE.1 as f64) }
}

fn cadre(r: RECT) -> accesskit::Rect {
    accesskit::Rect { x0: r.left as f64, y0: r.top as f64, x1: r.right as f64, y1: r.bottom as f64 }
}
pub fn arbre(a: &App) -> TreeUpdate {
    let mut nodes = vec![];
    let mut haut = vec![];
    let mut focus = RACINE;
    for (i, q) in VUES.iter().enumerate() {
        if (*q == Quoi::Volet && a.ouvert.is_none()) || (matches!(q, Quoi::Pied | Quoi::Dedans | Quoi::Liste) && !a.vue(*q).visible) {
            continue;
        }
        let base = (i as u64 + 1) * PAR_VUE;
        let v = a.vue(*q);
        let mut enfants: Vec<(i32, i32, NodeId)> = vec![];
        for (n, z) in v.dessin.zones.iter().enumerate() {
            let id = NodeId(base + n as u64);
            let r = v.rect_ecran(z.r);
            // Une ligne à choisir dans une liste, plutôt qu'un menu à ouvrir.
            let choix = *q == Quoi::Liste || matches!(z.action, Action::ChoisirProfil(..) | Action::VoirProfil(_) | Action::SauverDans(_) | Action::Choisir(..));
            let mut x = Node::new(match z.role {
                Role::Onglet => Genre::Tab,
                Role::Interrupteur => Genre::Switch,
                Role::Choix if choix => Genre::RadioButton,
                Role::Choix => Genre::ComboBox,
                Role::Champ if matches!(z.action, Action::Saisir(crate::etat::Champ::Dpi | crate::etat::Champ::Libre(_))) => Genre::TextInput,
                Role::Champ => Genre::SearchInput,
                Role::Curseur => Genre::Slider,
                Role::Bouton | Role::Lien | Role::Case => Genre::Button,
            });
            x.set_label(z.nom.clone());
            x.set_bounds(cadre(r));
            if !z.aide.is_empty() && z.aide != z.nom {
                x.set_description(z.aide.clone());
            }
            if z.actif {
                x.add_action(Geste::Focus);
                if !matches!(z.role, Role::Champ | Role::Curseur) {
                    x.add_action(Geste::Click);
                }
            } else {
                x.set_disabled();
            }
            match z.role {
                Role::Interrupteur => x.set_toggled(Toggled::from(z.etat)),
                Role::Choix if choix => x.set_toggled(Toggled::from(z.etat)),
                Role::Onglet => x.set_selected(z.etat),
                // Un bouton choisi parmi d'autres : « Sombre », « Cartes ».
                Role::Bouton if z.etat => x.set_toggled(Toggled::True),
                Role::Champ => {
                    if let Action::Saisir(c) = z.action {
                        x.set_value(a.e.valeur_champ(c));
                    }
                    x.add_action(Geste::SetValue);
                }
                Role::Curseur => {
                    let (v, mini, maxi) = bornes(a, z);
                    x.set_numeric_value(v);
                    x.set_min_numeric_value(mini);
                    x.set_max_numeric_value(maxi);
                    for g in [Geste::SetValue, Geste::Increment, Geste::Decrement] {
                        x.add_action(g);
                    }
                }
                _ => {}
            }
            let saisi = z.role == Role::Champ && a.e.saisie.is_some_and(|c| z.action == Action::Saisir(c));
            if saisi || (a.e.saisie.is_none() && a.focus == Some((*q, n))) {
                focus = id;
            }
            enfants.push((r.top, r.left, id));
            nodes.push((id, x));
        }
        for (n, c) in v.dessin.cmds.iter().enumerate() {
            let (s, r, taille) = match c {
                Cmd::Texte(s, r, t) => (s.clone(), *r, t.size),
                Cmd::Riche(m, r, t) => (m.iter().map(|m| m.0.as_str()).collect(), *r, t.size),
                _ => continue,
            };
            // Déjà dit par le nom de la ligne ou du bouton.
            if s.trim().is_empty() || v.dessin.zones.iter().any(|z| z.nom == s && z.role != Role::Interrupteur) {
                continue;
            }
            let id = NodeId(base + TEXTES + n as u64);
            let mut x = Node::new(if taille >= 18.0 && *q == Quoi::Page { Genre::Heading } else { Genre::Label });
            // Un texte se lit par sa valeur, un titre par son nom.
            if x.role() == Genre::Heading { x.set_label(s) } else { x.set_value(s) }
            let r = v.rect_ecran(r);
            x.set_bounds(cadre(r));
            enfants.push((r.top, r.left, id));
            nodes.push((id, x));
        }
        // De haut en bas, puis de gauche à droite.
        enfants.sort();
        let id = NodeId(10 + i as u64);
        let mut x = Node::new(match q {
            Quoi::Menu => Genre::TabList,
            Quoi::Volet if a.ouvert == Some(Volet::Fiche) => Genre::Dialog,
            _ => Genre::Group,
        });
        if *q == Quoi::Page {
            x.set_label(a.e.page.nom());
        } else if x.role() == Genre::Dialog {
            x.set_label(a.e.fiche.titre.clone());
        }
        x.set_children(enfants.into_iter().map(|e| e.2).collect::<Vec<_>>());
        haut.push(id);
        nodes.push((id, x));
    }
    if !a.texte_message.is_empty() {
        let mut x = Node::new(Genre::Status);
        x.set_value(a.texte_message.clone());
        x.set_live(Live::Polite);
        haut.push(MESSAGE);
        nodes.push((MESSAGE, x));
    }
    let mut x = Node::new(Genre::Window);
    x.set_label("Opti Monor");
    x.set_children(haut);
    nodes.push((RACINE, x));
    TreeUpdate { nodes, tree: Some(TreeInfo::new(RACINE)), tree_id: TreeId::ROOT, focus }
}
