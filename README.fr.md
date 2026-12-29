<p align="center"><img src="Application/Lanceur/Logo.png" width="96" alt="Logo d'Opti Monor"></p>
<h1 align="center">Opti Monor</h1>
<p align="center"><a href="README.md">English</a> | <b>Français</b></p>
<p align="center">Application d'optimisation pour Windows, avec un mode Jeu et un mode Bureautique : un clic pour passer de l'un à l'autre, et tu reviens en arrière quand tu veux.<br>Elle affiche aussi la batterie de ta souris, de ton casque et de ta manette dans la barre des tâches.</p>
<p align="center"><a href="https://github.com/Monorxc/Opti-Monor/releases/latest"><b>Télécharger Opti Monor</b></a></p>

**Opti Monor en une minute** (les appareils montrés sont des exemples) :

https://github.com/user-attachments/assets/b0128b37-e343-46d3-9068-afbbb1e3b940

![L'accueil d'Opti Monor](.github/images/accueil.png)

## Installer

1. Télécharge **Opti-Monor-1.11.6.zip** depuis la [dernière version](https://github.com/Monorxc/Opti-Monor/releases/latest).
2. Fais un clic droit sur le fichier ZIP, puis **Propriétés**. Coche **Débloquer** en bas, puis **OK**.
3. Fais un clic droit dessus, puis **Extraire tout**. Choisis un dossier à toi, comme Documents.
4. Dans le dossier extrait, ouvre **Opti Monor.exe**.

Il n'y a rien d'autre à installer. L'application est prévue pour Windows 10 et 11, en 64 bits.

**Langue :** l'application s'ouvre en français si Windows est en français, en anglais sinon. Ça se change dans l'onglet **Opti Monor**, avec **Langue (Language)**.

**Si Windows affiche « Windows a protégé votre ordinateur » :** c'est parce que l'application n'est pas signée. Clique sur **Informations complémentaires**, puis **Exécuter quand même**, seulement si tu l'as téléchargée sur cette page. Si le Contrôle intelligent des applications de Windows 11 est activé, il bloque les applications non signées et Opti Monor ne s'ouvrira pas.

## Opti Monor en Rust (aperçu)

Toute l'application est en train d'être réécrite en Rust : une nouvelle allure en verre clair, une fenêtre qui s'ouvre presque tout de suite, et quelques nouveautés, comme déconnecter une manette depuis son logo ou cacher la barre des tâches sur certains écrans seulement.

![L'accueil de la version en Rust](.github/images/rust/accueil.png)

**[Télécharger l'aperçu en Rust](https://github.com/Monorxc/Opti-Monor/releases/tag/rust-v0.8.20)** | [Ce qui change, et son code](https://github.com/Monorxc/Opti-Monor/blob/rust/README.fr.md)

C'est un aperçu : elle n'a servi que sur un seul PC, et plusieurs actions n'ont encore été essayées qu'en simulation. Elle se met dans son propre dossier, et Opti Monor ne la propose jamais comme mise à jour. La version ci-dessus reste la version normale.

## Ce qu'elle fait

La recherche en haut du menu trouve un réglage et t'y emmène. Juste au-dessus, tu choisis le profil affiché, depuis n'importe quel onglet. Au premier lancement, l'application te propose les réglages conseillés pour ton PC : rien ne change sans ton clic.

| Onglet | À quoi il sert |
|---|---|
| **Accueil** et **Profils** | Un profil par usage ou par jeu : souris, écrans, alimentation, réglages Windows, applis à fermer. Tu peux aussi fermer tous les lanceurs de jeux d'un coup. Un profil peut s'appliquer tout seul au lancement d'un jeu, et se partager avec un ami |
| **Souris** | Fréquence de 125 à 8000 Hz et DPI, pour les souris Logitech avec G HUB |
| **Écrans** | Fréquence, résolution et HDR de chaque écran. Avec une carte AMD, tu peux aussi créer une résolution sur mesure |
| **Batteries** | Niveau des souris, claviers, casques et manettes sans fil de nombreuses marques (Logitech, Razer, SteelSeries, Corsair, HyperX, PlayStation...), avec des logos dans la barre des tâches, à la taille que tu veux |
| **Barre des tâches** | L'icône d'Opti Monor et ses raccourcis au clic droit (modes, Hz et DPI de la souris, quitter), icônes toujours visibles à côté de l'horloge, éléments à masquer (recherche, vue des tâches, heure, cloche...), taille de la barre et de ses icônes |
| **Alimentation** | Extinction de l'écran, mise en veille, mode d'alimentation |
| **Réglages** | Réglages Windows pour le jeu, services de Windows Update et de Windows Search, sécurité avec les risques expliqués, points de restauration |
| **Confidentialité** | Ce que Windows et tes applis envoient : diagnostics, publicité, historique. Un interrupteur par ligne, ou tout couper d'un coup dans Windows |
| **Applis** | Accélération matérielle, overlays en cours, programmes au démarrage. La vue **Services** règle ou désactive ceux de Windows et de tes logiciels, avec un conseil pour chacun, et peut couper en une fois ceux qui ne servent à rien |
| **Outils** | Logiciels utiles : ceux que tu as déjà, puis ceux que tu peux installer. **Spotify personnalisé** ajoute à Spotify des thèmes et des extensions avec Spicetify et sa boutique Marketplace, les remet après une mise à jour de Spotify, et revient au Spotify normal en un clic |
| **Mises à jour** | Opti Monor, pilote graphique, BIOS et logiciels du PC : ce qui est à mettre à jour, ce qui est à jour. **Tout mettre à jour** les fait l'un après l'autre, et l'œil barré laisse un logiciel de côté |
| **Périphériques** | Périphériques audio et système à couper si tu ne t'en sers pas |
| **Carte graphique** | Réglages du pilote AMD ou NVIDIA |
| **FPS** | Mesure un jeu avant et après un réglage, pour voir s'il change vraiment quelque chose |
| **Nettoyage** | Fichiers temporaires, périphériques débranchés et nettoyage de disque de Windows, pendant que tu continues à te servir de l'application |
| **Événements** | Plantages, erreurs et écrans bleus de Windows expliqués simplement, avec le pilote en cause quand le rapport le donne |
| **Conseils** | Ce qui vaut le coup dans le BIOS et dans Windows, avec un guide pas à pas |
| **Opti Monor** | La version que tu as, ses nouveautés, la langue, une copie de tes réglages à garder pour un nouveau PC, un raccourci sur le bureau ou dans le menu Démarrer, « Signaler un problème », qui prépare le message à ta place, et « Retirer Opti Monor », qui remet tout comme avant |

Le bouton en forme de palette, en haut à droite, change l'apparence : thème sombre ou clair, dégradé, transparence, flou, fond d'écran.

![Le thème clair](.github/images/theme-clair.png)

![Avant de passer en mode Jeu, tu coches les applis, les tâches et les services à fermer](.github/images/mode-jeu.png)

![Le détail de ce qui va changer dans Windows, avant d'appliquer](.github/images/avant-apres.png)

![La confidentialité : ce que Windows et tes applis envoient](.github/images/confidentialite.png)

![Les profils](.github/images/profils.png)

![La souris : Hz et DPI](.github/images/souris.png)

**Quelle fréquence choisir pour la souris ?** Plus elle est haute, plus le processeur travaille. À 4000 ou 8000 Hz, un PC peu puissant peut perdre des FPS ou avoir des saccades quand la souris bouge. Il n'y a pas de réglage idéal pour tout le monde : essaie sur ton PC, dans tes jeux. L'onglet **FPS** permet de comparer avant et après. Si tu vois une baisse, descends à 2000 ou 1000 Hz.

![Les écrans : résolution et fréquence, essayées 15 secondes](.github/images/ecrans.png)

![Les services de Windows et de tes logiciels](.github/images/services.png)

![Les mises à jour : Opti Monor, le pilote et les logiciels du PC](.github/images/mises-a-jour.png)

![Les outils : ceux que tu as, puis ceux que tu peux installer](.github/images/outils.png)

![Les batteries](.github/images/batteries.png)

![La barre des tâches](.github/images/barre-des-taches.png)

<p align="center"><img src=".github/images/menu-icone.png" alt="Le clic droit sur l'icône d'Opti Monor, à côté de l'horloge"></p>

![Les FPS avant et après un réglage](.github/images/fps.png)

![Un écran bleu expliqué](.github/images/ecrans-bleus.png)

## Ce qui change sur ton PC

- **Mode Jeu :** l'application te montre d'abord les applis, les tâches et les services concernés, et tu coches ce qui se ferme. Une appli que tu gardes ouverte garde aussi ses services. Aucun service n'est désactivé : repasse en Bureautique, ou redémarre le PC, et tout revient.
- **Réglages Windows :** dans **Réglages** et **Confidentialité**, avant d'appliquer, l'application te montre les services, les tâches planifiées et les valeurs du registre qui vont changer, avec l'avant et l'après. Rien n'est fait sans ton accord, et chaque réglage peut être remis comme avant. Windows demande ton autorisation quand il faut être administrateur.
- **Écrans :** une nouvelle résolution ou fréquence s'essaie 15 secondes. Si tu ne la gardes pas, l'ancienne revient toute seule. Changer de résolution peut déplacer les icônes du bureau. Une résolution sur mesure est ajoutée par le pilote AMD, et tu peux l'enlever au même endroit.
- **Services :** en désactiver un peut empêcher un logiciel de marcher. L'application retient son démarrage d'origine, et « Remettre comme avant » le lui rend. Ceux dont Windows a besoin ne sont pas dans la liste.
- **Windows Update :** tu peux empêcher l'installation automatique, ou couper tout le service. Sans lui, plus de correctifs de sécurité ni de Microsoft Store : rallume-le de temps en temps. Windows le remet parfois tout seul.
- **Confidentialité :** Brave, Visual Studio Code et winget se coupent directement dans l'application. Pour les autres, elle t'indique où regarder.
- **Sécurité :** les interrupteurs de SmartScreen, des demandes d'autorisation (UAC) et de l'antivirus Microsoft Defender sont là, avec leurs risques. L'interrupteur de Defender coupe la protection en temps réel ; il reste grisé si Windows la protège (protection contre les falsifications) ou si un autre antivirus a pris le relais, et des boutons t'emmènent vers Sécurité Windows et vers l'exclusion d'un dossier. Les couper ne donne pas de FPS : mieux vaut les laisser activés.
- **Taille de la barre des tâches :** elle passe par TrayCompact, un petit programme fourni. Il se met en place la première fois que tu changes une taille, pas avant. Il charge un module dans l'Explorateur Windows, sans modifier de fichier de Windows, et la barre reprend sa taille quand tu l'enlèves.
- **Nettoyage :** les fichiers temporaires sont vraiment supprimés, ça ne s'annule pas. Ceux de moins de 12 heures sont gardés, et l'onglet dit d'avance combien de place ça libérerait.
- **Casque RIG 800 :** la lecture de sa batterie n'a pas encore été essayée sur un vrai casque. L'application te propose de l'essayer dans **Batteries**, et n'affiche le niveau que si tu confirmes qu'il est bon.
- **Spotify personnalisé :** Spicetify modifie les fichiers de l'interface de Spotify sur ton PC. Il n'est pas fait par Spotify, et une mise à jour de Spotify peut l'enlever ou demander quelques jours d'attente. Spotify se ferme pendant l'installation, et « Revenir au Spotify normal » remet les fichiers d'origine.
- **BIOS :** l'application n'y touche jamais, elle explique seulement quoi faire.

Si l'application ne s'ouvre plus alors que le mode Jeu est actif, double-clique sur **2 - RESTAURER.bat** ou redémarre le PC.

## Internet et vie privée

L'application n'a pas de compte et n'envoie rien sur toi. Une fois par jour, elle regarde sur les sites d'AMD ou de NVIDIA, de Revo Uninstaller, de GitHub et de winget s'il y a une nouvelle version. Spicetify et Marketplace sont aussi pris sur GitHub, et Spotify chez Spotify, seulement quand tu cliques sur « Installer ». Si le PC n'est pas encore connecté, elle garde ce qu'elle savait et réessaie quelques minutes plus tard. Tu peux couper cette recherche dans **Mises à jour**, avec « Rechercher à l'ouverture ».

Tes profils et tes réglages restent sur ton PC, dans le dossier `Application\Donnees`.

## Limites

- Elle est testée par Monorxc sur Windows 11, avec un processeur et une carte graphique AMD, et par d'autres personnes avec des cartes NVIDIA. Les cartes graphiques Intel, Windows 10 et les PC portables sont prévus, mais pas encore testés.
- La taille de la barre des tâches se règle seulement sur Windows 11.
- Elle a été écrite en français. La version anglaise traduit toute l'application, et les fenêtres ouvertes par les fichiers `.bat` ; seuls les noms de ces fichiers restent en français.
- Elle n'a pas d'installation : c'est un simple dossier, qu'un logiciel malveillant déjà présent sur ton PC pourrait modifier. Accepte la demande d'autorisation de Windows seulement quand tu viens de cliquer dans l'application.
- Elle est fournie telle quelle, sans garantie. Crée un point de restauration dans **Réglages** avant de changer beaucoup de choses.

Un souci ? Dans l'onglet **Opti Monor**, « Signaler un problème » prépare un message avec ta version, ton matériel et les dernières erreurs. Ton nom, celui du PC et tes dossiers en sont retirés. Tu le relis, tu effaces ce que tu veux, puis tu le colles dans une [Issue](https://github.com/Monorxc/Opti-Monor/issues) ou ailleurs : rien ne part tout seul.

## Mettre à jour ou désinstaller

- **Mettre à jour :** quand une version sort, un bouton apparaît en bas du menu. Un clic, et l'application se remplace et se rouvre. Le fichier reçu est comparé à l'empreinte donnée par GitHub, et tes profils sont gardés.
- **Tu as la toute première version ?** Elle s'appelle 1.0 ici, mais elle affiche 2.0. Elle n'a pas de bouton de mise à jour. Coupe les logos dans **Batteries**, ferme Opti Monor, puis extrais la nouvelle version par-dessus l'ancienne. Tes profils sont gardés. Si tu as modifié la liste du mode Jeu, `Config.psd1`, garde-en une copie avant.
- **Changer de PC, ou réinstaller Windows :** dans l'onglet **Opti Monor**, « Garder une copie » met tes profils, l'apparence et les réglages de Windows que tu as changés dans un fichier. « Retrouver une copie » les remet, en te laissant choisir. Ce fichier contient les noms de tes jeux et de tes applis : garde-le pour toi.
- **Désinstaller :** dans l'onglet **Opti Monor**, « Retirer Opti Monor » montre tout ce qui a été changé et le remet comme avant, avec une seule autorisation : réglages de Windows, services, appareils, programme en arrière-plan et taille de la barre. Tu peux garder ce que tu veux. Il te montre ensuite le dossier, que tu supprimes.

## Pour les développeurs

L'application est en PowerShell 5.1 et WPF. Ce qui doit aller vite est en C#, dans `Application\Lanceur` : l'ouverture, la lecture du registre et des profils, les briques de la fenêtre et les couleurs. `Fabriquer.ps1` les refait avec le compilateur déjà présent dans Windows. Les pilotes de batterie de Battery Hub sont en JavaScript et tournent dans le moteur de Windows : `Pilotes.cs` et le dossier `Pilotes`. TrayCompact est en C++, avec ses sources dans `Application\Lanceur\TrayCompact\source`. `Lecture.exe`, qui lit la carte graphique et les périphériques, et `Carte.exe`, qui change les réglages de la carte graphique, sont en Rust : leurs sources sont dans [`Rust/lecture`](https://github.com/Monorxc/Opti-Monor/tree/rust/Rust/lecture) et [`Rust/carte`](https://github.com/Monorxc/Opti-Monor/tree/rust/Rust/carte), sur la branche `rust`. Les tests sont dans `Application\Tests*.ps1`. Une version se publie toute seule quand son étiquette est envoyée : `.github/workflows/publier.yml`.

Le code est en français. La version anglaise est une table, `Application\Langues\en.tsv`, appliquée en mémoire à l'ouverture : une ligne par texte, le français à gauche, l'anglais à droite. `Tests-Langue.ps1` trouve les textes sans traduction.

## Contributeurs

1. [Monorxc](https://github.com/Monorxc) : l'idée, les choix, TrayCompact et les essais.
2. [Claude](https://claude.com/claude-code), l'IA d'Anthropic : le code.

Merci aux personnes qui la testent sur leur PC avec une carte NVIDIA.

## Crédits

Les batteries de nombreux appareils sont lues avec les pilotes de [Battery Hub](https://github.com/battery-hub/battery-hub) (licence MIT, dans `Application\Lanceur\Pilotes.js`). Opti Monor n'en garde que ce qui lit : ceux qui auraient changé un mode de l'appareil sont écartés.

Spotify personnalisé s'appuie sur [Spicetify](https://github.com/spicetify/cli) et [Marketplace](https://github.com/spicetify/marketplace), deux projets libres. Ils ne sont pas dans Opti Monor : ils sont pris sur leur page officielle quand tu les installes.

Les messages des casques HyperX sont décrits par [HyperX-Cloud-2-Battery-Monitor](https://github.com/auto94/HyperX-Cloud-2-Battery-Monitor) et [HyperHeadset](https://github.com/LennardKittner/HyperHeadset). Ceux du casque RIG 800 ressemblent à ceux de casques Razer, décrits par [razer-barracuda](https://github.com/leag/razer-barracuda), [barracuda-x-battery](https://github.com/nightdevx/barracuda-x-battery) et [HeadsetControl](https://github.com/Sapd/HeadsetControl). Les marques citées appartiennent à leurs propriétaires, et Opti Monor n'a aucun lien avec elles.
