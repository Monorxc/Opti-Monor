# Dossiers

L'explorateur de fichiers léger d'Opti Monor : `Dossiers.exe`, un programme à part.

## Comment il est fait

Deux programmes en un seul fichier :

- **la fenêtre** dessine, lit les dossiers et reçoit le clavier et la souris. Elle ne touche jamais un disque depuis son propre fil : un disque lent, en réseau ou débranché ne la fige pas ;
- **l'aide** (le même fichier, lancé avec `--aide`) charge ce qui vient de Windows et des autres logiciels : icônes, miniatures, menu du clic droit, copies, ouverture des fichiers. Elle s'en va après quinze secondes sans travail et rend sa mémoire. Si le module d'un autre logiciel la fait tomber, la fenêtre reste ouverte.

| Fichier | Contenu |
| --- | --- |
| `appli.rs`, `gestes.rs` | l'état de la fenêtre, puis ce que fait chaque geste |
| `pages.rs`, `toile.rs`, `themes.rs` | ce qui se voit |
| `fenetre.rs`, `glisser.rs` | les messages de Windows, le presse-papiers et le glisser-déposer |
| `liste.rs`, `chercher.rs`, `veille.rs`, `disques.rs`, `chemins.rs` | lire, trier, chercher, être prévenu |
| `menu.rs` | le menu du clic droit, dessiné par la fenêtre : l'essentiel, puis ce que l'aide a lu |
| `menu_windows.rs` | dans l'aide : lit le menu de Windows, réunit les lignes d'un même programme, lance celle qui est choisie |
| `defaut.rs`, `relais.rs`, `droits.rs` | ouvrir les dossiers de Windows ici, et le rendre ; le petit programme que Windows appelle ; ne pas garder les droits d'un administrateur |
| `images.rs`, `grille.rs` | la réserve d'images (20 Mo au plus) et la place de chaque élément |
| `lien.rs`, `aide.rs`, `operations.rs` | parler à l'aide, et ce qu'elle fait |
| `scenario.rs` | pour les essais seulement |

## La Corbeille

`Dossiers.exe corbeille`, `shell:RecycleBinFolder`, `::{645FF040-5081-101B-9F08-00AA002F954E}`, ou la colonne de gauche. Aucun `explorer.exe` n'est lancé. Code : `corbeille.rs`.

- **Lire** : `X:\$Recycle.Bin\<numéro de la personne>` sur chaque disque qui a une lettre, et la racine de ce dossier pour les disques FAT et exFAT. Un disque muet est laissé de côté après quinze secondes, et la page le dit. Page fermée, rien n'est surveillé : le nombre à gauche est revu à l'ouverture, après une opération et quand la fenêtre revient devant.
- **Restaurer** : un simple changement de nom, sans copie, que Windows refuse si la place est prise. Dans ce cas, la question propose de garder les deux. Le dossier d'origine est refait s'il manque, et Annuler remet l'élément dans la Corbeille. Windows donne à ce qu'on jette les droits de la Corbeille : au retour, l'élément reprend ceux de son dossier, comme quand Windows restaure.
- **Effacer et vider** : toujours demandé, avec le nombre et la taille. Seuls les éléments comptés dans la question partent. L'élément d'abord, sa fiche `$I` ensuite, sans suivre aucun lien.
- **Sans fiche** : ce que Windows a laissé en s'arrêtant en route est montré sous son nom `$R…`, avec « Inconnu ». Il peut être effacé, pas restauré. Windows ne le compte pas.
- **Pas lu** : la Corbeille des dossiers déplacés sur le réseau, et celle des disques montés dans un dossier, sans lettre.

## Règles

