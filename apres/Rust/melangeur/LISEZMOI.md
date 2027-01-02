# Mélangeur

Le volume de chaque application, près de l'horloge. Une petite alternative à EarTrumpet, sans moteur .NET ni carte graphique.

Livré avec Opti Monor (`Application\Lanceur\Melangeur.exe`, ouvert depuis l'onglet « Nos programmes »), il marche aussi tout seul. En français et en anglais : la langue est celle choisie dans Opti Monor, sinon celle de Windows. Le rouvrir alors qu'il tourne montre son panneau ; `--ouvrir` le montre dès le lancement.

## S'en servir

| Geste | Effet |
| --- | --- |
| Clic sur l'icône | ouvre ou ferme le panneau |
| « Tout afficher », en bas | montre aussi les autres appareils, les programmes silencieux, les sons système et le micro par défaut. Un deuxième clic revient |
| Clic sur l'image d'une application | coupe ou remet son son |
| Clic sur le petit casque (ou l'enceinte) à droite d'une application | choisit sa sortie et son micro, comme dans les réglages de Windows. En couleur : elle a une sortie à elle. En gris : elle suit celle par défaut |
| Clic sur la roue dentée, en haut à droite | ouvre la fenêtre « Son » de Windows (lecture, enregistrement, appareils désactivés). Aussi au clic droit sur l'icône |
| Molette sur une ligne | plus ou moins 2 %. Quand tout ne tient pas à l'écran, elle fait défiler |
| Flèches, Espace, Entrée, Échap | choisir une ligne et la régler, couper, choisir sa sortie, fermer |
| Clic droit sur l'icône | sortie et micro par défaut, réglages de Windows, lancer au démarrage, quitter |
| Clic du milieu, molette sur l'icône | couper, régler le volume général (sur la barre de Windows) |

Le trait plein montre le son en train de jouer.

## Ce qui s'affiche

La sortie par défaut, toujours, puis les programmes dont il sort vraiment du son. Un appareil où rien ne joue ne se montre pas.

- Panneau ouvert, une ligne montrée reste, même si le programme se tait. Un programme qui se met à sonner s'ajoute quand la souris est au repos.
- Un programme coupé ou mis à 0 depuis le panneau reste montré aux ouvertures suivantes, même arrêté, jusqu'à la fermeture du mélangeur. Ensuite, il revient dès qu'il joue : Windows donne le niveau avant le volume et la coupure.
- Un programme entendu il y a moins de dix minutes et dont le flux est encore ouvert revient aussi : un appel où personne ne parle à cet instant.
- Le même programme sur deux sorties, au même volume : une ligne (« Discord · 2 sorties ») qui règle les deux. À des volumes différents : une ligne sous chaque appareil.
- `audiodg`, le moteur de Windows, ne se montre jamais. `SteelSeriesSonar`, qui rejoue le son des autres, seulement dans « Tout afficher ».

## Ce qu'EarTrumpet fait et pas lui

- Les sons système n'ont pas de bouton de sortie : les réglages de Windows le font (le menu y mène).
- Pas de raccourci clavier général.

## Mesuré le 31/12/2026

| | Gestionnaire des tâches | Mémoire privée réservée |
| --- | --- | --- |
| EarTrumpet 2.3.0, panneau fermé (le 30/12/2026) | 22,7 Mo | 41,8 Mo |
| Mélangeur, avant la première ouverture | 0,1 Mo | 1,9 Mo |
| Mélangeur, refermé après 25 ouvertures | 0,5 Mo | 5,8 Mo |
| Mélangeur, panneau ouvert | 4,3 Mo | 6,1 Mo |
| Mélangeur, « Tout afficher » | 4,5 Mo | 6,3 Mo |

Avec une seule sortie et presque aucun programme ouvert. La 0.4.1, remesurée au même moment, donne les mêmes chiffres à 0,2 Mo près. Plus il y a de programmes à montrer, plus ces chiffres montent : le 30/12/2026, avec Discord, Spotify et d'autres, la 0.4.1 avait 9,0 Mo réservés panneau ouvert et 8,6 Mo refermé.

Fermé, le programme rend sa mémoire à Windows : la première colonne est donc très basse. La deuxième est la plus honnête pour comparer.

## Fluidité à la souris

Dix faux appareils, souris à 1000 Hz, pendant trois secondes (`simule.exe banc`).

| | 0.4.1 | 0.4.2 | 0.4.2, « Tout afficher » |
| --- | --- | --- | --- |
| Images par seconde pendant le geste | 0 | 1021 | 1025 |
| De la souris à l'image, médiane | l'image attend l'arrêt de la souris | 0,25 ms | 0,27 ms |
| Travail de la fenêtre par mouvement, médiane | 20,9 ms | 0,01 ms | 0,01 ms |

La 0.4.1 redessinait tout le panneau à chaque mouvement. Le mouvement suivant arrivait avant la fin, et Windows ne peint une fenêtre que quand aucun mouvement n'attend. Maintenant, seule la ligne tenue se redessine, et tout de suite. Le son est réglé par un autre fil : un appareil qui met 5 ms à répondre ne change presque rien à ces chiffres.

## Refaire et essayer

`cargo build --release --examples --bins`. Si le chemin du dossier est trop long, `CARGO_TARGET_DIR` vers un dossier court.

- `simule.exe essai` : le panneau devant dix faux appareils (`examples/faux`), sur un bureau invisible. `simule.exe banc` : fluidité à la souris. `simule.exe --photo panneau.bmp` : son image. Rien de ce qu'il règle n'existe.
- `essai.exe Melangeur.exe` : ouvre, glisse, coupe, mesure, sur un bureau invisible. Ne règle que son propre son, inaudible.
- `routes.exe` : lit l'état, la sortie et le micro de chaque application, sans rien changer.
- `sonde.exe` : le temps que prend chaque appel au son de Windows.
- `menus.exe Melangeur.exe` : où s'ouvre le menu de sortie de chaque application, sur un bureau invisible.
- `micro.exe 45` : niveaux et bruit de fond du micro par défaut, sans rien enregistrer. `micro.exe 45 14` règle d'abord son gain à 14 dB.
- `Melangeur.exe --photo panneau.bmp` (`--clair`, `--tout`) : le panneau dans un fichier. `--quitter` ferme celui qui tourne et l'attend (0 : fermé).
