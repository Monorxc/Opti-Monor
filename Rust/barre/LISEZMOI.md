# Barre Opti Monor (essai 0.5.2)

Barre des tâches flottante en Rust. Elle se pose à côté de celle de Windows ou, si on le demande, à sa place.
Fichier livré : `Application\Lanceur\Barre.exe`. Clic droit dessus : « Modifier la barre » ou « Fermer la barre ».

Elle n'écrit que dans `Application\Donnees\barre` (à côté d'elle si elle n'est pas dans un dossier `Lanceur`) :
`barre.ini` (réglages), `recherche.tsv` (ce qui est souvent ouvert depuis la recherche), `barre.log` (erreurs), `secours-1.tsv`
(ce qu'il faudrait remettre si elle s'arrêtait là ; le chiffre est la session de Windows) et le raccourci « Rendre la barre de Windows ».
Elle ne s'inscrit pas au démarrage de Windows : c'est l'application qui s'en charge.

## Remplacer la barre de Windows (éteint au départ)

Modifier la barre, « Plus de réglages », onglet Écrans, « Remplacer la barre de Windows ». Avec plusieurs écrans, la barre s'ouvre alors sur chacun.
Si on éteint ensuite « Une barre sur chaque écran », les autres écrans retrouvent celle de Windows.

- Au départ, l'Explorateur se ferme et rend sa mémoire ; la barre dessine le bureau et ses icônes. Il revient un moment pour les Paramètres et
  les applications du Store. Rien n'est changé dans son démarrage : Windows l'ouvre comme d'habitude.
