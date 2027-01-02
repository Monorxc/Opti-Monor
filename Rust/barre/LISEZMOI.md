# Barre Opti Monor (essai 0.5.4)

Barre des tâches flottante en Rust. Elle se pose à côté de celle de Windows ou, si on le demande, à sa place.
Fichier livré : `Application\Lanceur\Barre.exe`. Clic droit dessus : « Modifier la barre » ou « Fermer la barre ».

Elle n'écrit que dans `Application\Donnees\barre` (à côté d'elle si elle n'est pas dans un dossier `Lanceur`) :
`barre.ini` (réglages), `recherche.tsv` (ce qui est souvent ouvert depuis la recherche), `barre.log` (erreurs), `secours-1.tsv`
(ce qu'il faudrait remettre si elle s'arrêtait là ; le chiffre est la session de Windows) et le raccourci « Rendre la barre de Windows ».
Elle ne s'inscrit pas au démarrage de Windows : c'est l'application qui s'en charge.

## Remplacer la barre de Windows (éteint au départ)

Modifier la barre, « Plus de réglages », onglet Écrans, « Remplacer la barre de Windows ». Avec plusieurs écrans, la barre s'ouvre alors sur chacun.
Si on éteint ensuite « Une barre sur chaque écran », les autres écrans retrouvent celle de Windows.

- Au départ, l'Explorateur se ferme et rend sa mémoire ; la barre dessine le bureau et ses icônes. Rien n'est changé dans son démarrage :
  Windows l'ouvre comme d'habitude.
- **Paramètres et applications du Store** : sans l'Explorateur, elles ne se montrent pas. La barre ouvre alors `ShellAppRuntime.exe`, un programme
  de Windows que Microsoft ne documente pas, et lui prête la place du bureau (`magasin.rs`) ; elle la reprend trente secondes après la dernière.
  Il prend environ 100 Mo pendant ce temps, et la touche Windows seule ouvre alors le menu Démarrer de Windows. Une copie en cours sur le bureau se
  finit d'abord. S'il ne s'ouvre pas, l'Explorateur revient un moment, comme avant.
  Déjà ouvertes, elles retiennent l'Explorateur : il les fermerait en partant. Il s'en va une fois la dernière fermée.
  Un autre programme peut les demander lui-même : Windows les démarre sans les montrer, la barre le remarque et leur prête la place
  (`magasin::remarquer`). Jamais pendant un jeu en plein écran.
- « Garder le bureau de Windows » : il reste, et sa barre est découpée jusqu'au vide (`SetWindowRgn`), comme le font déjà les logos des batteries.
- Quand une fenêtre va jusqu'en bas (Paramètres, Écrans), un croquis par possibilité :
  - **Se replie** (au départ, quand la barre remplace celle de Windows) : les îlots se rejoignent en un petit trait au milieu du bord, et la
    fenêtre se voit jusqu'en bas. La souris qui reste un quart de seconde au bord, un clic sur le trait, la touche Windows, un fichier qu'on y
    tire ou un programme qui appelle la rouvrent. Une bande de deux pixels attend la souris, et s'enlève dès qu'elle arrive : un clic tout en
    bas va à la fenêtre. Repliée, aucune minuterie ne tourne. Sur le bureau, elle reste ouverte. Le trait est toujours clair, avec un cerne
    (`Decor::matiere_du_trait`) : on ne sait rien de la fenêtre dessous. Tout est dans `repli.rs`, les fichiers tirés dans `depot.rs`.
  - **Reste devant** (au départ, à côté de celle de Windows) : la fenêtre va jusqu'en bas, la barre la couvre.
  - **Arrête la fenêtre** : place demandée par `SHAppBarMessage`.
  - **Passe derrière**, **S'efface** (elle glisse hors de l'écran), **Toujours cachée**.
  L'annonce `SPI_SETWORKAREA` n'est jamais envoyée.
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
| Deuxième fois en cinq minutes | la barre de Windows reste, `Remplacer` repasse à 0. Un programme de Windows occupe la place du bureau : la nôtre se rouvre quand même, à côté, et le dit |
| La barre se fige | le secours l'arrête au bout de 10 à 15 secondes, puis comme un plantage |
| Le secours est arrêté, ou tarde à s'ouvrir la première fois | la barre en rouvre un, ou réessaie une seconde après si ça rate ; après cinq fois en une minute, elle rend la place, `Remplacer` repasse à 0 et le panneau dit pourquoi. Jamais prise depuis l'ouverture de la barre, le réglage reste : elle y renonce pour cette fois, et le dit. Quand Windows s'arrête, elle n'y touche pas |
| La barre est arrêtée par « arrêter l'arborescence » | le secours n'en fait pas partie : il reste et fait son travail |
| Les deux sont arrêtés d'un coup (antivirus, `taskkill /IM Barre.exe`) | plus personne ne peut agir : rouvrir la barre, le raccourci, ou redémarrer l'Explorateur |
| L'Explorateur est figé ou absent | tout reste en place, un essai toutes les deux secondes, sans limite, jusqu'à ce qu'il réponde |
| On demande `--quitter` à une barre figée | le secours l'arrête, rend la barre de Windows et ne la rouvre pas |

