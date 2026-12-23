# TrayCompact

Règle la barre des tâches de Windows 11 : sa hauteur, la taille des icônes et l'écart entre elles.
Windows 11 donne aujourd'hui 32 px à chaque icône près de l'heure, contre 24 px à sa sortie ; l'icône elle-même fait 16 px.

| Réglage | De | Windows | À |
| --- | --- | --- | --- |
| Taille de la barre | 32 px | 48 px | 64 px |
| Taille des icônes (près de l'heure) | 14 px | 16 px | 32 px, et au moins 12 px de moins que la barre |
| Écart (place donnée à chaque icône) | 18 px | 32 px | 32 px |

Les icônes des programmes font la moitié de la barre, comme dans Windows (24 px pour 48). Avec « Tout à la même taille »,
elles prennent la même taille que celles près de l'heure.

## Icône et profils

- Une icône reste près de l'heure. Clic : la fenêtre de réglage. Clic droit : les profils, « Windows d'origine »,
  « Régler… » et « Quitter », qui remet la barre d'origine sans perdre les réglages.
- Windows 11 range les nouvelles icônes derrière la flèche. Le programme sort la sienne une seule fois
  (`IsPromoted` dans `HKCU\Control Panel\NotifyIconSettings`, pour lui seul, puis `IconeSortie=1` dans le fichier de réglages).
- Un profil garde la hauteur de la barre, la taille des icônes, l'écart et « Tout à la même taille ». Six au plus. Ce qu'on
  règle se garde dans le profil utilisé. « Windows d'origine » n'en utilise et n'en change aucun.
- Au premier lancement : « Normal » (le réglage en place), « 2022 » (Windows 11 à sa sortie : barre de 48, icônes de 16,
  écart de 24), « Petite barre » et « Grande barre ».

## Fonctionnement

- `TrayCompact.exe` reste en arrière-plan et propose le réglage. Il charge `TrayCompact-<version>.dll` dans
  `explorer.exe` par l'API de diagnostic XAML de Microsoft (`InitializeXamlDiagnosticsEx`), et recommence si
  l'explorateur redémarre.
- Une seule DLL est branchée par explorateur, et rien n'est démonté ensuite : « Windows d'origine » la met en sommeil.
  Une nouvelle version de la DLL ne sert donc qu'après un redémarrage de l'explorateur ou de Windows.
- Le moteur de diagnostic n'est actif que quelques millisecondes, le temps de trouver les zones de notification (au
  branchement et quand une barre apparaît). Le suivi passe ensuite par les événements XAML ordinaires.
- La DLL pose des tailles sur les éléments d'affichage `SystemTray.*` et `Taskbar.*`, et garde les valeurs d'origine pour
  les remettre. Aucun fichier de Windows n'est modifié.
- Pour la hauteur, elle change celle de `TaskbarFrame` et de `SystemTrayFrame` ; Windows adapte lui-même la fenêtre de la
  barre et la place laissée aux autres fenêtres. Il réécrit aussi 48 après chaque changement : la DLL le voit au moment de
  l'écriture et remet sa valeur avant la mise en page (`OnHeightWritten`). S'il insiste sans arrêt, elle lui laisse la sienne.
- Une barre plus basse ou plus haute change le nombre de lignes d'icônes du bureau, et Windows ressort alors la disposition
  qu'il avait retenue pour ce nombre de lignes. Le programme relève la place des icônes avant le changement et les remet
  dans leur case juste après (`src/desktop.h`, par les interfaces publiques du bureau).
- Pour que d'autres programmes puissent suivre, le titre de sa fenêtre cachée `TrayCompact.Host` dit le réglage en cours :
  `TC2 <écart> <barre> <icônes> <même taille : 0 ou 1>`. Les logos de batterie d'Opti Monor le lisent.
- `TrayCompact.exe --regler <écart> <barre> <icônes> <même taille : 0 ou 1>` change le réglage comme le feraient les curseurs, et
  `--profil <n>` prend un profil (0 : « Windows d'origine »). L'onglet « Barre des tâches » d'Opti Monor s'en sert.
- Si l'explorateur s'arrête deux fois de suite juste après l'activation, TrayCompact se désactive et prévient.
- Le réglage et les profils (`[Profil 1]`, `[Profil 2]`…) sont dans `TrayCompact.ini`, à côté du programme, en Unicode pour les noms.

## Après une mise à jour de Windows

Si un réglage n'a plus d'effet, les noms ou styles `SystemTray.*` ou `Taskbar.*` ont sans doute changé : voir `ApplyTo`,
`ApplyAppIcon` et `ApplyHeight` dans `src/tap.cpp`. Changer le numéro de version de `kDllFile` (`src/shared.h`) à chaque modification de la DLL.

    .\build.ps1 -Bench     compile et prépare le banc d'essai (Visual Studio C++ et SDK Windows 11)
    .\install.ps1          installe pour l'utilisateur courant

Vérifications, sur une réplique de la barre, sans toucher à la vraie (l'icône près de l'heure n'y est pas : à voir sur la vraie barre) :

    build\bench\test.exe build\bench\bench.exe build\bench\TrayCompact.exe
    build\bench\resident.exe build\bench\bench.exe build\bench\TrayCompact.exe
    build\bench\ordres.exe build\bench\bench.exe build\bench\TrayCompact.exe
    build\bench\cycles.exe build\bench\bench.exe build\bench\TrayCompact.exe 40 60 agite
    build\bench\bureau.exe   la place des icônes du bureau (calcul seul)
    .\bench\fenetre.ps1     la fenêtre de réglage, hors de l'écran

## Tout enlever

Décocher « Lancer au démarrage de Windows », puis clic droit sur l'icône près de l'heure et « Quitter ». Supprimer ensuite le dossier
`%LOCALAPPDATA%\Programs\TrayCompact` et le raccourci TrayCompact du menu Démarrer. Si la DLL est encore utilisée,
elle s'efface après un redémarrage.
