@{
    # ============================================================================
    #  PROGRAMMES LANCÉS AVEC WINDOWS : noms clairs et avis
    #  Motif : cherché dans le nom de l'entrée et dans sa commande. Le premier qui correspond gagne.
    #  Avis  : Garder | Inutile. Absent = selon ton usage.
    #  Un programme absent d'ici est montré quand même, avec le nom que son fichier annonce.
    # ============================================================================
    Programmes = @(
        # ---- Windows, pilotes, périphériques ----
        @{ Motif = 'SecurityHealth'; Nom = 'Sécurité Windows'; Avis = 'Garder'; Texte = 'L''icône de l''antivirus de Windows.' }
        @{ Motif = 'Opti Monor Batteries|Application\\Lanceur\\Batteries\.exe'; Nom = 'Logos des batteries (Opti Monor)'; Avis = 'Garder'; Texte = 'Tes batteries dans la barre des tâches. Se règle dans l''onglet Batteries.' }
        @{ Motif = 'RtkAudUService|RAVCpl|RtkNGUI'; Nom = 'Pilote audio Realtek'; Avis = 'Garder'; Texte = 'Détecte ce que tu branches et garde tes réglages de son.' }
        @{ Motif = 'lghub'; Nom = 'Logitech G HUB'; Avis = 'Garder'; Texte = 'Applique tes réglages de souris. Opti Monor en a besoin pour changer sa fréquence.' }
        @{ Motif = 'iCUE|Razer|SteelSeries|Armoury|HyperX NGENUITY'; Avis = 'Garder'; Texte = 'Gère tes périphériques : boutons, lumières, profils.' }
        @{ Motif = '\\StartCN|cncmd|RadeonSoftware'; Nom = 'AMD Software'; Avis = 'Garder'; Texte = 'Remet tes réglages de carte graphique à chaque démarrage.' }
        @{ Motif = '\\StartDVR|RSServCmd'; Nom = 'Enregistrement AMD'; Texte = 'Sert à filmer tes parties. Inutile si tu n''enregistres pas.' }
        @{ Motif = 'AMDNoiseSuppression'; Nom = 'AMD Noise Suppression'; Texte = 'Enlève le bruit autour de ton micro. Inutile si tu ne t''en sers pas.' }
        @{ Motif = 'MSIAfterburner'; Nom = 'MSI Afterburner'; Texte = 'Remet ta courbe de ventilateurs et ton undervolt, et affiche les FPS. À garder si tu t''en sers.' }
        @{ Motif = 'RTSS'; Nom = 'RivaTuner'; Texte = 'Affiche les FPS en jeu et peut les limiter.' }
        @{ Motif = 'vgtray|Riot Vanguard'; Nom = 'Riot Vanguard (icône)'; Texte = 'Seulement l''icône de l''anti-triche. Coupée, VALORANT marche toujours.' }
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
        @{ Motif = 'Teams'; Nom = 'Microsoft Teams'; Texte = 'À garder si tu reçois des appels ou des messages de travail.' }
        @{ Motif = 'Skype|Zoom|WhatsApp|Telegram|Slack'; Texte = 'S''ouvre à chaque démarrage. Coupe-le si tu préfères l''ouvrir toi-même.' }
        @{ Motif = 'GoogleDriveFS'; Nom = 'Google Drive'; Texte = 'Synchronise tes fichiers. À garder si tu t''en sers tous les jours.' }
        @{ Motif = 'OneDrive'; Nom = 'OneDrive'; Texte = 'Synchronise tes fichiers. À garder si tu t''en sers.' }
        @{ Motif = 'Dropbox'; Nom = 'Dropbox'; Texte = 'Synchronise tes fichiers. À garder si tu t''en sers.' }
        @{ Motif = 'utweb|uTorrent|BitTorrent|qbittorrent'; Avis = 'Inutile'; Texte = 'Peut télécharger et partager pendant que tu joues.' }
        @{ Motif = 'NordVPN|ExpressVPN|ProtonVPN|Surfshark|CyberGhost'; Texte = 'À garder si tu veux être protégé dès le démarrage. En jeu, un VPN ajoute souvent du délai.' }
        @{ Motif = 'AnyDesk|TeamViewer|parsec|RustDesk'; Texte = 'Permet de contrôler ce PC à distance. À couper si tu ne t''en sers pas : c''est plus sûr.' }

        # ---- Mises à jour et préchargements ----
        @{ Motif = 'BraveSoftware'; Nom = 'Mises à jour de Brave'; Texte = 'Garde ton navigateur à jour. Brave le fait aussi quand il est ouvert.' }
        @{ Motif = 'MicrosoftEdgeAutoLaunch|msedge\.exe'; Nom = 'Préchargement d''Edge'; Avis = 'Inutile'; Texte = 'Garde Edge prêt en arrière-plan.' }
        @{ Motif = 'GoogleChromeAutoLaunch|chrome\.exe'; Nom = 'Préchargement de Chrome'; Avis = 'Inutile'; Texte = 'Garde Chrome prêt en arrière-plan.' }
        @{ Motif = 'jusched|SunJavaUpdate'; Nom = 'Mises à jour de Java'; Avis = 'Inutile'; Texte = 'Cherche seulement une nouvelle version de Java.' }
        @{ Motif = 'AdobeGCInvoker|Creative Cloud|AdobeAAM|Acrobat|AdobeCollab'; Avis = 'Inutile'; Texte = 'Les logiciels Adobe s''ouvrent très bien sans.' }
        @{ Motif = 'iTunesHelper'; Nom = 'iTunes'; Avis = 'Inutile'; Texte = 'Sert seulement à ouvrir iTunes quand tu branches un iPhone.' }

        # ---- Applis du Store dont le nom interne n'est pas clair ----
        @{ Motif = 'Microsoft\.WindowsTerminal'; Nom = 'Terminal Windows' }
        @{ Motif = 'Microsoft\.YourPhone'; Nom = 'Lien avec le téléphone' }
    )
}