À chaque ouverture, une barre de Windows restée vide est remise, même sans rien de noté, sauf celles que les logos cachent parce qu'on
le leur a demandé (`Application\Donnees\barres.txt`).

## Ouvrir Windows sans l'Explorateur (éteint au départ)

Modifier la barre, « Plus de réglages », onglet Écrans, « Ouvrir Windows sans l'Explorateur ». Montré seulement quand la barre tient déjà la
place ; un premier clic explique le risque, un second allume. Il faut `Depart.exe` à côté de `Barre.exe`.

Windows ouvre alors `Depart.exe` à la place d'`explorer.exe`, par la valeur `Shell` de la personne
(`HKCU\Software\Microsoft\Windows NT\CurrentVersion\Winlogon`). Rien n'est écrit pour tout le PC. L'ancienne valeur est notée avant.
Une tâche planifiée de la personne, « Opti Monor - Ouverture de Windows », est posée avec ce réglage et part avec lui : sans elle, il ne
s'allume pas.

- **La valeur n'est là que quand tout va bien.** `Depart.exe` commence par la retirer, confie la suite à un interpréteur de commandes sans
  fenêtre, ouvre la barre, attend la preuve qu'elle tient la place (30 secondes au plus), puis remet la valeur et s'en va.
- Les programmes du démarrage s'ouvrent comme avec l'Explorateur, une seule fois (`ouverture.rs`) ; ceux éteints dans le Gestionnaire des
  tâches restent éteints. Pas ceux du Store, ni ceux qui demandent les droits d'administrateur.
- Une installation qui attend la prochaine ouverture (`RunOnce` du PC, « Active Setup ») : l'Explorateur a son tour, une fois.
- Mode sans échec, ou Maj gardée enfoncée pendant l'ouverture : l'Explorateur, cette fois-ci.

| Ce qui arrive | Ce qui se passe |
| --- | --- |
| `Depart.exe` absent, refusé ou abîmé | Windows ouvre l'Explorateur de lui-même ; la tâche planifiée rend ensuite le réglage à Windows |
| Le dossier entier est déplacé ou supprimé | Windows ouvre l'Explorateur de lui-même ; la barre suit quand elle est rouverte |
| `Depart.exe` s'ouvre, puis plante ou se fige avant d'avoir retiré la valeur | 25 secondes après l'ouverture, la tâche planifiée ouvre `Barre.exe --veiller-l-ouverture` (ou `Depart.exe`, si `Barre.exe` manque), qui ne voit aucun bureau : il ouvre l'Explorateur et rend le réglage à Windows. La barre et l'application refont ce contrôle |
| `Depart.exe` arrêté net ensuite | l'interpréteur de commandes ouvre l'Explorateur |
| L'interpréteur de commandes est bloqué | `Depart.exe` continue sans lui |
| La barre manque, plante, est refusée ou ne répond pas | l'Explorateur s'ouvre ; un autre essai la fois suivante |
| Paramètres ou une application du Store est ouverte quand la tâche regarde | la place du bureau est prêtée à un programme de Windows : la barre, installée et qui répond, suffit. Il n'est arrêté que si l'Explorateur doit vraiment revenir, et seulement celui que la barre a noté |
| Le planificateur de tâches de Windows ne répond pas | le réglage ne s'allume pas, et le dit ; l'éteindre marche quand même tout de suite, et la tâche part plus tard. La barre n'attend jamais |
| `--travail` arrive quand l'autre a déjà ouvert la session | il s'en va sans rien ouvrir |
| La barre est réglée pour se cacher | ce n'est pas une panne : elle dit elle-même quand elle est installée |
| Deux ouvertures ratées de suite | tout est rendu à Windows, et le panneau le dit |
| Le PC s'éteint au milieu | l'ouverture suivante est celle de Windows |

