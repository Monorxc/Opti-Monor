@{
    # ============================================================================
    #  PROGRAMMES CONNUS DE L'ONGLET APPLIS
    #  Seuls ceux qui sont installés sont affichés.
    #
    #  Acceleration : le réglage d'accélération matérielle du programme lui-même.
    #  Overlay      : son affichage par-dessus les jeux.
    #  Confidentialite : l'envoi de données d'utilisation ou de plantage, dans l'onglet Confidentialité.
    #                 Creer = le fichier de réglages peut être créé s'il n'existe pas. EnPartie = valeurs qui n'en coupent qu'une partie.
    #  N'ajouter ici qu'un réglage vérifié. Sans Format, la ligne n'a pas d'interrupteur :
    #  Aide dit où le changer, Ouvrir ajoute un bouton.
    #
    #  Chemins : %LOCALAPPDATA%, %APPDATA%... {Steam} = dossier de Steam, {Firefox} = profil de Firefox,
    #            {Installe:Nom} = dossier déclaré par le programme à son installation.
    #  Fermer  : Session (comme à l'arrêt de Windows), Fenetre (comme un clic sur la croix) ou Arret (avec ArgumentArret).
    #  Forcer  : le fermer de force s'il ne répond pas. Seulement s'il n'y a jamais de travail à perdre.
    #  Overlay.Processus : le programme qui dessine l'overlay, quand il est à part (reconnu dans « En direct »).
    # ============================================================================
    Programmes = @(

        # ------------------------------------------------------------ Navigateurs ------
        @{
            Id = 'Brave'; Nom = 'Brave'; Processus = @('brave'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = $true
            Confidentialite = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Local State'; Cle = 'brave/p3a/enabled'; Detail = 'Statistiques d''utilisation anonymes (P3A). Le reste se coupe dans Brave : Paramètres > Confidentialité et sécurité > Collecte de données.' }
            Exe          = @('%LOCALAPPDATA%\BraveSoftware\Brave-Browser\Application\brave.exe', '%ProgramFiles%\BraveSoftware\Brave-Browser\Application\brave.exe')
            Avertir      = 'Tes onglets reviendront tout seuls.'
            Acceleration = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\BraveSoftware\Brave-Browser\User Data\Local State'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }
        @{
            Id = 'Chrome'; Nom = 'Google Chrome'; Processus = @('chrome'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = $true
            Confidentialite = @{ Aide = 'Dans Chrome : Paramètres > Google et vous > Synchronisation et services Google, « Aider à améliorer les fonctionnalités et les performances de Chrome ».' }
            Exe          = @('%ProgramFiles%\Google\Chrome\Application\chrome.exe', '%ProgramFiles(x86)%\Google\Chrome\Application\chrome.exe', '%LOCALAPPDATA%\Google\Chrome\Application\chrome.exe')
            Avertir      = 'Tes onglets reviendront tout seuls.'
            Acceleration = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\Google\Chrome\User Data\Local State'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }
        @{
            Id = 'Edge'; Nom = 'Microsoft Edge'; Processus = @('msedge'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = $true
            Exe          = @('%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe', '%ProgramFiles%\Microsoft\Edge\Application\msedge.exe')
            Avertir      = 'Tes onglets reviendront tout seuls.'
            Acceleration = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\Microsoft\Edge\User Data\Local State'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }
        @{
            Id = 'Firefox'; Nom = 'Firefox'; Processus = @('firefox'); Fermer = 'Session'; Forcer = $true
            Confidentialite = @{ Format = 'Ligne'; Fichier = '{Firefox}\prefs.js'; Avant = 'user_pref("datareporting.healthreport.uploadEnabled", '; Apres = ');'; Oui = 'true'; Non = 'false'; Detail = 'Données techniques et d''utilisation envoyées à Mozilla.' }
            Exe          = @('%ProgramFiles%\Mozilla Firefox\firefox.exe', '%ProgramFiles(x86)%\Mozilla Firefox\firefox.exe', '%LOCALAPPDATA%\Mozilla Firefox\firefox.exe')
            Avertir      = 'Si tes onglets ne reviennent pas : menu Historique, « Restaurer la session précédente ».'
            Acceleration = @{ Format = 'Ligne'; Fichier = '{Firefox}\prefs.js'; Avant = 'user_pref("layers.acceleration.disabled", '; Apres = ');'; Oui = 'false'; Non = 'true'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }
        @{
            Id = 'OperaGX'; Nom = 'Opera GX'; Processus = @('opera'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = $true
            Exe          = @('%LOCALAPPDATA%\Programs\Opera GX\opera.exe')
            Avertir      = 'Tes onglets reviendront tout seuls.'
            Acceleration = @{ Format = 'Json'; Fichier = '%APPDATA%\Opera Software\Opera GX Stable\Local State'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }
        @{
            Id = 'Opera'; Nom = 'Opera'; Processus = @('opera'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = $true
            Exe          = @('%LOCALAPPDATA%\Programs\Opera\opera.exe')
            Avertir      = 'Tes onglets reviendront tout seuls.'
            Acceleration = @{ Format = 'Json'; Fichier = '%APPDATA%\Opera Software\Opera Stable\Local State'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }
        @{
            Id = 'Vivaldi'; Nom = 'Vivaldi'; Processus = @('vivaldi'); Arguments = '--restore-last-session'; Fermer = 'Session'; Forcer = $true
            Exe          = @('%LOCALAPPDATA%\Vivaldi\Application\vivaldi.exe', '%ProgramFiles%\Vivaldi\Application\vivaldi.exe')
            Avertir      = 'Tes onglets reviendront tout seuls.'
            Acceleration = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\Vivaldi\User Data\Local State'; Cle = 'hardware_acceleration_mode/enabled'; Detail = 'Utile pour les vidéos en ligne : sans elle, le processeur fait tout le travail.' }
        }

        # ------------------------------------------------- Discussion, musique, outils ------
        @{
            Id = 'Discord'; Nom = 'Discord'; Processus = @('Discord'); Fermer = 'Session'; Forcer = $true
            Confidentialite = @{ Aide = 'Dans Discord : Paramètres utilisateur > Données et confidentialité, « Utiliser les données pour améliorer Discord ».'; Ouvrir = 'discord://'; Bouton = 'Ouvrir Discord' }
            Exe          = @('%LOCALAPPDATA%\Discord\Update.exe')
            Avertir      = 'Si tu es en vocal, tu seras déconnecté quelques secondes.'
            Acceleration = @{ Format = 'Json'; Fichier = '%APPDATA%\discord\settings.json'; Cle = 'enableHardwareAcceleration'; Detail = 'Peut être coupée sans gêne. Les partages d''écran demandent alors plus au processeur.' }
            Overlay      = @{ Aide = 'Discord n''autorise ce réglage que dans sa propre fenêtre.'; Ouvrir = 'discord://-/settings/overlay'; Bouton = 'Ouvrir dans Discord' }
        }
        @{
            Id = 'Spotify'; Nom = 'Spotify'; Processus = @('Spotify'); Fermer = 'Session'; Forcer = $true
            Exe          = @('%APPDATA%\Spotify\Spotify.exe')
            Presence     = @('%LOCALAPPDATA%\Packages\SpotifyAB.SpotifyMusic_zpdnekdrzrea0'); Motifs = @('*\WindowsApps\SpotifyAB.*')
            Avertir      = 'La musique va s''arrêter.'
            Acceleration = @{ Format = 'Ligne'; Fichier = @('%APPDATA%\Spotify\prefs', '%LOCALAPPDATA%\Packages\SpotifyAB.SpotifyMusic_zpdnekdrzrea0\LocalState\Spotify\prefs'); Avant = 'ui.hardware_acceleration='; Oui = 'true'; Non = 'false'; Detail = 'Peut être coupée sans gêne.' }
        }
        @{
            Id = 'Obs'; Nom = 'OBS Studio'; Processus = @('obs64', 'obs32'); Fermer = 'Fenetre'
            Exe          = @('%ProgramFiles%\obs-studio\bin\64bit\obs64.exe', '{Installe:OBS Studio}\bin\64bit\obs64.exe')
            Avertir      = 'Arrête d''abord ton enregistrement ou ton direct.'
            Acceleration = @{ Format = 'Ligne'; Fichier = '%APPDATA%\obs-studio\global.ini'; Section = 'General'; Avant = 'BrowserHWAccel='; Oui = 'true'; Non = 'false'; Detail = 'Concerne les pages web ajoutées dans tes scènes (alertes, chat), pas l''enregistrement.' }
        }
        @{
            Id = 'VSCode'; Nom = 'Visual Studio Code'; Processus = @('Code'); Fermer = 'Fenetre'
            Confidentialite = @{ Format = 'Json'; Fichier = '%APPDATA%\Code\User\settings.json'; Commentaires = $true; Creer = $true; SansFermer = $true; Cle = 'telemetry.telemetryLevel'; Oui = '"all"'; Non = '"off"'; EnPartie = @('"error"', '"crash"'); Detail = 'Utilisation, erreurs et plantages envoyés à Microsoft. Certaines extensions ont leur propre réglage.' }
            Exe          = @('%LOCALAPPDATA%\Programs\Microsoft VS Code\Code.exe', '%ProgramFiles%\Microsoft VS Code\Code.exe')
            Avertir      = 'Enregistre d''abord ton travail.'
            Acceleration = @{ Format = 'Json'; Fichier = '%USERPROFILE%\.vscode\argv.json'; Commentaires = $true; Cle = 'disable-hardware-acceleration'; Oui = 'false'; Non = 'true'; Detail = 'Concerne seulement l''affichage de l''éditeur.' }
        }
        @{
            Id = 'Claude'; Nom = 'Claude'; Processus = @('claude'); Motifs = @('*\WindowsApps\Claude_*', '*\AnthropicClaude\*')
            Confidentialite = @{ Aide = 'Dans Claude : Paramètres > Confidentialité, l''option qui permet d''utiliser tes conversations pour améliorer Claude.' }
            Presence     = @('%LOCALAPPDATA%\Packages\Claude_pzs8sxrjxfjjc', '%LOCALAPPDATA%\AnthropicClaude')
            Acceleration = @{ Aide = 'Se règle dans Claude lui-même, normalement dans son menu Aide (Help).' }
        }

        # --------------------------------------------------------- Lanceurs de jeux ------
        @{
            Id = 'Steam'; Nom = 'Steam'; Processus = @('steam', 'steamwebhelper'); Fermer = 'Arret'; ArgumentArret = '-shutdown'
            Exe          = @('{Steam}\steam.exe')
            JeuOuvert    = @{ Chemin = 'HKCU:\Software\Valve\Steam'; Nom = 'RunningAppID' }
            Acceleration = @{ Format = 'Registre'; Chemin = 'HKCU:\Software\Valve\Steam'; Cle = @('GPUAccelWebViewsV3', 'H264HWAccel'); Oui = 1; Non = 0; Detail = 'Concerne la bibliothèque, le magasin et leurs vidéos, pas les jeux.' }
            Overlay      = @{ Processus = @('gameoverlayui', 'gameoverlayui64'); Format = 'Vdf'; Fichier = '{Steam}\userdata\*\config\localconfig.vdf'; Cle = 'system/EnableGameOverlay'; Oui = '1'; Non = '0'; Detail = 'Maj + Tab en jeu : amis, captures, navigateur. Vaut pour tous les comptes Steam de ce PC.' }
        }
        @{
            Id = 'Epic'; Nom = 'Epic Games'; Processus = @('EpicGamesLauncher')
            Presence     = @('HKCU:\Software\Epic Games\EOS')
            Overlay      = @{ Processus = @('EOSOverlayRenderer-Win64-Shipping', 'EOSOverlayRenderer-Win32-Shipping'); Format = 'RegistreNom'; Chemin = 'HKCU:\Software\Epic Games\EOS'; Cle = 'OverlayPath'; SansFermer = $true; Detail = 'Maj + F3 en jeu (Fortnite, Rocket League...) : amis et invitations. Une mise à jour d''Epic peut le remettre.' }
        }
        @{
            Id = 'BattleNet'; Nom = 'Battle.net'; Processus = @('Battle.net'); Fermer = 'Session'
            Exe          = @('%ProgramFiles(x86)%\Battle.net\Battle.net.exe', '{Installe:Battle.net}\Battle.net.exe')
            Avertir      = 'Ferme d''abord tes jeux Blizzard.'
            Acceleration = @{ Format = 'Json'; Fichier = '%APPDATA%\Battle.net\Battle.net.config'; Cle = 'Client/HardwareAcceleration'; Oui = '"true"'; Non = '"false"'; Detail = 'Concerne la fenêtre de Battle.net, pas les jeux.' }
        }
        @{
            Id = 'Ubisoft'; Nom = 'Ubisoft Connect'; Processus = @('upc', 'UbisoftConnect', 'UplayWebCore'); Fermer = 'Session'
            Exe          = @('%ProgramFiles(x86)%\Ubisoft\Ubisoft Game Launcher\UbisoftConnect.exe', '{Installe:Uplay}\UbisoftConnect.exe')
            Avertir      = 'Ferme d''abord tes jeux Ubisoft.'
            Overlay      = @{ Format = 'Yaml'; Fichier = '%LOCALAPPDATA%\Ubisoft Game Launcher\settings.yaml'; Cle = 'overlay/enabled'; Oui = 'true'; Non = 'false'; Detail = 'Maj + F2 en jeu : amis et récompenses.' }
        }
        @{
            Id = 'Gog'; Nom = 'GOG Galaxy'; Processus = @('GalaxyClient', 'GalaxyClient Helper'); Fermer = 'Session'
            Exe          = @('%ProgramFiles(x86)%\GOG Galaxy\GalaxyClient.exe')
            Avertir      = 'Ferme d''abord tes jeux GOG.'
            Overlay      = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\GOG.com\Galaxy\Configuration\config.json'; Cle = 'featureOverlay'; Detail = 'Amis, discussion et succès en jeu.' }
        }
        @{
            Id = 'EA'; Nom = 'EA app'; Processus = @('EADesktop', 'EALauncher')
            Exe          = @('%ProgramFiles%\Electronic Arts\EA Desktop\EA Desktop\EALauncher.exe')
            Overlay      = @{ Aide = 'Se coupe dans les paramètres de l''EA app, partie Application.'; Ouvrir = '%ProgramFiles%\Electronic Arts\EA Desktop\EA Desktop\EALauncher.exe'; Bouton = 'Ouvrir EA app' }
        }
        @{
            Id = 'Playnite'; Nom = 'Playnite'; Processus = @('Playnite.DesktopApp', 'Playnite.FullscreenApp'); Fermer = 'Fenetre'
            Exe          = @('%LOCALAPPDATA%\Playnite\Playnite.DesktopApp.exe', '{Installe:Playnite_is1}\Playnite.DesktopApp.exe')
            Acceleration = @{ Format = 'Json'; Fichier = '%APPDATA%\Playnite\config.json'; Cle = 'DisableHwAcceleration'; Oui = 'false'; Non = 'true'; Detail = 'Concerne la fenêtre de Playnite, pas les jeux.' }
        }

        # ------------------------------------------- Carte graphique, Windows, FPS ------
        @{
            Id = 'Amd'; Nom = 'AMD Software'; Processus = @('RadeonSoftware', 'AMDRSServ', 'AMDRSSrcExt')
            Confidentialite = @{ Aide = 'Dans AMD Software : la roue dentée > Préférences, le programme « AMD User Experience ». Il ne marche que si tu l''as accepté à l''installation.'; Ouvrir = '%ProgramFiles%\AMD\CNext\CNext\RadeonSoftware.exe'; Bouton = 'Ouvrir AMD Software' }
            Exe          = @('%ProgramFiles%\AMD\CNext\CNext\RadeonSoftware.exe')
            Overlay      = @{ Processus = @('amdow'); Format = 'Registre'; Chemin = 'HKCU:\Software\AMD\DVR'; Cle = @('ShowRSOverlay'); Oui = 'true'; Non = 'false'; SansFermer = $true; Suite = 'AMD Software en tiendra compte après un redémarrage du PC.'; Detail = 'Alt + R en jeu : mesures et réglages AMD.' }
        }
        @{
            Id = 'Nvidia'; Nom = 'NVIDIA App'; Processus = @('NVIDIA App')
            Confidentialite = @{ Aide = 'Dans NVIDIA App : regarde les données d''utilisation et de plantage dans ses paramètres.'; Ouvrir = '%ProgramFiles%\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe'; Bouton = 'Ouvrir NVIDIA App' }
            Exe          = @('%ProgramFiles%\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe')
            Overlay      = @{ Processus = @('NVIDIA Overlay'); Aide = 'Alt + Z en jeu. Se coupe dans les paramètres de NVIDIA App.'; Ouvrir = '%ProgramFiles%\NVIDIA Corporation\NVIDIA App\CEF\NVIDIA App.exe'; Bouton = 'Ouvrir NVIDIA App' }
        }
        @{
            Id = 'GeForce'; Nom = 'GeForce Experience'; Processus = @('NVIDIA GeForce Experience')
            Exe          = @('%ProgramFiles%\NVIDIA Corporation\NVIDIA GeForce Experience\NVIDIA GeForce Experience.exe')
            Overlay      = @{ Processus = @('NVIDIA Share'); Aide = 'Alt + Z en jeu. Se coupe dans les paramètres de GeForce Experience.'; Ouvrir = '%ProgramFiles%\NVIDIA Corporation\NVIDIA GeForce Experience\NVIDIA GeForce Experience.exe'; Bouton = 'Ouvrir' }
        }
        @{
            Id = 'Xbox'; Nom = 'Xbox Game Bar'; Processus = @('GameBar', 'GameBarFTServer', 'GameBarPresenceWriter')
            Presence     = @('%LOCALAPPDATA%\Packages\Microsoft.XboxGamingOverlay_8wekyb3d8bbwe')
            Overlay      = @{ Format = 'Moteur'; Cle = 'XboxEnregistrement'; SansFermer = $true; Detail = 'Captures en arrière-plan. C''est « Enregistrement Xbox » de l''onglet Réglages. Win + G ouvre toujours la barre à la demande.' }
        }
        @{
            Id = 'RivaTuner'; Nom = 'RivaTuner (FPS à l''écran)'; Processus = @('RTSS', 'RTSSHooksLoader64')
            Exe          = @('%ProgramFiles(x86)%\RivaTuner Statistics Server\RTSS.exe')
            Overlay      = @{ Aide = 'Utilisé par MSI Afterburner. Se coupe dans RivaTuner : « Show On-Screen Display ».'; Ouvrir = '%ProgramFiles(x86)%\RivaTuner Statistics Server\RTSS.exe'; Bouton = 'Ouvrir RivaTuner' }
        }
        @{
            Id = 'Overwolf'; Nom = 'Overwolf'; Processus = @('Overwolf', 'OverwolfBrowser')
            Exe          = @('%ProgramFiles(x86)%\Overwolf\OverwolfLauncher.exe')
            Overlay      = @{ Aide = 'Chaque appli Overwolf a son propre overlay. Ferme Overwolf pour tous les couper.' }
        }

        # ------------------------------------- Seulement dans l'onglet Confidentialité ------
        @{
            Id = 'Winget'; Nom = 'winget (installation d''applis)'; Processus = @()
            Presence        = @('%LOCALAPPDATA%\Packages\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\LocalState')
            Confidentialite = @{ Format = 'Json'; Fichier = '%LOCALAPPDATA%\Packages\Microsoft.DesktopAppInstaller_8wekyb3d8bbwe\LocalState\settings.json'; Commentaires = $true; Creer = $true; SansFermer = $true; Cle = 'telemetry/disable'; Oui = 'false'; Non = 'true'; Detail = 'L''outil de Microsoft dont se sert l''onglet Outils. Coupé, il marche pareil.' }
        }
        @{
            Id = 'ChatGPT'; Nom = 'ChatGPT / Codex'; Processus = @()
            Presence        = @('%LOCALAPPDATA%\Packages\OpenAI.ChatGPT-Desktop_2p2nqsd0c76g0', '%LOCALAPPDATA%\Packages\OpenAI.Codex_2p2nqsd0c76g0')
            Confidentialite = @{ Aide = 'Dans ChatGPT : Paramètres > Gestion des données, « Améliorer le modèle pour tous ».' }
        }
        @{
            Id = 'GHub'; Nom = 'Logitech G HUB'; Processus = @()
            Presence        = @('%ProgramFiles%\LGHUB\lghub.exe')
            Confidentialite = @{ Aide = 'Dans les paramètres de G HUB : cherche le partage de données d''utilisation avec Logitech.'; Ouvrir = '%ProgramFiles%\LGHUB\lghub.exe'; Bouton = 'Ouvrir G HUB' }
        }
        @{
            Id = 'Office'; Nom = 'Word, Excel, PowerPoint'; Processus = @()
            Presence        = @('%ProgramFiles%\Microsoft Office\root\Office16', '%ProgramFiles(x86)%\Microsoft Office\root\Office16')
            Confidentialite = @{ Aide = 'Dans Word ou Excel : Fichier > Compte > Gérer les paramètres, les données de diagnostic facultatives.' }
        }
    )

    # ------------------------------------------------------------- Liste en direct ------
    # Noms plus clairs que celui du fichier. Chemin accepte * ; Processus sans .exe.
    Noms = @(
        @{ Nom = 'ChatGPT / Codex'; Chemin = '*\WindowsApps\OpenAI.*' }
        @{ Nom = 'Logitech G HUB'; Chemin = '*\LGHUB\*' }
        @{ Nom = 'NVIDIA'; Chemin = '*\NVIDIA Corporation\*' }
        @{ Nom = 'Google Drive'; Processus = @('GoogleDriveFS') }
        @{ Nom = 'Opti Monor'; Processus = @('Opti Monor') }
        @{ Nom = 'Opti Monor (logos de batterie)'; Chemin = '*\Application\Lanceur\Batteries.exe' }
    )
    # Les morceaux de Windows : toujours là, il n'y a rien à couper.
    Windows = @{
        dwm                     = 'Affichage de Windows (dwm)'
        csrss                   = 'Windows (csrss)'
        explorer                = 'Bureau et barre des tâches'
        ShellExperienceHost     = 'Notifications'
        StartMenuExperienceHost = 'Menu Démarrer'
        SearchHost              = 'Recherche Windows'
        TextInputHost           = 'Clavier tactile et emojis'
        ShellHost               = 'Réglages rapides'
        LockApp                 = 'Écran de verrouillage'
        SystemSettings          = 'Paramètres'
        Taskmgr                 = 'Gestionnaire des tâches'
        Widgets                 = 'Widgets'
        WidgetBoard             = 'Widgets'
    }
}
