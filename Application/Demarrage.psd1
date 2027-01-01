@{
    # ============================================================================
    #  PROGRAMMES LANCÉS AVEC WINDOWS : noms clairs et avis
    #  Motif : cherché dans le nom de l'entrée et dans sa commande. Le premier qui correspond gagne.
    #  Avis  : Garder | Inutile. Absent = selon ton usage.
    #  Un programme absent d'ici est montré quand même, avec le nom que son fichier annonce.
    #  Suite : ce qu'il faut savoir après l'avoir lancé à la main.
    #  Services : pareil pour les services des autres logiciels. Ceux de Windows ne sont pas montrés.
    # ============================================================================
    Programmes = @(
        # ---- Windows, pilotes, périphériques ----
        @{ Motif = 'SecurityHealth'; Nom = 'Sécurité Windows'; Avis = 'Garder'; Texte = 'L''icône de l''antivirus de Windows.' }
        @{ Motif = 'Opti Monor Batteries|Application\\Lanceur\\Batteries\.exe'; Nom = 'Batteries et jeux (Opti Monor)'; Avis = 'Garder'; Texte = 'Tes batteries dans la barre des tâches, et le profil de chaque jeu. Se règle dans les onglets Batteries et Profils.' }
        @{ Motif = 'TrayCompact'; Nom = 'TrayCompact (Opti Monor)'; Avis = 'Garder'; Texte = 'Tient ta barre des tâches à la taille choisie. Se règle dans l''onglet Barre des tâches.' }
        @{ Motif = 'RtkAudUService|RAVCpl|RtkNGUI'; Nom = 'Pilote audio Realtek'; Avis = 'Garder'; Texte = 'Détecte ce que tu branches et garde tes réglages de son.' }
        @{ Motif = 'lghub'; Nom = 'Logitech G HUB'; Avis = 'Garder'; Texte = 'Applique tes réglages de souris. Opti Monor en a besoin pour changer sa fréquence.' }
        @{ Motif = 'iCUE|Razer|SteelSeries|Armoury|HyperX NGENUITY'; Avis = 'Garder'; Texte = 'Gère tes périphériques : boutons, lumières, profils.' }
        @{ Motif = '\\StartCN|cncmd|RadeonSoftware'; Nom = 'AMD Software'; Avis = 'Garder'; Texte = 'Remet tes réglages de carte graphique à chaque démarrage.' }
        @{ Motif = '\\StartDVR|RSServCmd'; Nom = 'Enregistrement AMD'; Texte = 'Sert à filmer tes parties. Inutile si tu n''enregistres pas.' }
        @{ Motif = 'AMDNoiseSuppression'; Nom = 'AMD Noise Suppression'; Texte = 'Enlève le bruit autour de ton micro. Inutile si tu ne t''en sers pas.' }
        @{ Motif = 'MSIAfterburner'; Nom = 'MSI Afterburner'; Texte = 'Remet ta courbe de ventilateurs et ton undervolt, et affiche les FPS. À garder si tu t''en sers.' }
        @{ Motif = 'RTSS'; Nom = 'RivaTuner'; Texte = 'Affiche les FPS en jeu et peut les limiter.' }
        @{ Motif = 'vgtray|Riot Vanguard'; Nom = 'Riot Vanguard (icône)'; Texte = 'Seulement l''icône de l''anti-triche. Coupée, VALORANT marche toujours.'; Suite = 'Si VALORANT demande un redémarrage, redémarre le PC : le reste de l''anti-triche ne part qu''avec Windows.' }
        @{ Motif = 'WirelessBattery|BatteryHub|battery-hub'; Nom = 'BatteryHub'; Texte = 'Affiche tes batteries. En double si les logos d''Opti Monor sont affichés.' }
        @{ Motif = 'Cloud2BatteryMonitor'; Nom = 'HyperX Cloud 2 Battery Monitor'; Texte = 'Affiche la batterie du casque. En double si les logos d''Opti Monor sont affichés.' }
        @{ Motif = 'EarTrumpet'; Nom = 'EarTrumpet'; Texte = 'Règle le volume appli par appli.' }
        @{ Motif = 'wallpaper(32|64)'; Nom = 'Wallpaper Engine'; Texte = 'Fond d''écran animé. Se sert un peu de la carte graphique.' }

        # ---- Launchers : ils s'ouvrent tout seuls quand on lance un jeu ----
        @{ Motif = 'EpicGamesLauncher'; Nom = 'Epic Games'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = '\\steam\.exe'; Nom = 'Steam'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = 'RiotClient'; Nom = 'Riot Games'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = 'GalaxyClient'; Nom = 'GOG Galaxy'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = 'EADesktop|EALauncher|EABackground'; Nom = 'EA app'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = 'UbisoftConnect|\\upc\.exe'; Nom = 'Ubisoft Connect'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = 'Battle\.net'; Nom = 'Battle.net'; Avis = 'Inutile'; Texte = 'S''ouvre tout seul quand tu lances un jeu.' }
        @{ Motif = 'GamingApp|XboxPcApp'; Nom = 'Application Xbox'; Avis = 'Inutile'; Texte = 'S''ouvre toute seule quand tu lances un jeu.' }

        # ---- Discussion, musique, fichiers ----
        @{ Motif = 'SquirrelMachineInstalls\\Discord'; Nom = 'Installateur de Discord'; Avis = 'Inutile'; Texte = 'Vérifie seulement que Discord est installé. Discord marche sans.' }
        @{ Motif = 'Discord'; Nom = 'Discord'; Texte = 'S''ouvre à chaque démarrage. Coupe-le si tu préfères l''ouvrir toi-même.' }
        @{ Motif = 'Spotify'; Nom = 'Spotify'; Avis = 'Inutile'; Texte = 'S''ouvre à chaque démarrage, même quand tu n''écoutes rien.' }
        @{ Motif = 'Teams(?!peak)'; Nom = 'Microsoft Teams'; Texte = 'À garder si tu reçois des appels ou des messages de travail.' }
        @{ Motif = 'Skype|Zoom|WhatsApp|Telegram|Slack'; Texte = 'S''ouvre à chaque démarrage. Coupe-le si tu préfères l''ouvrir toi-même.' }
        @{ Motif = 'GoogleDriveFS'; Nom = 'Google Drive'; Texte = 'Synchronise tes fichiers. À garder si tu t''en sers tous les jours.' }
        @{ Motif = '^\\?OneDrive|\\OneDrive(?:Setup)?\.exe'; Nom = 'OneDrive'; Texte = 'Synchronise tes fichiers. À garder si tu t''en sers.' }
        @{ Motif = '^\\?Dropbox|\\Dropbox\.exe'; Nom = 'Dropbox'; Texte = 'Synchronise tes fichiers. À garder si tu t''en sers.' }
        @{ Motif = 'utweb|uTorrent|BitTorrent|qbittorrent'; Avis = 'Inutile'; Texte = 'Peut télécharger et partager pendant que tu joues.' }
        @{ Motif = 'NordVPN|ExpressVPN|ProtonVPN|Surfshark|CyberGhost'; Texte = 'À garder si tu veux être protégé dès le démarrage. En jeu, un VPN ajoute souvent du délai.' }
        @{ Motif = 'AnyDesk|TeamViewer|parsec|RustDesk'; Texte = 'Permet de contrôler ce PC à distance. À couper si tu ne t''en sers pas : c''est plus sûr.' }

        # ---- Mises à jour et préchargements ----
        @{ Motif = 'BraveSoftware'; Nom = 'Mises à jour de Brave'; Texte = 'Garde ton navigateur à jour. Brave le fait aussi quand il est ouvert.' }
        @{ Motif = 'MicrosoftEdgeAutoLaunch|msedge\.exe'; Nom = 'Préchargement d''Edge'; Avis = 'Inutile'; Texte = 'Garde Edge prêt en arrière-plan.' }
        @{ Motif = 'GoogleChromeAutoLaunch|chrome\.exe'; Nom = 'Préchargement de Chrome'; Avis = 'Inutile'; Texte = 'Garde Chrome prêt en arrière-plan.' }
        @{ Motif = 'MicrosoftEdgeUpdate'; Nom = 'Mises à jour d''Edge'; Texte = 'Garde Edge à jour, avec le moteur dont d''autres applis se servent.' }
        @{ Motif = 'GoogleUpdate'; Nom = 'Mises à jour de Google'; Texte = 'Garde Chrome et les autres logiciels de Google à jour.' }
        @{ Motif = 'AdobeARM|Acrobat Update'; Nom = 'Mises à jour d''Acrobat Reader'; Texte = 'Garde Acrobat Reader à jour. Utile si tu ouvres des PDF reçus par mail.' }
        @{ Motif = 'jusched|SunJavaUpdate'; Nom = 'Mises à jour de Java'; Avis = 'Inutile'; Texte = 'Cherche seulement une nouvelle version de Java.' }
        @{ Motif = 'AdobeGCInvoker|Creative Cloud|AdobeAAM|Acrobat|AdobeCollab'; Avis = 'Inutile'; Texte = 'Les logiciels Adobe s''ouvrent très bien sans.' }
        @{ Motif = 'iTunesHelper'; Nom = 'iTunes'; Avis = 'Inutile'; Texte = 'Sert seulement à ouvrir iTunes quand tu branches un iPhone.' }

        # ---- Applis du Store dont le nom interne n'est pas clair ----
        @{ Motif = 'Microsoft\.WindowsTerminal'; Nom = 'Terminal Windows' }
        @{ Motif = 'Microsoft\.YourPhone'; Nom = 'Lien avec le téléphone' }
        @{ Motif = 'iCloudCKKS'; Nom = 'iCloud (mots de passe)'; Texte = 'Synchronise tes mots de passe Apple avec ce PC.' }
        @{ Motif = 'iCloudDrive'; Nom = 'iCloud Drive'; Texte = 'Synchronise tes fichiers iCloud. À garder si tu t''en sers.' }
        @{ Motif = 'iCloudPhotoStreams'; Nom = 'iCloud (flux de photos)'; Texte = 'Reçoit les photos partagées sur iCloud.' }
        @{ Motif = 'iCloudPhotos'; Nom = 'iCloud Photos'; Texte = 'Synchronise tes photos iCloud. À garder si tu t''en sers.' }
        @{ Motif = 'iCloudHome'; Nom = 'iCloud'; Texte = 'L''application elle-même : son icône et ses réglages.' }
    )

    Services   = @(
        # ---- Carte graphique et processeur ----
        @{ Motif = 'AMD External Events'; Nom = 'Pilote graphique AMD'; Avis = 'Garder'; Texte = 'FreeSync, raccourcis clavier et changements d''écran.' }
        @{ Motif = 'AMD Crash Defender'; Nom = 'AMD Crash Defender'; Avis = 'Garder'; Texte = 'Rattrape certains plantages de la carte graphique.' }
        @{ Motif = 'amd3dvcache'; Nom = 'AMD 3D V-Cache'; Texte = 'Place les jeux sur les bons cœurs des Ryzen 7900X3D, 7950X3D, 9900X3D et 9950X3D. Ne sert pas aux autres processeurs.' }
        @{ Motif = 'AmdPpkgSvc|AmdAppCompatSvc|AMDRyzenMaster'; Avis = 'Garder'; Texte = 'Installé avec les pilotes de la carte mère AMD.' }
        @{ Motif = 'NVDisplay\.Container'; Nom = 'Pilote graphique NVIDIA'; Avis = 'Garder'; Texte = 'Sans lui, le panneau de configuration NVIDIA ne s''ouvre plus.' }
        @{ Motif = 'NvContainer'; Nom = 'NVIDIA App'; Texte = 'Overlay, enregistrement et mises à jour des pilotes NVIDIA.' }
        @{ Motif = 'NvTelemetry'; Nom = 'Statistiques de NVIDIA'; Avis = 'Inutile'; Texte = 'Envoie des informations d''utilisation à NVIDIA.' }
        @{ Motif = 'FvSvc|FrameView'; Nom = 'NVIDIA FrameView'; Texte = 'Compte les FPS pour les logiciels de NVIDIA.' }
        @{ Motif = 'igfxCUI|igccservice|IntelGraphics|Intel\(R\) (?:HD )?Graphics'; Nom = 'Pilote graphique Intel'; Avis = 'Garder'; Texte = 'Réglages de la puce graphique Intel.' }
        @{ Motif = '\bDSA(?:Update)?Service'; Nom = 'Assistant de pilotes Intel'; Texte = 'Cherche de nouveaux pilotes Intel. Tu peux aussi l''ouvrir toi-même de temps en temps.' }
        @{ Motif = 'SystemUsageReport|ESRV_SVC|USER_ESRV|Energy Server Service'; Nom = 'Statistiques d''Intel'; Avis = 'Inutile'; Texte = 'Envoie des informations d''utilisation à Intel.' }
        @{ Motif = 'esifsvc|ipfsvc|dptftcs|jhi_service|\bLMS\b|WMIRegistrationService|RstMw|iaStorAfs|Intel.*(?:Management|Thermal|Rapid Storage|Innovation Platform)'; Avis = 'Garder'; Texte = 'Pilote Intel : température, énergie, stockage ou gestion du PC.' }

        # ---- Son, réseau, pavé tactile ----
        @{ Motif = 'Realtek.*Audio|RtkAudio|RtkAudUService|Conexant|CxAudio|DtsApo|DolbyDAX|WavesSysSvc|MaxxAudio'; Avis = 'Garder'; Texte = 'Pilote du son : prises, micro et effets.' }
        @{ Motif = 'Nahimic|A-Volute|SonicStudio'; Texte = 'Effets de son des PC et cartes mères MSI, ASUS… Peut gêner l''affichage des FPS et certains jeux.' }
        @{ Motif = 'Killer|xTendUtility|KAPSService'; Nom = 'Réseau Killer'; Texte = 'Donne la priorité aux jeux sur le réseau. La connexion marche aussi sans.' }
        @{ Motif = 'Bluetooth|ibtsiva|RtkBt|qcbtsvc|QcomWlan|WlanSrv|ZeroConfigService|EvtEng|RegSrvc'; Avis = 'Garder'; Texte = 'Pilote Wi-Fi ou Bluetooth.' }
        @{ Motif = 'SynTPEnh|Synaptics|ETDService|Elan.*Service|AlpsAlpine'; Avis = 'Garder'; Texte = 'Pilote du pavé tactile.' }

        # ---- Souris, claviers, manettes, lumières ----
        @{ Motif = 'LGHUBUpdater'; Nom = 'Logitech G HUB'; Avis = 'Garder'; Texte = 'G HUB peut rester bloqué à l''ouverture sans lui. Opti Monor a besoin de G HUB pour changer la fréquence de ta souris.' }
        @{ Motif = 'logi_lamparray'; Nom = 'Lumières Logitech'; Texte = 'Laisse Windows gérer les lumières de tes appareils Logitech.' }
        @{ Motif = 'Razer|RzActionSvc|Corsair|iCUE|SteelSeries|HyperX|NGENUITY|Roccat|Wooting|Glorious'; Avis = 'Garder'; Texte = 'Gère tes appareils : boutons, lumières, profils.' }
        @{ Motif = 'Nefarius|ViGEm|HidHide|DSX|DS4Windows'; Avis = 'Garder'; Texte = 'Manettes virtuelles : utilisé par DSX et DS4Windows.' }
        @{ Motif = 'GameInput'; Nom = 'GameInput'; Avis = 'Garder'; Texte = 'Lit les manettes et les volants dans les jeux récents.' }
        @{ Motif = 'XboxService'; Nom = 'Manettes Xbox et GameInput'; Avis = 'Garder'; Texte = 'Service de Microsoft : garde les réglages de tes manettes, volants et claviers pour chaque jeu.' }
        @{ Motif = 'LightingService|AuraService|Mystic_Light|RGBFusion|LightKeeper|OpenRGB|SignalRgb|NZXT'; Texte = 'Gère les lumières du PC. Coupé, elles gardent leurs couleurs de base.' }

        # ---- Marques de PC et de cartes mères ----
        @{ Motif = 'Armoury|ASUS|asComSvc|ROG Live|AsusFanControl'; Texte = 'Logiciel ASUS : ventilateurs, lumières, mises à jour. Sur un portable ASUS, garde-le.' }
        @{ Motif = '\bMSI\b|MSI_|Micro-Star'; Texte = 'Logiciel MSI : ventilateurs, lumières, mises à jour. Sur un portable MSI, garde-le.' }
        @{ Motif = 'Gigabyte|EasyTune|\bGBT|AORUS'; Texte = 'Logiciel Gigabyte : ventilateurs, lumières, mises à jour.' }
        @{ Motif = 'ASRock|\bAsr[A-Z]'; Texte = 'Logiciel ASRock : ventilateurs, lumières, mises à jour.' }
        @{ Motif = 'SupportAssist|DellTechHub|DellClientManagement|Dell.*TechHub'; Nom = 'Assistance Dell'; Texte = 'Diagnostics et mises à jour de Dell. À garder si tu ne les fais pas toi-même.' }
        @{ Motif = 'HPAppHelper|HPDiags|HPNetworkCap|HPSysInfo|HpTouchpoint|HP.*Analytics'; Nom = 'Services HP'; Texte = 'Diagnostics et statistiques de HP.' }
        @{ Motif = 'Lenovo|ImController|LITSSVC'; Texte = 'Logiciel Lenovo : touches spéciales, batterie, mises à jour. À garder sur un portable Lenovo.' }
        @{ Motif = 'Acer|PredatorSense|NitroSense|QASvc'; Texte = 'Logiciel Acer : touches spéciales, ventilateurs. À garder sur un portable Acer.' }

        # ---- Jeux et anti-triche ----
        @{ Motif = 'GamingServices'; Nom = 'Jeux Xbox (Gaming Services)'; Avis = 'Garder'; Texte = 'Sans lui, les jeux Xbox et Game Pass ne s''installent plus et ne s''ouvrent plus.' }
        @{ Motif = 'CODBroker'; Nom = 'Call of Duty (COD Broker)'; Texte = 'Installé par un jeu Call of Duty.' }
        @{ Motif = 'PnkBstr'; Nom = 'PunkBuster'; Texte = 'Anti-triche des anciens Battlefield et Assassin''s Creed. Inutile si tu n''y joues plus.' }
        @{ Motif = 'FACEIT'; Nom = 'Anti-triche FACEIT'; Texte = 'Obligatoire pour jouer sur FACEIT.' }
        @{ Motif = '\bvgc\b|Vanguard'; Nom = 'Riot Vanguard'; Avis = 'Garder'; Texte = 'Anti-triche de VALORANT et League of Legends : ils refusent de se lancer sans lui.'; Suite = 'Si le jeu demande un redémarrage, redémarre le PC : son pilote ne part qu''avec Windows.' }
        @{ Motif = 'EasyAntiCheat|BEService|BattlEye|EAAntiCheat|Denuvo'; Avis = 'Garder'; Texte = 'Anti-triche : le jeu refuse de se lancer sans lui.' }
        @{ Motif = 'EpicOnlineServices|EpicGamesUpdater|Steam Client Service|EABackground|Origin (?:Client|Web)|UplayService|Upc(?:Elevation|Service)|Rockstar|Galaxy(?:Client|Comm)|battlenet'; Texte = 'Service d''un lanceur de jeux. Il s''ouvre avec lui quand il en a besoin.' }

        # ---- Mises à jour ----
        @{ Motif = 'GoogleUpdaterInternal'; Nom = 'Mises à jour de Google (interne)'; Texte = 'Met à jour l''outil qui met à jour Chrome et les logiciels Google.' }
        @{ Motif = 'GoogleUpdater|\bgupdate'; Nom = 'Mises à jour de Google'; Texte = 'Garde Chrome et les logiciels Google à jour. À garder si tu te sers de Chrome.' }
        @{ Motif = '\bedgeupdate'; Nom = 'Mises à jour d''Edge'; Texte = 'Garde Edge à jour, même si tu ne l''ouvres pas. D''autres applis s''en servent pour afficher des pages.' }
        @{ Motif = 'BraveElevation|BraveVpn|\bbrave[m]?\b'; Nom = 'Mises à jour de Brave'; Texte = 'Garde Brave à jour.' }
        @{ Motif = 'NordUpdat'; Nom = 'Mises à jour de NordVPN'; Texte = 'NordVPN te préviendra quand même quand tu l''ouvriras.' }
        @{ Motif = 'AdobeARM|AdobeUpdateService'; Nom = 'Mises à jour d''Adobe'; Texte = 'Garde Acrobat Reader à jour. Utile si tu ouvres des PDF reçus par mail.' }
        @{ Motif = '\bAG[SM]Service|Adobe Genuine'; Nom = 'Contrôle de licence Adobe'; Avis = 'Inutile'; Texte = 'Vérifie que tes logiciels Adobe sont originaux.' }

        # ---- Bureautique, téléphone, réseau ----
        @{ Motif = 'ClickToRun'; Nom = 'Microsoft Office'; Avis = 'Garder'; Texte = 'Word, Excel et les autres ont besoin de lui pour s''ouvrir et se mettre à jour.' }
        @{ Motif = 'Apple Mobile Device|Bonjour|iPod Service'; Texte = 'Sert à relier un iPhone ou un iPad. À garder si tu le branches à ce PC.' }
        @{ Motif = 'threatprotection|ThreatProtection'; Nom = 'NordVPN Protection Anti-menaces'; Texte = 'Bloque les pubs et les sites dangereux si tu l''as activée dans NordVPN.' }
        @{ Motif = 'nordvpn'; Nom = 'NordVPN'; Texte = 'NordVPN a besoin de lui pour se connecter. À garder si tu t''en sers souvent.' }
        @{ Motif = 'ExpressVPN|ProtonVPN|Surfshark|CyberGhost|Mullvad|OpenVPN|WireGuard|Tailscale|ZeroTier|Hamachi|Radmin'; Texte = 'Réseau privé (VPN). À garder si tu t''en sers souvent.' }
        @{ Motif = 'nlsvc|NetLimiter'; Nom = 'NetLimiter'; Texte = 'Surveille et limite le réseau de chaque logiciel. Coupé, tes limites ne s''appliquent plus.' }
        @{ Motif = 'AnyDesk|TeamViewer|Parsec|RustDesk|Splashtop|LogMeIn|chromoting|\bvnc|Sunshine'; Texte = 'Permet de contrôler ce PC à distance. À couper si tu ne t''en sers pas : c''est plus sûr.' }

        # ---- Autres ----
        @{ Motif = 'CoworkVM'; Nom = 'Claude'; Texte = 'Ouvre un espace à part quand Claude travaille sur tes fichiers.' }
        @{ Motif = 'CodexSandbox'; Nom = 'ChatGPT (Codex)'; Texte = 'Isole ce que ChatGPT lance sur ce PC.' }
        @{ Motif = 'wallpaper'; Nom = 'Wallpaper Engine'; Texte = 'Ouvre ton fond d''écran animé dès l''allumage du PC.' }
        @{ Motif = 'LibreOffice'; Nom = 'Mises à jour de LibreOffice'; Texte = 'Installe les nouvelles versions de LibreOffice. LibreOffice marche sans.' }
        @{ Motif = 'VSInstallerElevation'; Nom = 'Installation de Visual Studio'; Texte = 'Sert à installer et à mettre à jour Visual Studio. Il s''ouvre quand il en a besoin.' }
        @{ Motif = 'VSStandardCollector|StandardCollector\.Service'; Nom = 'Mesures de Visual Studio'; Texte = 'Sert à mesurer un programme que tu écris. Inutile si tu ne programmes pas.' }
        @{ Motif = 'docker|VMware|VMAuthd|VMnet|VMUSB|VirtualBox|VBoxSDS'; Texte = 'Machines virtuelles. S''ouvre aussi avec son logiciel.' }
        @{ Motif = 'MySQL|MariaDB|postgres|MSSQL|SQLWriter|SQLBrowser|MongoDB|Redis'; Texte = 'Base de données. À garder si un de tes logiciels s''en sert.' }
        @{ Motif = 'MBAM|Malwarebytes|McAfee|\bmfe|Norton|Symantec|avast|\bavg|bdservicehost|Bitdefender|VSSERV|ekrn|ESET|\bAVP|Kaspersky|Sophos|Avira|TrendMicro|Trend Micro|F-Secure|Panda'; Avis = 'Garder'; Texte = 'Ton antivirus. S''il ne te sert plus, désinstalle-le plutôt que de le couper.' }
    )
}