**Pour revenir** : le même interrupteur, ne plus remplacer la barre de Windows, Ctrl + Alt + Maj + B, ou `Depart.exe --revenir`. Sans aucun de nos programmes :
Ctrl + Maj + Échap, « Exécuter une nouvelle tâche », `explorer.exe`, puis effacer cette valeur `Shell`.

Pas couvert : `Depart.exe` qui plante d'entrée **et** `Barre.exe` inutilisable le même jour. Il reste alors Ctrl + Maj + Échap.

Le journal est dans `Donnees\barre\depart.log`. `Depart.exe --etat` : 0 éteint, 1 allumé, 2 allumé mais la dernière ouverture n'a pas fini.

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
- **Quand la place manque** (écran debout, texte agrandi, beaucoup de programmes) : rien ne se chevauche. Les îlots se réduisent, puis passent derrière « … » dans
  un ordre fixe (`place.rs`) ; un clic y montre tout. Démarrer, les premiers programmes et l'heure restent toujours.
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
- **Recherche** : s'ouvre au-dessus de son bouton, au milieu de l'écran s'il y est. Vide, elle montre les programmes épinglés au menu Démarrer de Windows s'ils sont lus. Applications, réglages de Windows, fichiers, calculs, Web ; ou celle de Windows.
- **Icônes de Windows** : chacune se retire et se déplace seule. Clé USB et micro ne se montrent que quand ils servent, la langue à partir de deux claviers. Molette : volume.
- **Clic du milieu dans le vide** : rien, le bureau, couper le son ou le Gestionnaire des tâches.
- **Gestionnaire des tâches** (clic droit, Windows + X, clic du milieu) : celui d'Opti Monor si `Taches.exe` est à côté de la barre et s'ouvre, sinon
  celui de Windows. Celui de Windows, épinglé ou cherché par son nom, reste celui de Windows, sauf si le nôtre a pris sa place.
- **Verre clair** : le fond d'écran se voit à travers ; il s'assombrit quand une fenêtre passe dessous. Une couleur par îlot si on veut.
- **Dossiers** : si `Dossiers.exe` est à côté d'Opti Monor, l'onglet Programmes propose de l'utiliser (`Dossiers=Opti Monor` dans `barre.ini`, ou le
  chemin d'un autre programme). Rien n'est choisi à sa place : sans cela, c'est Windows qui décide, comme pour un double-clic. S'il disparaît, Windows reprend.
  Il ouvre alors les dossiers lancés depuis la barre et son bureau, l'icône de l'Explorateur, et Windows + E pendant le remplacement.
  Si la personne a allumé « Ouvrir mes dossiers ici » dans Dossiers, la barre lance `Dossiers.exe --par-defaut etat` à son ouverture : il remet son relais s'il manque.
  La barre lit seulement si c'est allumé (`HKCU\Software\Classes\Directory\shell`), elle n'y écrit jamais.
- **Jeux** : la barre s'efface sur l'écran d'un programme en plein écran, et lit moins souvent les mesures.
- Lit sans y écrire : `Donnees\batteries.tsv` et `etat.json` d'Opti Monor, `TrayCompact.ini`.

## Ce que l'Explorateur faisait en coulisses

Tant que son bureau tient la place, la barre reprend aussi ceci (`coulisses.rs`), et le rend quand l'Explorateur revient :

