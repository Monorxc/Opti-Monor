@{
    # ============================================================================
    #  CONFIG DU MODE JEU
    #  Pour ne PLUS toucher à une ligne : mets un # devant.
    #  Pour ajouter quelque chose : copie une ligne du même bloc et change le nom.
    #  Teste ensuite avec "0 - SIMULATION.bat" (ne ferme rien).
    # ============================================================================


    # ---------------------------------------------------------------- APPLIS ------
    # Fermées en mode jeu, rouvertes à la restauration. L'application Opti Monor montre
    # celles qui sont ouvertes avant de passer en Jeu : tu choisis lesquelles fermer.
    # Processus = nom dans le Gestionnaire des tâches (onglet Détails), sans .exe
    # Garder = $true : laissée ouverte, sauf si tu choisis de la fermer dans l'application.
    # Note = ce que l'application affiche à côté du nom.
    # Services = ses services Windows, montrés dans l'onglet « Tâches » : ils se ferment ou restent avec elle.
    # Inutile quand Chemin contient déjà le dossier de leur programme (Claude, ChatGPT).
    # N'ajoute pas de logiciel où tu peux avoir un travail non enregistré
    # (DaVinci Resolve, LibreOffice, VS Code...) : une appli qui ne répond pas
    # à la demande de fermeture est fermée de force.
    # Tous les autres programmes ouverts sont montrés dans l'onglet « Tâches » de l'application :
    # ils restent ouverts, sauf ceux que tu coches. Pas besoin de les ajouter ici.
    Applis = @(
        # Brave rouvre tous ses onglets grâce à --restore-last-session
        @{ Nom = 'Brave';            Processus = @('brave');  Arguments = '--restore-last-session'; Note = 'Tes onglets reviennent.' }
        @{ Nom = 'Claude';           Processus = @('claude'); Chemin = @('*\WindowsApps\Claude_*', '*\Claude-Data\*'); Note = 'Ses tâches en cours s''arrêtent aussi.' }
        @{ Nom = 'ChatGPT / Codex';  Processus = @('ChatGPT', 'Codex'); Chemin = @('*\WindowsApps\OpenAI.*'); Note = 'Ses tâches en cours s''arrêtent aussi.' }
        @{ Nom = 'Google Drive';     Processus = @('GoogleDriveFS'); Arguments = '--startup_mode'; Note = 'Ses lecteurs disparaissent pendant le jeu.' }
        @{ Nom = 'uTorrent Web';     Processus = @('utweb') }
        @{ Nom = 'Wallpaper Engine'; Processus = @('wallpaper64', 'wallpaper32'); Services = @('Wallpaper Engine*') }
        @{ Nom = 'Mobile connecté';  Processus = @('PhoneExperienceHost') }
        # Vpn = $true : laissé ouvert tant que le VPN est connecté, sinon le jeu perdrait Internet.
        @{ Nom = 'NordVPN';          Processus = @('NordVPN', 'NordVPNApp'); Services = @('nord*'); Vpn = $true; Note = 'Ses services le suivent, dans « Tâches ».' }
        @{ Nom = 'Edge';             Processus = @('msedge'); Arguments = '--restore-last-session'; Note = 'Tes onglets reviennent.' }
        @{ Nom = 'Chrome';           Processus = @('chrome'); Arguments = '--restore-last-session'; Note = 'Tes onglets reviennent.' }
        @{ Nom = 'Opera';            Processus = @('opera');  Arguments = '--restore-last-session'; Note = 'Tes onglets reviennent.' }
        @{ Nom = 'Vivaldi';          Processus = @('vivaldi'); Arguments = '--restore-last-session'; Note = 'Tes onglets reviennent.' }

        # Souvent utiles en jeu, ou qui ne se rouvrent pas exactement pareil : gardées, sauf choix contraire.
        @{ Nom = 'Discord';          Processus = @('Discord'); Garder = $true }
        @{ Nom = 'Spotify';          Processus = @('Spotify'); Garder = $true }
        @{ Nom = 'Firefox';          Processus = @('firefox'); Garder = $true }
        @{ Nom = 'WhatsApp';         Processus = @('WhatsApp', 'WhatsApp.Root'); Garder = $true }
        @{ Nom = 'Telegram';         Processus = @('Telegram'); Garder = $true }
        @{ Nom = 'Teams';            Processus = @('ms-teams'); Garder = $true }
        @{ Nom = 'OneDrive';         Processus = @('OneDrive'); Arguments = '/background'; Garder = $true }

        # Inutiles en jeu. Relancer = $false : pas rouverts à la restauration, ils
        # reviennent tout seuls (mises à jour) ou à la prochaine ouverture de session.
        # Systeme = $true : tourne hors de ta session Windows.
        @{ Nom = 'Mise à jour de Brave';  Processus = @('BraveCrashHandler', 'BraveCrashHandler64', 'BraveUpdate', 'BraveUpdateCore'); Relancer = $false }
        @{ Nom = 'Mise à jour de Edge';   Processus = @('MicrosoftEdgeUpdate'); Relancer = $false; Systeme = $true }
        @{ Nom = 'Reprendre (téléphone)'; Processus = @('CrossDeviceResume'); Relancer = $false }
        # SearchHost (recherche du menu Démarrer) : inutile à fermer, Windows le rouvre aussitôt.
        # Serveur de développement : à relancer toi-même avec "npm run dev"
        @{ Nom = 'Node.js / esbuild';     Processus = @('node', 'esbuild'); Chemin = @('*\Program Files\nodejs\*', '*\node_modules\*'); Relancer = $false }
    )


    # ------------------------------------------------------ SERVICES WINDOWS ------
    # Seulement arrêtés, jamais désactivés. Ceux qui ne tournent pas sont ignorés.
    ServicesWindows = @(
        # Travail en arrière-plan (disque / processeur)
        'WSearch'            # Indexation de la recherche
        'SysMain'            # Superfetch
        'defragsvc'          # Optimisation des lecteurs
        'DPS'                # Stratégie de diagnostic
        'WdiServiceHost'     # Hôte de diagnostic
        'WdiSystemHost'      # Hôte de diagnostic système
        'PcaSvc'             # Assistant compatibilité des programmes
        'diagsvc'            # Exécution des diagnostics
        'WerSvc'             # Rapports d'erreurs
        'pla'                # Journaux de performance

        # Télémétrie
        'DiagTrack'
        'dmwappushservice'

        # Nouveautés de Windows 11
        'WSAIFabricSvc'      # Composants IA de Windows
        'whesvc'             # Intégrité de Windows et expériences optimisées
        'InventorySvc'       # Inventaire et compatibilité

        # Appareils connectés, notifications push, synchro
        'CDPSvc'
        'CDPUserSvc'
        'WpnService'
        'OneSyncSvc'
        'UserDataSvc'
        'UnistoreSvc'
        'PimIndexMaintenanceSvc'
        'MessagingService'
        'PhoneSvc'

        # Réseau local (aucun effet sur Internet ni sur le jeu en ligne)
        'LanmanServer'       # Partage de fichiers depuis ce PC
        'fdPHost'
        'FDResPub'
        'lltdsvc'
        'lmhosts'
        'NcdAutoSetup'
        'WMPNetworkSvc'
        'DusmSvc'            # Consommation de données

        # Impression, scanner
        'Spooler'
        'PrintNotify'
        'StiSvc'

        # Divers
        'lfsvc'              # Géolocalisation
        'MapsBroker'         # Cartes hors connexion
        'TrkWks'             # Suivi des raccourcis déplacés
        'ShellHWDetection'   # Exécution automatique USB
        'MSDTC'              # Transactions distribuées
        'W32Time'            # Synchronisation de l'heure
        'cbdhsvc'            # Historique du presse-papiers (copier-coller marche toujours)
        # 'RmSvc'            # Gestion radio : refuse souvent de s'arrêter (1,6 Mo)
        # 'BDESVC'           # BitLocker : à laisser si un de tes disques est chiffré
        'COMSysApp'          # Application système COM+
        'RetailDemo'
        'wisvc'              # Programme Insider
        'WalletService'
        'edgeupdate'
        'edgeupdatem'

        # Vieil anti-triche PunkBuster. Remets un # devant si un ancien jeu en ligne
        # t'expulse avec un message "PunkBuster".
        'PnkBstrA'
        'PnkBstrB'
    )

    # Mises à jour : ignorées si une installation est en cours.
    # Windows peut relancer ces services tout seul, le script te le dira.
    ServicesMiseAJour = @(
        'UsoSvc'
        'wuauserv'
        'BITS'
        'DoSvc'
        'InstallService'
    )


    # -------------------------------------------------- SERVICES NON MICROSOFT ------
    # Comme "Masquer les services Microsoft" dans msconfig : tous ceux qui tournent
    # sont arrêtés, SAUF ceux-ci (nom, nom affiché ou éditeur ; * = n'importe quoi).
    ServicesTiersAGarder = @(
        # Pilotes : carte graphique, son, réseau, pavé tactile
        'AMD*'
        'Advanced Micro Devices*'
        'NVIDIA*'
        'Intel*'
        'Realtek*'
        'Qualcomm*'
        'MediaTek*'
        'Killer*'
        'Rivet Networks*'
        'Synaptics*'
        'ELAN*'
        'Alps*'

        # Son : sans leur service, le casque ou ses effets peuvent se couper
        'Nahimic*'
        'A-Volute*'
        'DTS*'
        'Dolby*'
        'Waves*'
        'Creative Tech*'
        'Conexant*'
        'Cirrus*'
        'Sound Research*'
        'Focusrite*'
        'TC-Helicon*'

        # Souris, clavier, manettes, casques VR (G HUB se bloque au chargement sans son service)
        'LGHUB*'
        'Razer*'
        'Corsair*'
        'SteelSeries*'
        'Wacom*'
        'Guillemot*'
        'Oculus*'
        'Meta Platforms*'
        'Virtual Desktop*'
        'Nefarius*'
        'HidHide*'
        'ViGEm*'
        'GameInput*'

        # Marques de PC et de cartes mères : ventilateurs, touches spéciales, batterie
        'ASUS*'
        'Micro-Star*'
        'MSI*'
        'GIGABYTE*'
        'ASRock*'
        'Lenovo*'
        'Dell*'
        'Alienware*'
        'HP*'
        'Hewlett*'
        'Acer*'
        'Samsung*'
        'Huawei*'

        # Antivirus
        'Avast*'
        'AVG*'
        'Avira*'
        'Bitdefender*'
        'ESET*'
        'Kaspersky*'
        'AO Kaspersky*'
        'Norton*'
        'Gen Digital*'
        'Symantec*'
        'McAfee*'
        'Malwarebytes*'
        'Trend Micro*'
        'Sophos*'
        'F-Secure*'
        'WithSecure*'
        'Panda*'
        'G DATA*'
        'CrowdStrike*'
        'Sentinel*'
        'Webroot*'
        'Check Point*'
        'Comodo*'
        'Emsisoft*'

        # VPN : sans leur service, Internet peut se couper (NordVPN : gardé quand il est connecté)
        'Proton*'
        'ExpressVPN*'
        'ExprsVPN*'
        'Mullvad*'
        'WireGuard*'
        'OpenVPN*'
        'Surfshark*'
        'CyberGhost*'
        'Private Internet Access*'
        'PrivateInternetAccess*'
        'Windscribe*'
        'TunnelBear*'
        'Cloudflare*'
        'Tailscale*'
        'ZeroTier*'
        'LogMeIn*'
        'Famatech*'
        'Cisco*'
        'Fortinet*'
        'Palo Alto*'

        # Jeu à distance : la connexion se couperait
        'Parsec*'
        'Sunshine*'

        # Anti-triche
        'vgc'
        'BEService*'
        'EasyAntiCheat*'
        'EAAntiCheat*'
        'FACEIT*'
        'PnkBstr*'
        'COD.Broker*'
        'atvi*'
        'AntiCheatExpert*'
        'nProtect*'
        'ESEA*'

        # Lanceurs de jeux (voir aussi Lanceurs, juste en dessous)
        'Steam*'
        'battlenet*'
        'Epic*'
        'EABackground*'
        'Rockstar*'
        'Galaxy*'
        'Upc*'
        'Ubisoft*'
        'Riot*'
    )


    # ------------------------------------------------------- LANCEURS DE JEUX ------
    # Un profil Jeu de l'application peut choisir un seul lanceur : les services des
    # AUTRES lanceurs qui tournent sont alors arrêtés, et ceux de Demarrer sont lancés.
    # Le lanceur lui-même n'est pas ouvert. Sans choix, tous les lanceurs sont gardés.
    # Services  : les mêmes noms que dans ServicesTiersAGarder.
    # Pilote    : pilote sans lequel le service ne sert à rien (Vanguard, pour Valorant).
    # Profil    : profil créé d'office dans l'application.
    # Un lanceur tient sur deux lignes : pour l'ignorer, mets un # devant les deux.
    # Processus : la fenêtre du lanceur. L'application propose de la fermer en changeant de
    #             mode ; les .bat n'y touchent pas. Elle n'est pas rouverte ensuite.
    # Fenetre   : son nom, s'il est différent. Arret : ce qu'il faut lui dire pour qu'il se ferme.
    # EasyAntiCheat et BattlEye servent à plusieurs lanceurs : ils sont toujours gardés.
    Lanceurs = @(
        @{ Id = 'Epic';      Nom = 'Epic Games (Fortnite)'; Profil = 'Fortnite';   Services = @('Epic*')
           Fenetre = 'Epic Games Launcher'; Processus = @('EpicGamesLauncher', 'EpicWebHelper') }
        @{ Id = 'Steam';     Nom = 'Steam';                 Profil = 'Steam';      Services = @('Steam*'); Demarrer = @('Steam Client Service')
           Processus = @('steam', 'steamwebhelper'); Arret = '-shutdown' }
        @{ Id = 'Riot';      Nom = 'Riot Games (Valorant)'; Profil = 'Riot Games'; Services = @('Riot*', 'vgc'); Demarrer = @('vgc'); Pilote = 'vgk'
           Fenetre = 'Riot Client'; Processus = @('RiotClientServices', 'RiotClientUx', 'RiotClientUxRender', 'Riot Client') }
        @{ Id = 'BattleNet'; Nom = 'Battle.net';            Services = @('battlenet*', 'COD.Broker*', 'atvi*')
           Processus = @('Battle.net') }
        @{ Id = 'EA';        Nom = 'EA app';                Services = @('EABackground*', 'EAAntiCheat*')
           Processus = @('EADesktop', 'EALauncher', 'EACefSubProcess') }
        @{ Id = 'Ubisoft';   Nom = 'Ubisoft Connect';       Services = @('Upc*', 'Ubisoft*')
           Processus = @('upc', 'UbisoftConnect', 'UplayWebCore') }
        @{ Id = 'Rockstar';  Nom = 'Rockstar Games';        Services = @('Rockstar*')
           Fenetre = 'Rockstar Games Launcher'; Processus = @('Launcher', 'LauncherPatcher'); Chemin = @('*\Rockstar Games\Launcher\*') }
        @{ Id = 'GOG';       Nom = 'GOG Galaxy';            Services = @('Galaxy*')
           Processus = @('GalaxyClient', 'GalaxyClient Helper') }
    )
}