- « Garder le bureau de Windows » : il reste, et sa barre est découpée jusqu'au vide (`SetWindowRgn`), comme le font déjà les logos des batteries.
- Les fenêtres agrandies, au choix : **sous la barre** (au départ : elles vont jusqu'au bas de l'écran, aucune place n'est réservée),
  **arrêtées à la barre** (place demandée par `SHAppBarMessage`), ou **devant la barre**.
  « Se cacher si une fenêtre la touche » évite de couvrir le bas d'une fenêtre. L'annonce `SPI_SETWORKAREA` n'est jamais envoyée.
- **Alt + Tab** : celui de Windows 11 part avec l'Explorateur, la barre a le sien. La touche est demandée à Windows (`RegisterHotKey`), sans
  écouter le clavier ; Windows la reprend dès que la barre s'arrête, même net. Il ne la donne à personne tant que l'Explorateur est là.
- Si l'Explorateur redémarre ou remontre sa barre, elle est cachée à nouveau et la place redemandée.
- Les icônes près de l'heure arrivent, y compris celles de la flèche, avec clic gauche, droit, milieu et double-clic. Chaque programme redonne
  les siennes quand Windows annonce une nouvelle barre ; les rares qui n'écoutent pas cette annonce manquent jusqu'à ce qu'on les rouvre.
- Une fenêtre invisible de classe `Shell_TrayWnd`, marquée `OptiMonor.Plateau`, existe tant que la place est prise, ni avant ni après.
  Les logos des batteries et l'application s'y fient.

**Pour la récupérer**, au choix : fermer la barre, l'interrupteur, le clic droit « Rendre la barre de Windows », Ctrl + Alt + Maj + B
(le panneau prévient si un autre programme a déjà ce raccourci), le raccourci dans `Donnees\barre`, ou `Barre.exe --rendre`.

**Sans aucun de nos programmes** : Ctrl + Maj + Échap, clic droit sur « Explorateur Windows », « Redémarrer ». Rien de ce que fait la barre
n'est gardé par Windows, sauf « se cacher toute seule » quand la nôtre est en haut (Paramètres, Personnalisation, Barre des tâches).

**Le secours** est un second `Barre.exe`, presque vide, ouvert seulement pendant le remplacement :

| Ce qui arrive | Ce qui se passe |
| --- | --- |
| La barre plante ou est arrêtée de force | la barre de Windows revient, puis la nôtre se rouvre |
| Deuxième fois en cinq minutes | la barre de Windows reste, `Remplacer` repasse à 0 |
| La barre se fige | le secours l'arrête au bout de 10 à 15 secondes, puis comme un plantage |
| Le secours est arrêté | la barre en rouvre un ; après cinq fois en une minute, elle rend la place |
| La barre est arrêtée par « arrêter l'arborescence » | le secours n'en fait pas partie : il reste et fait son travail |
| Les deux sont arrêtés d'un coup (antivirus, `taskkill /IM Barre.exe`) | plus personne ne peut agir : rouvrir la barre, le raccourci, ou redémarrer l'Explorateur |
| L'Explorateur est figé ou absent | tout reste en place, un essai toutes les deux secondes, sans limite, jusqu'à ce qu'il réponde |
| On demande `--quitter` à une barre figée | le secours l'arrête, rend la barre de Windows et ne la rouvre pas |

À chaque ouverture, une barre de Windows restée vide est remise, même sans rien de noté, sauf celles que les logos cachent parce qu'on
le leur a demandé (`Application\Donnees\barres.txt`).

## Commandes

| Commande | Effet | Code |
| --- | --- | --- |
| aucune | ouvre la barre ; rien si elle est déjà ouverte | 0 |
| `--quitter` | rend la barre de Windows, ferme | 0 quand plus aucun `Barre.exe` de ce dossier ne tourne, le secours compris ; 1 après 8 s |
| `--remplacer oui` ou `non` | note le choix ; l'applique tout de suite, et ouvre la barre pour `oui` si besoin | 0 ; 1 si ça n'a pas pris ; 2 pour un autre mot |
| `--rendre` | remet la barre de Windows, même sans barre ouverte ou si elle est figée | 0 quand elle est revenue ; 1 si l'Explorateur est absent ou n'a pas répondu en 8 s |
| `--etat` | ne change rien ; si la barre est ouverte, écrit `memoire.txt` à côté de `barre.ini` et le montre : sa mémoire, ce qui la tient, une mesure toutes les dix minutes depuis l'ouverture. Rien n'est envoyé, aucun nom de fenêtre ni de fichier n'y est | 0 fermée, 1 à côté ou en train de s'ouvrir, 2 à la place de celle de Windows, même figée |
| `--langue fr` ou `en` | sinon celle d'Opti Monor, sinon celle de Windows | |
| `--donnees <dossier>` | un autre dossier pour ses fichiers (essais) | |

`barre.ini` n'a pas de section : une ligne par réglage, dont `Remplacer=0` ou `Remplacer=1`.

## Ce qu'elle fait

- **Modifier la barre** : dix-huit éléments (logo Windows, recherche, vue des tâches, bureau, Opti Monor, programmes, musique, mesures, batteries,
  pilule, clé USB, micro utilisé, langue du clavier, réseau, volume, autres icônes, date, fenêtre de devant). Chacun se glisse d'un îlot à l'autre, d'un écran à l'autre, ou hors de la barre pour le retirer ; un îlot vide disparaît.
  Trois tailles prêtes (40, 48 et 58 de haut), ou hauteur, icônes et écart au choix. Annuler, et retour au départ.
  Clic droit sur un élément : Retirer, Déplacer, Taille.
- **Dispositions** (onglet Modèles) : Îlots, Windows 11, À gauche et Fil, en un clic, qu'« Annuler » défait. Les siennes : garder, nommer, reprendre, retirer,
  exporter, importer (dix au plus). Un fichier `.disposition` est un petit texte, dans le dossier `dispositions` à côté de `barre.ini` : la place
  des éléments, la pilule et l'allure. Jamais les programmes épinglés, les appareils ni un dossier. À l'importation, seul ce que la barre connaît est lu.
- **Une barre par écran**, avec les mêmes réglages partout ou les siens (`Ilots@2=`, `Hauteur@2=` dans `barre.ini`).
- **Pilule** : seize éléments, à choisir et à ranger en les glissant, pour la pilule fermée et pour son panneau ; tuiles simples ou larges.
  « Bureau | Jeu » demande le mode à Opti Monor, qui montre sa fenêtre de confirmation. Ce qu'elle montre n'est pas répété ailleurs.
- **Heure** : la souris dessus ouvre le calendrier, un clic le garde ouvert. Date en lettres ou 30/12/2026. Cloche au choix.
- **Batteries** : le pourcentage dans l'anneau, sur l'icône, ou rien ; appareils au choix, les mêmes partout.
- **Programmes** : ouverts et épinglés, avec le logo Windows ou non. Clic : montre, réduit ou passe à la fenêtre suivante.
  Clic du milieu : nouvelle fenêtre. Clic droit : épingler, fermer. Titres et aperçus en direct au choix.
- **Recherche** : applications, réglages de Windows, fichiers, calculs, Web ; ou celle de Windows.
- **Icônes de Windows** : chacune se retire et se déplace seule. Clé USB et micro ne se montrent que quand ils servent, la langue à partir de deux claviers. Molette : volume.
- **Clic du milieu dans le vide** : rien, le bureau, couper le son ou le Gestionnaire des tâches.
- **Verre clair** : le fond d'écran se voit à travers ; il s'assombrit quand une fenêtre passe dessous. Une couleur par îlot si on veut.
- **Dossiers** : si `Dossiers.exe` est à côté d'Opti Monor, l'onglet Programmes propose de l'utiliser (`Dossiers=Opti Monor` dans `barre.ini`, ou le
  chemin d'un autre programme). Rien n'est choisi à sa place : sans cela, c'est Windows qui décide, comme pour un double-clic. S'il disparaît, Windows reprend.
  Il ouvre alors les dossiers lancés depuis la barre et son bureau, l'icône de l'Explorateur, et Windows + E pendant le remplacement.
  Si la personne a allumé « Ouvrir mes dossiers ici » dans Dossiers, la barre lance `Dossiers.exe --par-defaut etat` à son ouverture : il remet son relais s'il manque.
  La barre lit seulement si c'est allumé (`HKCU\Software\Classes\Directory\shell`), elle n'y écrit jamais.
- **Jeux** : la barre s'efface sur l'écran d'un programme en plein écran, et lit moins souvent les mesures.
- Lit sans y écrire : `Donnees\batteries.tsv` et `etat.json` d'Opti Monor, `TrayCompact.ini`.

## Limites

- Le verre montre le fond d'écran de Windows, pas les fenêtres placées dessous, ni un fond animé (Wallpaper Engine).
- Une fenêtre ouverte en administrateur ne suit pas le changement de place quand on passe d'un choix à l'autre pour les fenêtres agrandies.
- Sans l'Explorateur, Windows + flèches ne range plus les fenêtres : Windows garde ces touches pour lui, sans rien en faire.
  La barre répond à Ctrl + Alt + Windows + flèches (avec Maj : d'un écran à l'autre).
- Un dossier ouvert avec l'Explorateur pendant le remplacement laisse parfois son programme ouvert après sa fermeture (environ 40 Mo, vu sur
  Windows Server 2025). La barre ne l'arrête pas de force : une copie de fichiers peut encore y tourner. Avec Dossiers, il ne s'ouvre pas. La Corbeille ouvre toujours celui
  de Windows (54 Mo ouverte, sans sa barre) : sous Windows 11 il s'arrête une demi-minute après la fermeture, sous Windows Server 2025 il reste.
