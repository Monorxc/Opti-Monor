@{
    # ============================================================================
    #  ONGLET OUTILS : logiciels utiles, rangés par catégorie
    #  Motif     : son nom dans la liste des programmes installés (expression régulière)
    #  Fichier   : le nom de son programme. Sert à l'ouvrir et à trouver les versions sans installation.
    #              Absent = rien à trouver sur le PC, seulement une page à ouvrir.
    #  Winget    : ses noms chez winget ; le premier sert à installer. Absent = on passe par le site.
    #  Site      : page officielle
    #  Carte     : AMD | NVIDIA : montré seulement avec cette carte graphique
    #  SiPresent : $true = montré seulement s'il est sur le PC
    #  MajSeul   : $true = il se met à jour tout seul, rien à dire dans l'onglet Mises à jour
    #  Doublon   : à dire quand un autre outil fait la même chose. Avec = son Cle, ou 'Logos' pour ceux d'Opti Monor.
    # ============================================================================
    Categories = @(
        @{
            Nom    = 'Diagnostic'
            Outils = @(
                @{ Cle = 'HWiNFO'; Nom = 'HWiNFO'; Texte = 'Températures, fréquences et tensions en direct.'; Motif = '^HWiNFO'; Fichier = '^HWiNFO.*\.exe$'; Winget = @('REALiX.HWiNFO'); Site = 'https://www.hwinfo.com/download/' }
                @{ Cle = 'CrystalDiskInfo'; Nom = 'CrystalDiskInfo'; Texte = 'Santé et température de tes disques et SSD.'; Motif = '^CrystalDiskInfo'; Fichier = '^DiskInfo(32|64)[AKS]?\.exe$'; Winget = @('CrystalDewWorld.CrystalDiskInfo', 'CrystalDewWorld.CrystalDiskInfo.ShizukuEdition', 'CrystalDewWorld.CrystalDiskInfo.KureiKeiEdition', 'CrystalDewWorld.CrystalDiskInfo.AoiEdition'); Site = 'https://crystalmark.info/en/software/crystaldiskinfo/' }
                @{ Cle = 'WhoCrashed'; Nom = 'WhoCrashed'; Texte = 'Cherche le pilote responsable d''un écran bleu.'; Motif = '^WhoCrashed'; Fichier = '^WhoCrashed(Ex)?\.exe$'; Winget = @('Resplendence.WhoCrashed'); Site = 'https://www.resplendence.com/whocrashed' }
                @{ Cle = 'UserDiag'; Nom = 'UserDiag'; Texte = 'Bilan complet du PC en quelques minutes, en français.'; Motif = '^UserDiag'; Fichier = '^UserDiag.*\.exe$'; Site = 'https://userdiag.com/' }
                @{ Cle = 'LatencyMon'; Nom = 'LatencyMon'; Texte = 'Trouve le pilote qui cause des coupures de son ou des saccades.'; Motif = '^LatencyMon'; Fichier = '^LatMon\.exe$'; Winget = @('Resplendence.LatencyMon'); Site = 'https://www.resplendence.com/latencymon' }
                @{ Cle = 'DxvaChecker'; Nom = 'DXVA Checker'; Texte = 'Ce qui utilise la carte graphique. L''onglet Applis le montre aussi, vue « En direct ».'; Motif = '^DXVA Checker'; Fichier = '^DXVAChecker\.exe$'; Site = 'https://bluesky-soft.com/en/DXVAChecker.html'; SiPresent = $true }
            )
        }
        @{
            Nom    = 'Tests de stabilité'
            Outils = @(
                @{ Cle = 'Occt'; Nom = 'OCCT'; Texte = 'Met le processeur, la mémoire et la carte graphique à l''épreuve, et compte les erreurs.'; Motif = '^OCCT'; Fichier = '^OCCT.*\.exe$'; Winget = @('OCBase.OCCT.Personal'); Site = 'https://www.ocbase.com/download' }
                @{ Cle = 'CoreCycler'; Nom = 'CoreCycler'; Texte = 'Teste le processeur cœur par cœur. Le meilleur test après un undervolt.'; Site = 'https://github.com/sp00n/corecycler/releases' }
                @{ Cle = 'MemTest86'; Nom = 'MemTest86'; Texte = 'Teste la mémoire depuis une clé USB, avant que Windows démarre.'; Site = 'https://www.memtest86.com/download.htm' }
            )
        }
        @{
            Nom    = 'Nettoyage'
            Outils = @(
                @{ Cle = 'Revo'; Nom = 'Revo Uninstaller'; Texte = 'Désinstalle un logiciel et ce qu''il laisse derrière lui.'; Site = 'https://www.revouninstaller.com/revo-uninstaller-free-download/' }
                @{ Cle = 'Geek'; Nom = 'Geek Uninstaller'; Texte = 'Désinstalle un logiciel. Un seul petit fichier, rien à installer.'; Motif = '^Geek Uninstaller'; Fichier = '^geek(64)?( \(\d+\))?\.exe$'; Winget = @('GeekUninstaller.GeekUninstaller'); Site = 'https://geekuninstaller.com/download'; Doublon = @{ Avec = 'Revo'; Texte = 'Revo fait la même chose : un seul des deux suffit.' } }
                @{ Cle = 'DeviceCleanup'; Nom = 'Device Cleanup Tool'; Texte = 'Enlève la trace des appareils que tu ne branches plus.'; Fichier = '^DeviceCleanup(Cmd)?\.exe$'; Site = 'https://www.uwe-sieber.de/misc_tools_e.html' }
            )
        }
        @{
            Nom    = 'Réglages de Windows'
            Outils = @(
                @{ Cle = 'ShutUp10'; Nom = 'O&O ShutUp10++'; Texte = 'Coupe l''envoi de données de Windows, réglage par réglage.'; Motif = '^O&O ShutUp10'; Fichier = '^OOSU10.*\.exe$'; Winget = @('OO-Software.ShutUp10'); Site = 'https://www.oo-software.com/en/shutup10' }
                @{ Cle = 'Winaero'; Nom = 'Winaero Tweaker'; Texte = 'Menus, barre des tâches et apparence de Windows.'; Motif = '^Winaero Tweaker'; Fichier = '^WinaeroTweaker\.exe$'; Winget = @('winaero.tweaker'); Site = 'https://winaerotweaker.com/' }
                @{ Cle = 'Autoruns'; Nom = 'Autoruns'; Texte = 'Tout ce qui se lance avec Windows, même ce que les autres outils ne montrent pas. Pour utilisateurs avancés.'; Motif = '^Autoruns'; Fichier = '^autoruns(?!c(64)?a?\.exe$|64a\.exe$).*\.exe$'; Winget = @('Microsoft.Sysinternals.Autoruns'); Site = 'https://learn.microsoft.com/en-us/sysinternals/downloads/autoruns' }
            )
        }
        @{
            Nom    = 'Pilotes et carte graphique'
            Outils = @(
                @{ Cle = 'Afterburner'; Nom = 'MSI Afterburner'; Texte = 'Ventilateurs, undervolt et FPS en jeu, pour toutes les cartes.'; Motif = '^MSI Afterburner'; Fichier = '^MSIAfterburner\.exe$'; Winget = @('Guru3D.Afterburner'); Site = 'https://www.msi.com/Landing/afterburner/graphics-cards' }
                @{ Cle = 'Ddu'; Nom = 'Display Driver Uninstaller (DDU)'; Texte = 'Efface complètement un pilote graphique. Seulement si le pilote pose problème, en mode sans échec.'; Motif = '^Display Driver Uninstaller'; Fichier = '^Display Driver Uninstaller\.exe$'; Winget = @('Wagnardsoft.DisplayDriverUninstaller'); Site = 'https://www.wagnardsoft.com/display-driver-uninstaller-ddu' }
                @{ Cle = 'AmdCleanup'; Nom = 'AMD Cleanup Utility'; Texte = 'Efface les pilotes AMD.'; Fichier = '^amdcleanuputility.*\.exe$'; Site = 'https://www.amd.com/en/resources/support-articles/faqs/GPU-601.html'; Carte = 'AMD'; Doublon = @{ Avec = 'Ddu'; Texte = 'DDU fait la même chose, en plus complet : un seul des deux suffit.' } }
                @{ Cle = 'NvCleanstall'; Nom = 'NVCleanstall'; Texte = 'Installe le pilote NVIDIA sans les ajouts dont tu ne te sers pas.'; Motif = '^NVCleanstall'; Fichier = '^NVCleanstall.*\.exe$'; Winget = @('TechPowerUp.NVCleanstall'); Site = 'https://www.techpowerup.com/nvcleanstall/'; Carte = 'NVIDIA' }
            )
        }
        @{
            Nom    = 'Périphériques'
            Outils = @(
                @{ Cle = 'GHub'; Nom = 'Logitech G HUB'; Texte = 'Souris, claviers et casques Logitech. Opti Monor s''en sert pour changer la fréquence de la souris.'; Motif = '^Logitech G HUB'; Fichier = '^lghub\.exe$'; Winget = @('Logitech.GHUB'); Site = 'https://www.logitechg.com/en-us/software/ghub' }
                @{ Cle = 'Dsx'; Nom = 'DSX'; Texte = 'Manette PS5 sur PC : gâchettes, vibrations et batterie. Steam le met à jour tout seul.'; Motif = '^DSX$'; Fichier = '^DSX\.exe$'; MajSeul = $true; Site = 'https://store.steampowered.com/app/1812620/' }
                @{ Cle = 'Cloud2'; Nom = 'HyperX Cloud 2 Battery Monitor'; Texte = 'Batterie du casque dans la barre des tâches.'; Fichier = '^Cloud2BatteryMonitor.*\.exe$'; SiPresent = $true; Doublon = @{ Avec = 'Logos'; Texte = 'En double avec les logos d''Opti Monor.' } }
            )
        }
        @{
            Nom    = 'Musique'
            Outils = @(
                # Installé et mis à jour par SpicetifyAuto.ps1, pas par winget : voir Spotify.ps1. Winget : pour ne pas le montrer deux fois dans Mises à jour.
                @{ Cle = 'Spicetify'; Nom = 'Spotify personnalisé'; Texte = 'Des thèmes et des extensions dans Spotify, avec Spicetify et sa boutique Marketplace. Installe aussi Spotify s''il manque.'; Winget = @('Spicetify.Spicetify'); Site = 'https://spicetify.app/' }
            )
        }
        @{
            Nom    = 'Accès à distance'
            Outils = @(
                # Son éditeur l'a retiré de winget en mars 2026 : des antivirus le prenaient à tort pour un virus. Son site mène à ses fichiers officiels, sur GitHub.
                @{ Cle = 'RustDesk'; Nom = 'RustDesk'; Texte = 'Prendre la main sur un autre PC, pour dépanner quelqu''un. Gratuit. Sur la page, prends le fichier qui finit par x86_64.exe.'; Motif = '^RustDesk'; Fichier = '^rustdesk.*\.exe$'; Site = 'https://rustdesk.com/download' }
                @{ Cle = 'Parsec'; Nom = 'Parsec'; Texte = 'Jouer sur ton PC depuis un autre appareil, ou à plusieurs.'; Motif = '^Parsec'; Fichier = '^parsecd\.exe$'; Winget = @('Parsec.Parsec'); Site = 'https://parsec.app/downloads'; Doublon = @{ Avec = 'RustDesk'; Texte = 'Garde seulement celui que tu utilises : c''est plus sûr.' } }
            )
        }
    )

    # Boutons du bas : ce que Windows a déjà. Chemin = relatif au dossier Application, masqué si le fichier n'existe pas.
    Windows    = @(
        @{ Nom = 'Gestionnaire des tâches'; Description = 'Ce qui tourne et ce qui consomme'; Commande = 'taskmgr.exe' }
        @{ Nom = 'Gestionnaire de périphériques'; Description = 'Appareils et pilotes'; Commande = 'devmgmt.msc' }
        @{ Nom = 'Services'; Description = 'Console services.msc'; Commande = 'services.msc' }
        @{ Nom = 'Historique de fiabilité'; Description = 'Les plantages et les installations, jour par jour'; Commande = 'perfmon.exe'; Arguments = '/rel' }
        @{ Nom = 'Windows Update'; Description = 'Chercher les mises à jour'; Commande = 'ms-settings:windowsupdate' }
        @{ Nom = 'Son'; Description = 'Haut-parleurs, micros et fréquences'; Commande = 'mmsys.cpl' }
        @{ Nom = 'Informations système'; Description = 'Résumé du PC'; Commande = 'msinfo32.exe' }
        @{ Nom = 'MSI Utility'; Description = 'Mode d''interruption des périphériques'; Chemin = '..\..\NEW 2023 W11 OPTI\MSI_util_v3.exe' }
        @{ Nom = 'ServiWin'; Description = 'Liste détaillée des services'; Chemin = '..\..\Services (Ne Pas Toucher !)\Serviwin.exe' }
    )
}