- Copier, déplacer, renommer et supprimer passent par `IFileOperation`, comme l'Explorateur.
- Supprimer met à la Corbeille. Ce qu'elle ne peut pas recevoir reste en place : la question nomme ces éléments-là, et « oui » n'efface qu'eux.
- Une suppression définitive demande toujours, et la touche Entrée seule répond « Annuler ».
- Les dossiers du compte Windows, les racines des disques et les dossiers de Windows à la racine de son disque ne se suppriment, ne se déplacent et ne se renomment pas d'ici (`Rust/espace` les connaît). Les tuiles de l'accueil ne se glissent pas.
- Annuler ne jette jamais ce qui a changé depuis sans demander, et ce qui n'a pas pu être défait reste à annuler.
- Le premier niveau du menu ne charge rien de Windows ni des autres programmes. L'aide lit le reste au moment où on l'ouvre.
- Couper, copier, coller, renommer, supprimer et « nouveau dossier » passent toujours par nos opérations, même choisis dans le menu de Windows.
- Les lignes d'un même programme sont réunies d'après l'éditeur et le nom écrits dans son fichier, jamais d'après une liste de noms. Au moindre doute, elles restent séparées.
- « Épingler » n'utilise que les commandes que Windows propose. Celle de la barre des tâches est réservée à l'Explorateur de Windows : la ligne est grisée.
- Le menu se ferme avec sa fenêtre, à un clic ailleurs, à Échap, quand elle est réduite, change de dossier ou n'est plus active.
- Une action du menu porte sur ce qui était choisi quand il s'est ouvert.
- Un fichier resté sur Internet (OneDrive ou autre) n'est jamais ouvert pour une miniature ni pour l'aperçu.

## Essais

Dans les essais et avec `--features scenario`, toute opération est enfermée dans le dossier donné par `--essai`, la Corbeille est faite de deux simples dossiers (`fausse-corbeille` et `fausse-corbeille-2`), le presse-papiers est faux, les lignes du menu de Windows sont lues pour de vrai mais jamais lancées (`lance.txt` dit laquelle l'aurait été), et les disques affichés sont inventés.

    cargo build --tests
    cargo build --profile essai --features scenario
    Dossiers.exe --donnees <dossier> --essai <dossier> --scenario <ordres.txt> <dossier à ouvrir>

Les ordres sont décrits en haut de `scenario.rs`. À lancer sur un bureau invisible.

## Ouvrir les dossiers à la place de l'Explorateur

Dans les réglages (la roue dentée) : « Ouvrir mes dossiers ici ». **Éteint au départ**, et demandé avant d'être allumé. En ligne de commande, pour Opti Monor : `Dossiers.exe --par-defaut oui|non|etat`. Codes de `oui` et `non` : 0 c'est fait, 1 non, 2 un autre programme tient la place. Codes de `etat` : 0 ici, 1 Windows, 2 un autre programme. `--rendre-dossiers` vaut `--par-defaut non`, à appeler avant de retirer Opti Monor.

**Deux fichiers à livrer ensemble** : `Dossiers.exe` et `Dossiers-relais.exe`. Quand le réglage s'allume, le relais est copié dans `%LOCALAPPDATA%\Opti Monor`, et c'est lui que Windows appelle. Il ouvre Dossiers, attend sa fenêtre et s'en va après quelques secondes. Si Dossiers est absent, bloqué, plante ou reste quinze secondes sans fenêtre, il ouvre le dossier avec l'Explorateur, dès la première fois. À la deuxième fois de suite, il rend les dossiers à Windows et le dit. Code : `defaut.rs` (le registre), `relais.rs`, `droits.rs`.

**Ce qui passe ici** : un dossier ou un disque ouvert par un double-clic, du bureau ou d'une fenêtre de l'Explorateur ; un programme qui demande à Windows d'ouvrir un dossier ; Windows + E ; « Ce PC » ; « Ouvrir l'emplacement du fichier » dans les logiciels qui passent par la fonction de Windows (`SHOpenFolderAndSelectItems`), avec le bon fichier choisi.

**Ce qui reste à l'Explorateur** : `explorer.exe <dossier>` et `explorer /select` (certains logiciels ouvrent ainsi « l'emplacement »), son icône épinglée, les fenêtres « Ouvrir » et « Enregistrer sous », l'icône de la Corbeille sur son bureau, le Panneau de configuration, le réseau, les bibliothèques, les téléphones, l'intérieur des archives. Le relais passe par la classe `Folder`, que nous ne changeons jamais : aucune boucle possible.

