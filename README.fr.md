<p align="center"><img src="Application/Lanceur/Logo.png" width="96" alt="Logo d'Opti Monor"></p>
<h1 align="center">Opti Monor en Rust : aperçu</h1>
<p align="center"><a href="README.md">English</a> | <b>Français</b></p>
<p align="center">Toute l'application Opti Monor, réécrite en Rust, avec une nouvelle allure et quelques nouveautés.<br>C'est un aperçu : la version normale est <a href="https://github.com/Monorxc/Opti-Monor/blob/main/README.fr.md">sur la page principale</a>.</p>
<p align="center"><a href="https://github.com/Monorxc/Opti-Monor/releases/tag/rust-v0.8.20"><b>Télécharger l'aperçu</b></a> | <a href="https://github.com/Monorxc/Opti-Monor/releases/latest">Télécharger la version normale</a></p>

![L'accueil de la version en Rust](.github/images/rust/accueil.png)

## À lire avant

Tous les onglets sont là, mais cette version n'a servi que sur un seul PC. Ces actions ont été essayées sur des copies et des simulations, jamais encore pour de vrai :

- passer en mode Jeu et en revenir ;
- le nettoyage ;
- désactiver un service, un périphérique ou un programme au démarrage ;
- les réglages AMD et les résolutions sur mesure ;
- installer ou mettre à jour un logiciel, Spotify personnalisé ;
- la taille de la barre des tâches ;
- mettre à jour ou retirer Opti Monor ;
- déconnecter une manette.

Crée d'abord un point de restauration, dans **Réglages**. Si tu veux du solide, prends la [version normale](https://github.com/Monorxc/Opti-Monor/releases/latest).

## L'essayer

1. Si tu as déjà Opti Monor : coupe les logos dans **Batteries**, puis ferme-le. Les deux versions ne doivent pas tourner en même temps.
2. Télécharge **Opti-Monor-Rust-0.8.20.zip** depuis la [page de l'aperçu](https://github.com/Monorxc/Opti-Monor/releases/tag/rust-v0.8.20).
3. Fais un clic droit sur le fichier ZIP, puis **Propriétés**. Coche **Débloquer** en bas, puis **OK**.
4. Fais un clic droit dessus, puis **Extraire tout**, dans un dossier à part. Ne l'extrais pas par-dessus la version normale.
5. Ouvre **OptiMonorRust.exe**.

Elle démarre avec des réglages neufs. Pour y mettre les tiens : « Garder une copie » dans l'onglet **Opti Monor** de la version normale, puis « Retrouver une copie » dans celle-ci.

Ensuite, un petit logo en bas du menu te prévient quand un nouvel aperçu est sorti, et un clic l'installe.

L'application n'est pas signée : si Windows affiche « Windows a protégé votre ordinateur », clique sur **Informations complémentaires**, puis **Exécuter quand même**, seulement si tu l'as téléchargée sur cette page.

**Revenir en arrière :** dans l'onglet **Opti Monor**, « Retirer Opti Monor » remet tout comme avant, puis tu supprimes le dossier. Le dossier contient aussi la version normale, `Opti Monor.exe`, avec les mêmes profils.

## Ce qui change

- **Nouvelle allure :** du verre clair et 26 fonds, chacun avec ses couleurs. En clair ou en sombre.
- **Plus rapide :** sur le PC où ça a été mesuré, la fenêtre s'ouvre en 0,1 seconde environ au lieu de 2, et prend environ 120 Mo de mémoire au lieu de 300.
- **Logos des batteries, écran par écran :** au début de la barre, à côté du logo Windows ou à côté de l'horloge, avec un curseur pour les déplacer.
- **Des logos légers :** le petit programme qui reste ouvert pour eux toute la journée prend environ 4 Mo de mémoire au lieu de 50, et lit tes appareils plus vite. Même allure, mêmes menus.
- **Ta souris Logitech sans G HUB :** un interrupteur de l'onglet Souris ferme G HUB et libère environ 250 Mo de mémoire. Opti Monor règle lui-même la fréquence et les DPI, et les redonne à la souris chaque fois qu'elle se rallume. Un clic remet G HUB.
- **Une recherche à elle :** un interrupteur de l'onglet Barre des tâches remplace la recherche de Windows, qui garde environ 280 Mo de mémoire. Tape dans le menu Démarrer : tes applications, les réglages, tes fichiers et tes calculs arrivent. La fenêtre s'ouvre à la place de ce menu, et tu peux la faire glisser où tu veux : elle s'en souvient. Fermée, elle ne prend rien. Un clic et un redémarrage remettent celle de Windows.
- **Temps restant :** sous le nom de chaque appareil sans fil, combien de temps sa batterie va tenir. Il part de ce qu'annonce le fabricant, puis se corrige avec ton usage.
- **Déconnecter une manette :** clic droit sur son logo, ou onglet **Batteries**. Jamais la souris ni le clavier. Sans fil, elle revient en appuyant sur son bouton ; avec un câble, en le rebranchant ou depuis l'application. Une manette à câble comme la DualSense continue de se recharger pendant ce temps. Tu peux aussi choisir qu'elle reste déconnectée jusqu'à ce que tu la remettes toi-même.
- **Barre des tâches, écran par écran :** cache-la sur certains écrans et garde-la sur d'autres, dans l'onglet **Barre des tâches**.
- **Nettoyage sans attente :** le nettoyage de disque ne passe plus par l'outil de Windows. Les mêmes choses partent, plusieurs à la fois : tu coches ce qui part, sur quels disques, et tu vois ce que chacune libère. Les petits rapports d'écran bleu et le dossier Téléchargements ne sont jamais vidés.
- **Ce qui remplit tes disques :** l'onglet **Fichiers** montre quels dossiers et quels fichiers prennent de la place, sur chaque disque. Un million de fichiers sont lus en quelques secondes, et rien n'est effacé de là. Tu peux aussi retrouver n'importe quel fichier par son nom, sur tous tes disques, pendant que tu écris.
- **Un Mode Jeu qui voit les icônes près de l'heure :** Roblox, TranslucentTB, Wootility, Adrenalin, Afterburner… Chacun a sa ligne, avec ce que tu perds en le fermant. « Fermer le maximum » les coche tous d'un coup, sauf ce qui a une fenêtre ouverte, ton VPN, ton antivirus et ce qui s'occupe du son, de tes manettes ou des ventilateurs.
- **Visual C++ remis à neuf :** quand un jeu ne s'ouvre plus, l'onglet **Mises à jour** montre quelles versions sont là ou abîmées, et les réinstalle proprement depuis le site de Microsoft.
- **Archives :** l'onglet **Fichiers** ouvre les .zip, .7z et .rar et crée des .zip et des .7z, sans WinRAR. Il faut Windows 11 à jour ; les archives avec un mot de passe ne sont pas prises en charge.
- **Musique (premier essai) :** un lecteur à part, fait maison, pour Spotify et les musiques de ton PC, à ouvrir depuis l'onglet **Outils**. Thèmes, paroles, égaliseur, mode cinéma. Il n'est pas fait par Spotify et demande un compte Premium. Il peut utiliser Soloist, le moteur officiel de Spotify, que tu prends chez eux avec ta clé personnelle ; pas encore essayé avec un vrai compte. L'autre moteur n'est pas autorisé par Spotify, qui peut le bloquer. Il ne retire pas de publicité et ne garde aucun titre.
- **Sa propre barre des tâches (essai) :** une barre flottante en verre clair, sur chaque écran si tu veux : programmes, recherche, musique, batteries, icônes près de l'heure. À côté de celle de Windows, ou à sa place. Celle de Windows est alors cachée, jamais supprimée : elle revient quand tu veux, ou toute seule si la nôtre s'arrête. La remplacer ne libère pas de mémoire.
- **Diagnostic du PC :** pour un souci qui n'arrive que chez toi, l'application vérifie tes écrans, ta barre des tâches, tes batteries et ta carte graphique, et en fait un rapport.

![Les batteries et les manettes](.github/images/rust/batteries-fr.png)

![Le lecteur de musique, avec de faux titres](.github/images/rust/musique.png)

![La barre des tâches d'Opti Monor, avec un faux titre](.github/images/rust/barre.png)

![L'accueil dans un thème clair](.github/images/rust/clair.png)

Un problème ? Dans l'onglet **Opti Monor**, « Signaler un problème » vérifie ton PC et prépare un message sans ton nom ni tes dossiers. Rien ne part tout seul : tu le lis, tu retires ce que tu veux, puis tu le colles ou tu l'enregistres dans un fichier. Envoie-le dans une [issue](https://github.com/Monorxc/Opti-Monor/issues) en disant que c'est la version en Rust.

## Pour les développeurs

| Dossier | Contenu |
| --- | --- |
| `Rust/application` | l'application, en Rust |
| `Rust/logos` | les logos des batteries dans la barre des tâches et le profil tout seul, `Batteries.exe` |
| `Rust/lecture` | ce qui utilise la carte graphique, et les périphériques, pour la version normale, `Lecture.exe` |
| `Rust/carte` | les réglages de la carte graphique, pour la version normale, `Carte.exe` |
| `Rust/musique` | le lecteur de musique, `Musique.exe` |
| `Rust/barre` | la barre des tâches, `Barre.exe` |
| `Rust/briques` | le dessin, les mouvements et le verre |
| `Application` | les listes, les traductions, et la version normale, `Opti Monor.exe` |

    cd Rust/application
    cargo build --release
    cargo test

Pareil dans `Rust/logos`, `Rust/lecture`, `Rust/carte`, `Rust/musique` et `Rust/barre`.

Le ZIP est fabriqué par GitHub à partir de ce code : `.github/workflows/publier-rust.yml`.

## Crédits

`shapes`, `motion` et `compose`, dans `Rust/briques`, viennent de [Smooth](https://github.com/fursonek/smooth) (MIT ou Apache-2.0). Les autres projets libres contenus dans le programme sont dans `Rust/Licences.txt`, avec leurs licences. Les crédits de la [version normale](https://github.com/Monorxc/Opti-Monor/blob/main/README.fr.md#crédits) valent aussi ici.
