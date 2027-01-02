//! Ce que les lecteurs d'écran voient de la recherche : le champ, les résultats, et celui qui est choisi. Rien n'est fait tant qu'aucun ne le demande.
use super::*;
use accesskit::{Action as Geste, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Role as Genre, TreeId, TreeInfo, TreeUpdate};
use accesskit_windows::Adapter;

pub const M_ACCES: u32 = WM_APP + 23;
const RACINE: NodeId = NodeId(1);
const CHAMP_ID: NodeId = NodeId(2);
const LISTE_ID: NodeId = NodeId(3);
const DIT: NodeId = NodeId(4);
const LIGNES: u64 = 100;

thread_local! { static LECTEUR: RefCell<Option<Adapter>> = const { RefCell::new(None) }; }
static DEMANDES: Mutex<Vec<(u64, Geste)>> = Mutex::new(vec![]);

struct Facteur(isize);
impl ActionHandler for Facteur {
    fn do_action(&mut self, r: ActionRequest) {
        DEMANDES.lock().unwrap_or_else(|e| e.into_inner()).push((r.target_node.0, r.action));
        let _ = unsafe { PostMessageW(Some(HWND(self.0 as _)), M_ACCES, WPARAM(0), LPARAM(0)) };
    }
}
fn arbre_ici() -> Option<TreeUpdate> {
    ICI.with(|c| c.try_borrow().ok()?.as_ref().map(arbre))
}
struct Premier;
impl ActivationHandler for Premier {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        arbre_ici()
    }
}
/// La réponse à WM_GETOBJECT.
pub fn demande(f: HWND, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let r = LECTEUR.with(|x| x.try_borrow_mut().ok()?.get_or_insert_with(|| Adapter::new(f, unsafe { GetForegroundWindow() } == f, Facteur(f.0 as isize))).handle_wm_getobject(w, l, &mut Premier));
    r.map(|r| r.into())
}
/// Après chaque message : ce qui a changé, si quelqu'un écoute.
pub fn dire() {
    let quoi = LECTEUR.with(|x| {
        let mut x = x.try_borrow_mut().ok()?;
        let a = x.as_mut()?;
        let change = ICI.with(|c| c.try_borrow_mut().ok().and_then(|mut c| c.as_mut().map(|c| std::mem::take(&mut c.change))));
        change.filter(|c| *c)?;
        let neuf = arbre_ici()?;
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
pub fn obeir(c: &mut Chercheur) -> Result<()> {
    for (n, geste) in std::mem::take(&mut *DEMANDES.lock().unwrap_or_else(|e| e.into_inner())) {
        let Some(n) = n.checked_sub(LIGNES).map(|n| n as usize).filter(|n| *n < c.lignes.len()) else { continue };
        match geste {
            Geste::Click => c.ouvrir_ligne(n, false)?,
            Geste::Focus => {
                (c.choisi, c.parcourt) = (n, true);
                c.peindre(true)?;
            }
            _ => {}
        }
    }
    Ok(())
}

fn arbre(c: &Chercheur) -> TreeUpdate {
    let mut p = POINT::default();
    let _ = unsafe { ClientToScreen(c.f, &mut p) };
    let v = c.verre.target().rect;
    let cadre = |r: Rect| {
        let (x, y) = (p.x as f64 + (v.x + r.x * c.k) as f64, p.y as f64 + (v.y + r.y * c.k) as f64);
        accesskit::Rect { x0: x, y0: y, x1: x + (r.w * c.k) as f64, y1: y + (r.h * c.k) as f64 }
    };
    let mut champ = Node::new(Genre::SearchInput);
    champ.set_label(t("Recherche"));
    champ.set_description(t("Applications, réglages, fichiers, calculs…"));
    champ.set_value(c.question());
    champ.set_bounds(cadre(CHAMP));
    champ.add_action(Geste::Focus);
    let mut liste = Node::new(Genre::ListBox);
    liste.set_label(t(if c.question().trim().is_empty() { "Tes applications" } else { "Résultats" }));
    let vues = c.lignes.iter().zip(&c.zones).enumerate();
    let mut nodes: Vec<(NodeId, Node)> = vues.map(|(n, (l, z))| {
        let mut x = Node::new(Genre::ListBoxOption);
        x.set_label(l.nom.clone());
        if !l.detail.is_empty() {
            x.set_description(l.detail.clone());
        }
        x.set_selected(n == c.choisi);
        x.set_bounds(cadre(*z));
        x.add_action(Geste::Focus);
        x.add_action(Geste::Click);
        (NodeId(LIGNES + n as u64), x)
    }).collect();
    liste.set_children(nodes.iter().map(|x| x.0).collect::<Vec<_>>());
    // Ce que donne la frappe, sans quitter le champ.
    let mut dit = Node::new(Genre::Label);
    dit.set_live(Live::Polite);
    if let Some(l) = c.lignes.get(c.choisi).filter(|_| !c.question().trim().is_empty() && !c.parcourt) {
        dit.set_value(if l.detail.is_empty() { l.nom.clone() } else { format!("{}, {}", l.nom, l.detail) });
    }
    let mut racine = Node::new(Genre::Window);
    racine.set_label("Opti Monor");
    racine.set_children(vec![CHAMP_ID, LISTE_ID, DIT]);
    let focus = nodes.get(c.choisi).filter(|_| c.parcourt).map_or(CHAMP_ID, |x| x.0);
    nodes.extend([(RACINE, racine), (CHAMP_ID, champ), (LISTE_ID, liste), (DIT, dit)]);
    TreeUpdate { nodes, tree: Some(TreeInfo::new(RACINE)), tree_id: TreeId::ROOT, focus }
}