- **Avancement et pastilles** des programmes sur leur icône : téléchargement, copie, messages non lus (`taches.rs`).
- **Annonces de fichiers** d'un programme à l'autre : un dossier ouvert se met à jour tout seul (`annonces.rs`). C'est une pièce de Windows que
  Microsoft ne décrit pas : elle est essayée à chaque fois, et `barre.log` dit si elle ne marche plus.
- **Tirer une fenêtre** contre un bord ou dans un coin : moitié ou quart de l'écran, avec un cadre clair avant de lâcher. Le réglage « Ancrer les
  fenêtres » de Windows est respecté (`ancrage.rs`).
- **Batterie faible ou critique** : un mot et un son, une fois par seuil, aux pourcentages choisis dans Windows. Pendant un jeu, il attend (`batterie.rs`).
- **Diaporama du fond d'écran** choisi dans les Paramètres, le même sur tous les écrans, arrêté sur batterie et pendant un jeu (`diaporama.rs`).
- **Retirer une clé USB** : clic sur l'îlot des clés, puis Retirer (`ejection.rs`).
- **Variables d'environnement** changées en route : les programmes ouverts ensuite par la barre les ont (`environnement.rs`).
- **Installateurs** qui ouvrent leur programme sans droits d'administrateur : ils passent par notre bureau (`guichet.rs`). Le programme a les
  droits ordinaires de la personne, jamais plus. Refusé à une autre personne, une autre session, une page Internet ou une application du Store.
- **Programmes du démarrage** : l'Explorateur les ouvre un par un, et perdrait les derniers s'il était fermé trop tôt. La barre attend au moins
  90 secondes, puis 25 secondes sans nouveau programme, 10 minutes au plus (`demarrage.rs`).
- **Programmes qui cherchent la barre ou l'heure de Windows** pour y poser leur menu : ils trouvent les nôtres (`repere.rs`).

## Notifications pendant le remplacement

Sans l'Explorateur, Windows reçoit et range toujours les notifications, mais plus rien ne les dessine ni ne joue leur son. La barre prend le relais,
et seulement pendant ce temps : avec l'Explorateur, rien de tout cela ne tourne.