- Lire les notifications, « Ne pas déranger » et Lumière nocturne : aucune voie officielle pour un programme comme celui-ci. Les boutons ouvrent
  la page ou le volet de Windows.
- Une fenêtre réduite n'a pas toujours d'image à jour dans son aperçu : Windows garde la dernière.
- Sans remplacement, seules les icônes que la barre de Windows montre sont reprises.
- Barre en haut et celle de Windows en bas : celle-ci passe en « se cacher toute seule » le temps du remplacement, puis retrouve son réglage.
- Les logos des batteries et TrayCompact dessinent sur la barre de Windows : ils n'ont rien à montrer pendant le remplacement.
- Ouverte en administrateur, elle se rouvre avec les droits ordinaires : sinon, tout ce qu'on lance depuis elle les aurait aussi.
- Quand un programme administrateur est devant, Windows ignore nos touches : le bouton Démarrer passe par la barre de Windows, les autres
  boutons (recherche de Windows, vue des tâches, réglages rapides) peuvent ne rien faire.
- Le programme n'est pas signé : Windows peut demander confirmation à la première ouverture.

## Fabriquer et vérifier

Depuis ce dossier :

    cargo build --release
    cargo test
    cargo build --profile essai --features scenario --bin Barre --example faux-bureau --target-dir target/scenario

La version `scenario` refuse de toucher à la barre de Windows sur le vrai bureau. À lancer sur un bureau invisible (`CreateDesktop`) :

    Barre.exe --scenario      188 vérifications, résultat dans scenario.txt
    Barre.exe --remplace      30 vérifications du remplacement, avec faux-bureau.exe --barres et --appli 3
    Barre.exe --photos        photos de la barre avec de fausses fenêtres
    Barre.exe --glisser       fluidité d'une réglette
    Barre.exe --vitrine       photos à montrer : fond, musique et mesures inventés

`faux-bureau.exe` crée une fausse barre des tâches, une par écran, qui répond aux mêmes messages que la vraie et note ce qu'elle reçoit.
Elle sait aussi se figer, redémarrer, faire naître ses autres barres en retard et refuser une place.

## Licences

`motion`, `shapes` et `compose` viennent de Smooth 0.6.0, sous licence MIT ou Apache-2.0 (voir `../briques/LISEZMOI.md`). Rien ne vient de sa partie GPL.
La disposition des messages des icônes près de l'heure est celle que décrit ManagedShell (Apache-2.0) ; aucun code n'en est copié.
