# Gestionnaire des tâches

Le gestionnaire des tâches léger d'Opti Monor : `Taches.exe`, un programme à part. Il s'ouvre sans droits d'administrateur et ne laisse rien en mémoire une fois fermé.

| Fichier | Contenu |
| --- | --- |
| `appli.rs` | l'état de la fenêtre, ce que fait chaque geste, le clavier et les menus |
| `pages.rs`, `toile.rs`, `themes.rs` | ce qui se voit |
| `fenetre.rs`, `menu.rs` | les messages de Windows, le menu dessiné par la fenêtre |
| `releve.rs`, `groupes.rs`, `fiches.rs` | les processus, leur réunion par application, leurs noms et icônes |
| `perf.rs` | processeur, mémoire, disques, réseau, carte graphique |
| `actions.rs`, `vital.rs` | fermer, arrêter, priorité, cœurs ; ce qui ne s'arrête jamais |
| `demarrage.rs`, `services.rs` | ce qui s'ouvre avec Windows, les services |
| `droits.rs` | une seule chose à la fois demandée à Windows, au clic |
| `remplacer.rs`, `relais.rs` | prendre la place de celui de Windows, la rendre, et le filet |
| `scenario.rs`, `faux.rs` | pour les essais seulement |

## Règles

- « Fin de tâche » demande d'abord au programme de se fermer. De force, seulement sur une réponse, ou avec Maj + Suppr.
- Un processus se reconnaît à son numéro et à son heure de création : un numéro réutilisé par un autre programme n'est jamais arrêté.
- Les processus vitaux (`vital.rs`, et ceux que Windows marque lui-même) sont refusés, même en administrateur.
- L'ordre des lignes ne bouge pas tant que la souris est sur la liste.
- Un démarrage s'éteint comme le fait Windows (`StartupApproved`) : la commande n'est jamais effacée.
- Réduit, il ne mesure plus rien.
- Tous les relevés se font hors du fil de la fenêtre.

## La place de celui de Windows

Comme Process Explorer : la valeur `Debugger` de `Image File Execution Options\taskmgr.exe`. Le fichier de Windows n'est pas touché.

- `Taches.exe --installer` : copie `Taches.exe` et `Taches-relais.exe` dans `Program Files\Opti Monor\Gestionnaire`, où un programme sans droits ne peut pas les changer, puis écrit la valeur. Refuse si un autre programme encore présent tient la place.
- `Taches.exe --retirer` : remet la valeur d'avant, ou l'enlève, puis efface la copie. Ne touche pas à la valeur d'un autre.
- Dans Opti Monor (`Rust/application/src/compagnons.rs`) : « Nos programmes » dit qui tient la place, la prend après une fiche claire et la rend. Après une mise à jour, la copie de Program Files continue de marcher et l'onglet propose de la changer. « Retirer Opti Monor » rend la place en premier, et s'arrête si la personne refuse. Si nos deux fichiers ont disparu, l'application efface elle-même le réglage.
- `Taches.exe --etat` : 0, la place est à nous ; 1, à Windows ; 2, à un autre ; 3, à nous mais abîmée.

Windows ouvre le relais, qui ouvre la fenêtre et attend qu'elle se montre. Si elle est absente, abîmée, plante ou ne se montre pas en huit secondes, il ouvre celui de Windows. Il s'en va quelques secondes après.

Limites : quand un programme en priorité plus haute que la normale prend tous les cœurs, Windows ne lance presque plus rien au raccourci : aux essais, le nôtre 0 fois sur 6 en douze secondes, le sien 1 fois sur 6. Et si le relais lui-même est effacé sans passer par `--retirer`, Windows n'ouvre plus rien. Retirer Opti Monor doit donc commencer par `--retirer`.

## Essais

- `cargo test --profile essai`. Les essais qui écrivent dans le registre ne marchent que sur une machine de GitHub.
- `cargo build --profile essai --features scenario`, puis `--scenario ordres.txt` sur un bureau invisible. `--faux` montre des programmes inventés : c'est ce qu'il faut pour une photo.
- `cargo build --example temoin` : un petit programme à arrêter sans risque (`fenetre`, `tetu`, `fige`, `cache`).
- `--installer`, `--retirer`, les services et le démarrage s'essaient sur une machine jetable, jamais sur le PC de quelqu'un.