- **Une carte par notification**, du côté de la barre, trois à la fois ; les autres vont dans la liste. Elle part au bout du temps de Windows
  (cinq secondes d'ordinaire), attend sous la souris, et reste si c'est un rappel, une alarme ou un appel. Croix, clic droit ou clic du milieu : fermer.
  Elle ne prend jamais le clavier.
- **Barre repliée** : une notification ne l'ouvre pas, la carte se pose seule près du bord. Si la barre revient, les cartes se poussent, sans jamais redescendre.
- **Le clic** est rendu au programme comme le fait Windows ; s'il n'écoute pas, il passe devant. Les boutons ne sont là que si le programme peut les entendre.
- **La liste** : la cloche ou Windows + N. « Tout effacer » vide la nôtre, pas celle de Windows. Elle part à la fermeture de la barre.
  Échap la ferme, même si un autre programme a le clavier : la touche n'est prise que tant que la liste est ouverte.
- **Les réglages de Windows valent ici** : notifications ou bannières coupées, en tout ou par programme, « Ne pas déranger », son.
  Rien par-dessus un jeu ou une présentation en plein écran, même quand une autre fenêtre a le clavier : elles attendent dans la liste.
- **Le son** est celui que la notification demande. « Son des notifications » (panneau, sous le remplacement) le coupe (`Tinte=0` dans `barre.ini`).
- **Vie privée** : la barre lit la base de Windows (`wpndatabase.db`) sans jamais y écrire. Les textes restent en mémoire : aucun fichier, aucun journal,
  aucun envoi.

## Raccourcis de Windows pendant le remplacement

Sans l'Explorateur, une bonne partie des raccourcis de Windows ne répond plus. La barre les demande à Windows un par un (`RegisterHotKey`, jamais
d'écoute du clavier) et les rend tous quand l'Explorateur revient. Une touche déjà prise par un autre programme lui est laissée, et notée dans
`barre.log`. Le code : `touches.rs`, `raccourcis.rs`, `menu_x.rs`, `capture.rs`,
`saisie.rs`, `emojis.rs`, `presse.rs`. Un essai vérifie que ce tableau dit toutes les touches prises.

« Revient un moment » : seul l'Explorateur sait le faire. La barre le rappelle (quelques secondes), lui rejoue la même touche, puis il repart.
Pendant un jeu en plein écran, seules les touches de la Game Bar le rappellent.

| Touche | Ce qui se passe |
| --- | --- |
| **Windows** | menu et recherche de la barre |
| **Ctrl + Échap** | le même menu |
| **Windows + A** | réglages rapides de Windows |
| **Windows + Alt + B** | HDR : l'Explorateur revient un moment |
| **Windows + B** | liste des icônes près de l'heure |
| **Windows + C** | gardée par Windows (Copilot) |
| **Windows + Ctrl + C** | filtres de couleur : l'Explorateur revient un moment |
| **Windows + D** | bureau, puis tout remettre |
| **Windows + Alt + D** | calendrier de la barre |
| **Windows + E** | dossiers, avec le programme choisi |
| **Windows + F** | Hub de commentaires : l'Explorateur revient un moment |
| **Windows + Ctrl + F** | chercher un PC du réseau d'entreprise : l'Explorateur revient un moment |
| **Windows + G** | Game Bar : l'Explorateur revient un moment, si elle ne tient pas déjà la touche |
| **Windows + Alt + G** | garder les dernières secondes de jeu : pareil |
| **Windows + Alt + R** | enregistrer le jeu : pareil |
| **Windows + Alt + M** | micro de l'enregistrement : pareil |
| **Windows + Alt + T** | durée de l'enregistrement : pareil |
| **Windows + Alt + Impr. écran** | la fenêtre de devant, copiée et gardée dans Captures d'écran |
| **Windows + H** | dictée : l'Explorateur revient un moment |
| **Windows + I** | Paramètres, sans l'Explorateur |
| **Windows + J** | seulement sur les PC Copilot+ |
| **Windows + K** | écrans sans fil, par Windows |
| **Windows + Alt + K** | couper le micro d'un appel : l'Explorateur revient un moment |
| **Windows + L** | verrouille, par Windows |
| **Windows + M** | tout réduire |
| **Windows + Maj + M** | remettre les fenêtres réduites |
| **Windows + N** | liste des notifications de la barre (rien pendant un jeu) |
| **Windows + Ctrl + N** | réglages du Narrateur, sans l'Explorateur |
| **Windows + O** | gardée par Windows (tablettes) |
| **Windows + Ctrl + O** | clavier à l'écran |
| **Windows + P** | choix des écrans, par Windows |
| **Windows + Ctrl + Q** | Assistance rapide |
| **Windows + R** | Exécuter |
| **Windows + Maj + R** | filmer l'écran : l'Explorateur revient un moment |
| **Windows + S** | recherche de la barre |
| **Windows + Q** | la même |
| **Windows + Maj + S** | capture de la barre : une zone, une fenêtre ou un écran, copié et gardé dans Captures d'écran |
| **Windows + Ctrl + S** | accès vocal |
| **Windows + Ctrl + L** | sous-titres en direct |
| **Windows + Ctrl + M** | réglages de la loupe, sans l'Explorateur |
| **Windows + T** | liste des programmes de la barre |
| **Windows + Maj + T** | texte d'une image : l'Explorateur revient un moment |
| **Windows + U** | morte : Windows garde la touche, mais sa page ne s'ouvre plus. Chercher « accessibilité » dans le menu |
| **Windows + V** | historique du presse-papiers, à la barre : éteint au départ, voir plus bas |
| **Windows + Ctrl + V** | sorties audio, par Windows |
| **Windows + Maj + V** | passer d'une notification à l'autre : morte, ouvrir la liste avec Windows + N |
| **Windows + W** | widgets : l'Explorateur revient un moment |
| **Windows + X** | menu du bouton Démarrer ; le clic droit sur le logo Windows aussi (Maj + clic droit : menu de la barre) |
| **Windows + Y** | seulement avec un casque de réalité mixte |
| **Windows + Z** | où mettre la fenêtre de devant : moitiés, coins, tout l'écran |
| **Windows + point** | émojis, à la barre : voir plus bas |
| **Windows + point-virgule** | pareil |
| **Windows + virgule** | bureau, tant que la touche Windows est tenue |
| **Windows + Pause** | page « Système », sans l'Explorateur |
| **Windows + Impr. écran** | tous les écrans, copiés et gardés dans Captures d'écran |
| **Impr. écran** | la même capture que Windows + Maj + S, si le réglage de Windows est allumé ; sinon Windows copie l'écran |
| **Alt + Impr. écran** | copie la fenêtre de devant, par Windows |
| **Windows + Tab** | toutes les fenêtres : flèches et Entrée, ou un clic |
| **Ctrl + Alt + Tab** | pareil |
| **Alt + Tab** | la liste des fenêtres de la barre |
| **Alt + Maj + Tab** | la même, à l'envers |
| **Alt + Échap** | fenêtre suivante, par Windows |
| **Alt + F4 sur le bureau** | éteindre, redémarrer, mettre en veille ou se déconnecter |
| **Windows + Origine** | réduire toutes les autres fenêtres, puis les remettre |
| **Windows + F1** | aide de Windows : l'Explorateur revient un moment |
| **Windows + 1** | le programme numéro 1 de la barre, et ainsi de suite |
| **Windows + 0** | le dixième |
| **Windows + Maj + 1** | une nouvelle fenêtre de ce programme |
| **Windows + Ctrl + 1** | sa dernière fenêtre |
| **Windows + Alt + 1** | son menu : nouvelle fenêtre, épingler, fermer (les listes récentes sont dans l'Explorateur) |
| **Windows + Ctrl + Maj + 1** | l'ouvrir en administrateur |
| **Windows + flèches** | mortes : Windows garde ces touches. À la place : Ctrl + Alt + Windows + flèches, ou Windows + Z |
| **Windows + Maj + gauche ou droite** | mortes aussi. À la place : Ctrl + Alt + Windows + Maj + gauche ou droite |
| **Windows + Maj + haut ou bas** | étire la fenêtre en hauteur, par Windows |
| **Windows + Alt + haut ou bas** | moitié du haut, moitié du bas |
| **Windows + Alt + gauche ou droite** | moitié gauche, moitié droite |
| **Windows + Ctrl + D** | un bureau virtuel de plus (ceux de la barre, voir plus bas) |
| **Windows + Ctrl + gauche ou droite** | le bureau d'à côté |
| **Windows + Ctrl + F4** | fermer ce bureau : ses fenêtres passent sur le voisin |
| **Windows + Ctrl + Maj + gauche ou droite** | emporter la fenêtre de devant sur le bureau d'à côté |
| **Windows + Espace** | langue du clavier suivante |
| **Windows + Maj + Espace** | la précédente |
| **Windows + Ctrl + Espace** | la suivante aussi |
| **Touche Office et une lettre** | Word, Excel et les autres : l'Explorateur revient un moment |
| **Windows + Alt + F** | envoyer un avis à Microsoft : l'Explorateur revient un moment |
| **Alt + Maj** | langue du clavier suivante, par Windows, si ce raccourci est allumé dans ses réglages |
| **Windows + plus** | loupe, par Windows |
| **Windows + Ctrl + Entrée** | Narrateur, par Windows |
| **Windows + Ctrl + Maj + B** | relance la carte graphique, par Windows |
| **Ctrl + Maj + Échap** | Gestionnaire des tâches, par Windows |
| **Touches Calculatrice, Courrier, Navigateur, Musique et Ce PC** | le programme demandé |
| **Touches de volume et de lecture** | volume et musique de la barre |

## Bureaux virtuels pendant le remplacement

Ceux de Windows partent avec l'Explorateur : la barre a les siens, neuf au plus. Un repère montre leurs numéros dès qu'il y en a deux ; un clic
change de bureau, un clic droit en ouvre un autre ou ferme celui-là. Clic droit sur un programme, « Envoyer vers » : un autre bureau, un nouveau,
ou tous les bureaux. La barre et Alt + Tab ne montrent que le bureau à l'écran, sauf avec « Montrer les fenêtres de tous les bureaux »
(Personnaliser, Programmes). Un programme qui passe devant depuis un autre bureau y emmène.

Aucune fenêtre ne doit se perdre :

- Une fenêtre d'un autre bureau est seulement cachée, comme par `ShowWindow`. Elle porte une marque, et la liste est écrite dans
  `bureaux-<session>.tsv` avant de rien cacher. Si la liste ne peut pas s'écrire, le bureau ne change pas.
- Tout revient à l'écran, sur un seul bureau, quand la barre se ferme, rend la place ou se met à jour, quand la session se termine, et quand elle
  plante (son second programme s'en occupe). `Barre.exe --remontrer` le fait à la main quand plus aucune barre n'est ouverte.
- Une fenêtre que son programme garde cachée n'est jamais montrée. Une fenêtre réduite reste réduite.
- Les fenêtres rangées sur un autre bureau de Windows : sans l'Explorateur, plus personne ne pourrait les montrer. Avant son départ, la barre les
  cache un tiers de seconde puis les remontre, ce qui les ramène à l'écran, et les range ensuite sur ses propres bureaux. Si l'une refuse (un
  programme en administrateur, un programme figé), l'Explorateur reste et la barre dit laquelle.
- Restent sur tous les bureaux : les programmes ouverts en administrateur, ceux qui ne répondent plus, le plein écran et les applications du Store.
  Pendant un jeu en plein écran, les raccourcis de bureau ne font rien.
- Limite : si un programme cache lui-même une fenêtre pendant qu'elle est sur un autre bureau, la barre ne peut pas le savoir et la remontre.

## Émojis et presse-papiers pendant le remplacement

Ceux de Windows demandaient l'Explorateur : quatre à cinq secondes, et parfois rien. Ceux de la barre s'ouvrent tout de suite, sous la ligne où
l'on écrit (près de la souris si le programme ne dit pas où elle est), et écrivent dans la fenêtre d'où l'on vient. Tout se fait au clavier.
Un second appui, Échap ou un clic ailleurs les referme.

- **Émojis** (Windows + point) : écris pour chercher, en français ou en anglais. Flèches pour choisir, Entrée pour l'écrire, Maj + Entrée pour en
  réunir plusieurs, Tab pour changer de catégorie, Ctrl + T pour la teinte de peau. Ils sont dessinés avec la police de Windows : ceux qu'elle ne
  connaît pas ne sont pas montrés, dont les drapeaux de pays. Les derniers choisis et la teinte sont gardés dans `saisie.tsv`.
- **Presse-papiers** (Windows + V) : flèches et Entrée pour coller, Espace pour épingler, Suppr pour effacer, Maj + Suppr pour tout effacer sauf les
  épinglés. Un texte est recollé sans sa mise en forme, sauf la toute dernière copie. Les fichiers copiés n'y sont pas.

Ce que tu copies reste à toi :

- L'historique est éteint tant que tu ne l'as pas allumé ; s'il l'était déjà dans Windows, la barre compte ça comme un oui. « Éteindre » l'arrête
  et oublie tout.
- Certains outils d'optimisation coupent celui de Windows (`AllowClipboardHistory` à 0) : la barre reste alors éteinte jusqu'à ton clic sur
  « Activer », et ne change rien à ce réglage. Sur un PC géré par une entreprise ou une école, elle le respecte et ne propose pas d'activer.
- Il est gardé dans la mémoire de la barre seulement : la barre ne l'écrit dans aucun fichier ni dans son journal, et ne l'envoie nulle part. Il
  est donc perdu quand elle se ferme, se met à jour ou que le PC s'éteint, **les épinglés aussi**.
- N'y entre jamais ce qu'un programme marque comme confidentiel (`ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory` à 0,
  `Clipboard Viewer Ignore`), ni ce que copient les gestionnaires de mots de passe connus. Un mot de passe copié depuis une page web ou un simple
  texte, sans cette marque, y entre comme le reste : rien ne le distingue.
- Au plus 25 entrées et 20 Mo ; les plus vieilles s'en vont d'abord, sauf les épinglées.

Windows ne laisse pas écrire dans une fenêtre ouverte en administrateur : la barre le dit. Un texte choisi est alors copié, Ctrl + V le colle.

## Limites

- Le verre montre le fond d'écran de Windows, pas les fenêtres placées dessous, ni un fond animé (Wallpaper Engine).
- Une fenêtre ouverte en administrateur ne suit pas le changement de place quand on passe d'un choix à l'autre pour les fenêtres agrandies.
- Sans l'Explorateur, Windows + flèches ne range plus les fenêtres : Windows garde ces touches pour lui, sans rien en faire.
  La barre répond à Ctrl + Alt + Windows + flèches (avec Maj : d'un écran à l'autre).
- Un dossier ouvert avec l'Explorateur pendant le remplacement laisse parfois son programme ouvert après sa fermeture (environ 40 Mo, vu sur
  Windows Server 2025). La barre ne l'arrête pas de force : une copie de fichiers peut encore y tourner. Avec Dossiers, il ne s'ouvre pas. La Corbeille ouvre toujours celui
  de Windows (54 Mo ouverte, sans sa barre) : sous Windows 11 il s'arrête une demi-minute après la fermeture, sous Windows Server 2025 il reste.
- Changer « Ne pas déranger » et Lumière nocturne : aucune voie officielle pour un programme comme celui-ci. Les boutons ouvrent
  la page ou le volet de Windows.
- Sans l'Explorateur, et sans remplaçant : la fenêtre « Choisis quoi faire » quand on branche une clé (elle apparaît dans la barre), le choix d'une
  seconde fenêtre après avoir tiré la première contre un bord, « Windows à la une » (la dernière image reste), les boutons
  qu'un programme met sous sa miniature, les alertes de sécurité et de synchronisation, l'association d'un appareil Bluetooth ou d'un téléphone
  hors des Paramètres, et les groupes du menu Démarrer des très vieux installateurs (DDE).
- Notifications : pas de réponse rapide ni de « Rappeler plus tard ». Une application du Store passe devant au clic, sans aller au bon endroit.
  « Ne pas déranger » les retient toutes, même les alarmes et les programmes que Windows laisserait passer.
  Une notification que son programme voulait « sans bannière » a quand même sa carte : Windows ne le note nulle part où le lire.
- Quand l'Explorateur revient, même un moment pour les Paramètres, il montre lui-même les notifications arrivées en son absence, déjà vues ici ou non :
  une fois chacune, l'une après l'autre, six ou sept secondes chaque fois, sans limite d'âge vue (neuf minutes essayées). S'il repart avant la fin,
  le reste attend son prochain retour. Aucune voie officielle trouvée pour lui dire qu'elles ont été vues.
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

    Barre.exe --scenario      215 vérifications, résultat dans scenario.txt
    Barre.exe --largeurs      des écrans de toutes les largeurs, couchés et debout : photos et vérifications
    Barre.exe --remplace      30 vérifications du remplacement, avec faux-bureau.exe --barres et --appli 3
    Barre.exe --photos        photos de la barre avec de fausses fenêtres
    Barre.exe --glisser       fluidité d'une réglette
    Barre.exe --vitrine       photos à montrer : fond, musique et mesures inventés

`faux-bureau.exe` crée une fausse barre des tâches, une par écran, qui répond aux mêmes messages que la vraie et note ce qu'elle reçoit.
Elle sait aussi se figer, redémarrer, faire naître ses autres barres en retard et refuser une place.
`--annonce 1500` joue un Explorateur qui revient : ses barres se montrent, et il ne l'annonce qu'une seconde et demie plus tard.

## Licences

`motion`, `shapes` et `compose` viennent de Smooth 0.6.0, sous licence MIT ou Apache-2.0 (voir `../briques/LISEZMOI.md`). Rien ne vient de sa partie GPL.
La disposition des messages des icônes près de l'heure est celle que décrit ManagedShell (Apache-2.0) ; aucun code n'en est copié.
