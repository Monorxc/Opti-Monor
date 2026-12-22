<p align="center"><img src="Application/Lanceur/Logo.png" width="96" alt="Logo d'Opti Monor"></p>
<h1 align="center">Opti Monor</h1>
<p align="center">Passe ton PC Windows en mode Jeu ou en Bureautique en un clic, et reviens en arrière quand tu veux.</p>
<p align="center"><a href="https://github.com/Monorxc/Opti-Monor/releases/latest"><b>Télécharger Opti Monor</b></a></p>

![L'accueil d'Opti Monor](.github/images/accueil.png)

## Installer

1. Télécharge **Opti-Monor-2.0.zip** depuis la [dernière version](https://github.com/Monorxc/Opti-Monor/releases/latest).
2. Fais un clic droit sur le fichier ZIP, puis **Propriétés**. Coche **Débloquer** en bas, puis **OK**.
3. Fais un clic droit dessus, puis **Extraire tout**. Choisis un dossier à toi, comme Documents.
4. Dans le dossier extrait, ouvre **Opti Monor.exe**.

Il n'y a rien d'autre à installer. L'application est prévue pour Windows 10 et 11, en 64 bits.

**Si Windows affiche « Windows a protégé votre ordinateur » :** c'est parce que l'application n'est pas signée. Clique sur **Informations complémentaires**, puis **Exécuter quand même**, seulement si tu l'as téléchargée sur cette page. Si le Contrôle intelligent des applications de Windows 11 est activé, il bloque les applications non signées et Opti Monor ne s'ouvrira pas.

## Ce qu'elle fait

| Onglet | À quoi il sert |
|---|---|
| **Accueil** et **Profils** | Un profil par usage ou par jeu : souris, écrans, alimentation, réglages Windows, applis à fermer |
| **Souris** | Fréquence de 125 à 8000 Hz, pour les souris Logitech avec G HUB |
| **Écrans** | Fréquence et HDR de chaque écran |
| **Batteries** | Niveau des souris, casques et manettes, avec des logos dans la barre des tâches |
| **Alimentation** | Extinction de l'écran, mise en veille, mode d'alimentation |
| **Réglages** | Réglages Windows pour le jeu et la confidentialité, points de restauration |
| **Applis** | Accélération matérielle, overlays, programmes au démarrage |
| **Outils** | Logiciels utiles, à installer ou à mettre à jour |
| **Périphériques** | Périphériques audio et système à couper si tu ne t'en sers pas |
| **Matériel** | Mises à jour du pilote graphique et du BIOS, réglages AMD et NVIDIA |
| **Nettoyage** | Fichiers temporaires et périphériques débranchés |
| **Événements** | Plantages et erreurs de Windows, expliqués simplement |
| **Conseils** | Ce qui vaut le coup dans le BIOS et dans Windows, avec un guide pas à pas |

![Avant de passer en mode Jeu, tu choisis ce qui se ferme](.github/images/mode-jeu.png)

![Les profils](.github/images/profils.png)

![Les batteries](.github/images/batteries.png)

## Ce qui change sur ton PC

- **Mode Jeu :** l'application te montre d'abord ce qui va se fermer et les services mis en pause. Aucun service n'est désactivé : repasse en Bureautique, ou redémarre le PC, et tout revient.
- **Réglages Windows :** chacun peut être remis comme avant. Windows demande ton autorisation quand il faut être administrateur.
- **Nettoyage :** les fichiers temporaires sont vraiment supprimés, ça ne s'annule pas.
- **BIOS :** l'application n'y touche jamais, elle explique seulement quoi faire.

Si l'application ne s'ouvre plus alors que le mode Jeu est actif, double-clique sur **2 - RESTAURER.bat** ou redémarre le PC.

## Internet et vie privée

L'application n'a pas de compte et n'envoie rien sur toi. Une fois par jour, elle regarde sur les sites d'AMD ou de NVIDIA, de Revo Uninstaller, de GitHub et de winget s'il y a une nouvelle version. Tu peux couper cette recherche dans **Matériel**, avec « Rechercher à l'ouverture ».

Tes profils et tes réglages restent sur ton PC, dans le dossier `Application\Donnees`.

## Limites

- Elle n'a été essayée que sur un seul PC, avec Windows 11, un processeur et une carte graphique AMD. NVIDIA, Intel, Windows 10 et les PC portables sont prévus, mais pas encore testés.
- Elle est en français seulement.
- Elle est fournie telle quelle, sans garantie. Crée un point de restauration dans **Réglages** avant de changer beaucoup de choses.

Un souci ? Ouvre une [Issue](https://github.com/Monorxc/Opti-Monor/issues) et joins `Application\Donnees\erreurs.txt` s'il existe. Relis-le avant de l'envoyer : il peut contenir ton nom d'utilisateur Windows.

## Mettre à jour ou désinstaller

- **Mettre à jour :** coupe les logos dans **Batteries**, ferme Opti Monor, puis extrais la nouvelle version par-dessus l'ancienne. Tes profils sont gardés. Si tu as modifié la liste du mode Jeu, `Config.psd1`, garde-en une copie avant.
- **Désinstaller :** repasse en Bureautique, remets les réglages que tu veux annuler, coupe les logos dans **Batteries**, puis supprime le dossier.

## Pour les développeurs

L'application est en PowerShell 5.1 et WPF, avec quelques petits programmes en C# dans `Application\Lanceur`. `Fabriquer.ps1` les refait avec le compilateur déjà présent dans Windows. Les tests sont dans `Application\Tests*.ps1`.

## Crédits

Les messages des casques HyperX sont décrits par [HyperX-Cloud-2-Battery-Monitor](https://github.com/auto94/HyperX-Cloud-2-Battery-Monitor) et [HyperHeadset](https://github.com/LennardKittner/HyperHeadset). Les marques citées appartiennent à leurs propriétaires, et Opti Monor n'a aucun lien avec elles.