**Ce qui s'écrit**, pour la personne connectée et sans droits d'administrateur, dans `HKEY_CURRENT_USER\Software\Classes` : l'action par défaut et `open` de `Directory\shell` et `Drive\shell`, notre clé `OptiMonorDossiers` à côté, et les objets de Windows + E et de « Ce PC » si personne d'autre n'y a rien écrit. Ce qu'il y avait avant est noté dans notre clé.

**Revenir en arrière** : le même réglage, `--par-defaut non`, ou `Documents\Opti Monor\Rendre les dossiers à Windows.cmd`, qui marche sans aucun de nos programmes. Si un autre programme a pris la place entre-temps, la sienne est laissée.

**Garde-fous** :

- Refusé depuis une clé USB, le réseau ou le dossier temporaire : le programme n'y serait plus demain.
- Dossier d'Opti Monor déplacé ou mis à jour : la prochaine ouverture de Dossiers, ou `--par-defaut etat`, corrige le chemin et remet le relais à neuf. D'ici là, c'est l'Explorateur qui ouvre.
- Un programme administrateur qui ouvre un dossier ne nous passe pas ses droits.
- La version `scenario` écrit dans `Software\OptiMonorEssai`, jamais dans les vraies clés.

**La limite : le relais lui-même effacé.** Un double-clic sur un dossier donne alors une erreur, jusqu'à la prochaine ouverture de Dossiers (ou `--par-defaut etat`, ou le fichier de secours). L'avertissement le dit avant d'allumer. Rien de propre n'évite cette erreur : Windows n'a aucune solution de repli quand la commande manque (classe COM absente, commande de secours, deux actions par défaut : essayés, rien ne s'ouvre). Passer à chaque fois par un programme de Windows caché (`conhost --headless` et `cmd`) n'a rien ouvert non plus, lirait un dossier nommé `%TEMP%` de travers, et ressemble trop à ce que cherchent les antivirus. Opti Monor ou la barre peuvent réparer sans rien montrer, en lançant `Dossiers.exe --par-defaut etat` à leur démarrage.

**Pas retenu : reprendre aussi `explorer /select`.** Il faudrait un programme toujours ouvert qui guette les fenêtres de l'Explorateur, lit leur dossier et leur choix, puis les ferme. Mesuré sur une machine d'essai : environ un demi-mégaoctet de plus, mais la fenêtre de l'Explorateur se voit d'abord, et son fichier choisi n'est connu qu'après 0,1 à 0,5 seconde, parfois plus. On verrait donc une fenêtre clignoter.

**Avec la barre** : elle appelle `Dossiers.exe <dossier>`, et `Dossiers.exe` tout court pour « Ce PC », `Dossiers.exe "/select,<fichier>"` pour montrer un fichier. Dossiers marche sans aucun `explorer.exe` : icônes, copie, Corbeille, annuler, menu complet. `Dossiers.exe corbeille` ouvre la nôtre ; celle de Windows relance un `explorer.exe`.

## Origine

Écrit pour Opti Monor, sous la licence du dépôt. Deux projets sous licence MIT ont été regardés pour leurs idées ; aucune ligne n'en a été reprise : RustyFiles (© 2026 Özer Güzel, gelenmedya) et Cajonera (© 2026 Javi Cordero).

Se présenter à Windows comme une fenêtre de dossier, pour savoir quel fichier choisir : l'idée vient du lanceur de Files (files-community, licence MIT) ; le code est le nôtre.
