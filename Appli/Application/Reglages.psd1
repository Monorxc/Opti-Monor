@{
    # ============================================================================
    #  RÉGLAGES DE L'APPLICATION
    #  "Active"    = la fonction Windows marche normalement (état d'origine de Windows).
    #  "Desactive" = la fonction est coupée.
    #
    #  Conseil     : ce que fait le bouton "Conseillé pour jouer". Absent = selon ton usage. Adaptation.ps1 l'ajuste selon le PC.
    #  Registre    : Active = $null veut dire "supprimer la valeur" (Windows reprend son défaut).
    #                NettoyageSeul = $true : effacé à l'activation, jamais réécrit.
    #                Gene = valeur qui empêche la fonction de marcher.
    #  Services    : Active = type de démarrage normal. N'est utilisé que si le service est désactivé.
    #                GarderActif = $true : réparé à l'activation, jamais désactivé.
    #  HorsProfil  : $true = les profils Jeu et Bureautique n'y touchent pas.
    #  Lignes      : d'un groupe, des lignes sans interrupteur, placées en premier (Securite.ps1).
    #  Taches      : tâches planifiées (leur chemin). Celles qui n'existent pas sur ce PC sont ignorées.
    #  AbsentCoupe : dans Registre, une valeur absente veut dire « coupé » (d'habitude, c'est « activé »).
    #  Presence    : dossiers ou fichiers d'un programme ; sans aucun d'eux, le réglage n'a pas lieu d'être.
    #  Onglet      : pour un groupe entier, la page où il se montre. Sans rien : « Réglages ».
    #  CoupeSi     : une autre valeur de Windows qui coupe ce réglage. Raison = ce qu'on répond si on veut l'activer quand même.
    #  Avant le premier changement, l'état d'origine est noté dans Donnees\suivi.json.
    # ============================================================================

    Groupes = @(
        @{
            Nom      = 'Jeux'
            Reglages = @(
                @{
                    Id          = 'XboxEnregistrement'
                    Nom         = 'Enregistrement Xbox (Game DVR)'
                    Description = 'Capture de clips en arrière-plan pendant le jeu. À couper si tu ne t''en sers pas.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\System\GameConfigStore'; Nom = 'GameDVR_Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\GameDVR'; Nom = 'AppCaptureEnabled'; Active = 1; Desactive = 0 }
                    )
                }
                @{
                    Id               = 'XboxServices'
                    Nom              = 'Services Xbox'
                    Description      = 'Appli Xbox, Game Pass, sauvegardes en ligne et accessoires Xbox.'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Les jeux du Game Pass et l''appli Xbox ne pourront plus se connecter.'
                    Services         = @(
                        @{ Nom = 'XblAuthManager'; Active = 'Manuel' }
                        @{ Nom = 'XblGameSave'; Active = 'Manuel' }
                        @{ Nom = 'XboxNetApiSvc'; Active = 'Manuel' }
                        @{ Nom = 'XboxGipSvc'; Active = 'Manuel' }
                    )
                }
                @{
                    Id          = 'AccelerationSouris'
                    Nom         = 'Accélération de la souris'
                    Description = 'Coupée, le même geste donne toujours le même déplacement : mieux pour viser. C''est « Améliorer la précision du pointeur » dans Windows.'
                    Conseil     = 'Desactive'
                    Souris      = $true   # pris en compte tout de suite, sans fermer la session
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Control Panel\Mouse'; Nom = 'MouseSpeed'; Active = '1'; Desactive = '0' }
                        @{ Chemin = 'HKCU:\Control Panel\Mouse'; Nom = 'MouseThreshold1'; Active = '6'; Desactive = '0' }
                        @{ Chemin = 'HKCU:\Control Panel\Mouse'; Nom = 'MouseThreshold2'; Active = '10'; Desactive = '0' }
                    )
                }
                @{
                    Id          = 'ModeJeuWindows'
                    Nom         = 'Mode Jeu de Windows'
                    Description = 'Windows donne la priorité au jeu et retarde les mises à jour pendant la partie.'
                    Conseil     = 'Active'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\GameBar'; Nom = 'AutoGameModeEnabled'; Active = 1; Desactive = 0 }
                        # Ancien nom du même réglage, celui que modifiait xboxfix.bat
                        @{ Chemin = 'HKCU:\Software\Microsoft\GameBar'; Nom = 'AllowAutoGameMode'; Active = $null; NettoyageSeul = $true; Gene = 0 }
                    )
                }
            )
        }
        @{
            Nom      = 'Windows Update'
            Reglages = @(
                @{
                    Id               = 'MisesAJour'
                    HorsPartage      = $true   # un code reçu d'un ami ne doit pas pouvoir couper les correctifs de sécurité
                    Nom              = 'Windows Update automatique'
                    Description      = 'Coupé, Windows n''installe plus rien tout seul : tu lances la recherche toi-même, dans Paramètres > Windows Update. Le mode Jeu le met déjà en pause. Le rallumer remet aussi le service ci-dessous.'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Risque : sans ses correctifs de sécurité, une faille déjà connue des pirates reste ouverte sur ton PC. Lance la recherche à la main une fois par mois.'
                    # Serveur de mises à jour d'une vraie entreprise : on n'y touche pas.
                    Garde            = @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'WUServer'; Accepte = 'localserver|localdomain|localhost|127\.0\.0\.1|0\.0\.0\.0|^\s*$' }
                    Registre         = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'; Nom = 'NoAutoUpdate'; Active = $null; Desactive = 1 }
                        # Blocages laissés par d'autres outils (faux serveur de mises à jour)
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU'; Nom = 'UseWUServer'; Active = $null; NettoyageSeul = $true; Gene = 1 }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'WUServer'; Active = $null; NettoyageSeul = $true }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'WUStatusServer'; Active = $null; NettoyageSeul = $true }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'UpdateServiceUrlAlternate'; Active = $null; NettoyageSeul = $true }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'DoNotConnectToWindowsUpdateInternetLocations'; Active = $null; NettoyageSeul = $true; Gene = 1 }
                    )
                    Services         = @(
                        @{ Nom = 'wuauserv'; Active = 'Manuel'; GarderActif = $true }
                        @{ Nom = 'UsoSvc'; Active = 'AutoDiffere'; GarderActif = $true }
                        @{ Nom = 'BITS'; Active = 'Manuel'; GarderActif = $true }
                        @{ Nom = 'DoSvc'; Active = 'AutoDiffere'; GarderActif = $true }
                    )
                }
                @{
                    # À part : sans le service, même la recherche à la main et le Microsoft Store ne marchent plus. Les quatre services du
                    # réglage du dessus reviennent avec lui (Set-Reglage).
                    Id               = 'ServiceMaj'
                    HorsPartage      = $true
                    Nom              = 'Service Windows Update'
                    Description      = 'Coupé, le service est arrêté et désactivé : Windows ne cherche plus rien, même à la main. Windows le remet parfois tout seul : dans ce cas, tu le verras rallumé ici.'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Risque : plus aucun correctif de sécurité, même à la main, et le Microsoft Store ne peut plus installer ni mettre à jour ses applis. Rallume-le une fois par mois, le temps de faire les mises à jour.'
                    Services         = @(
                        @{ Nom = 'wuauserv'; Active = 'Manuel' }
                        @{ Nom = 'UsoSvc'; Active = 'AutoDiffere' }
                    )
                }
                @{
                    Id          = 'PilotesWindowsUpdate'
                    HorsPartage = $true
                    Nom         = 'Pilotes par Windows Update'
                    Description = 'Coupé, Windows ne remplace pas le pilote graphique que tu as installé toi-même.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'ExcludeWUDriversInQualityUpdate'; Active = $null; Desactive = 1 }
                    )
                }
            )
        }
        @{
            Nom      = 'Sécurité : couper a un risque, sans FPS en plus'
            Reglages = @(
                @{
                    # Pas de registre ni de service : Defender se coupe par Set-MpPreference (Moteur.ps1), et seulement si la protection contre les falsifications est coupée.
                    Id               = 'Defender'
                    Defender         = $true
                    HorsProfil       = $true
                    Guide            = 'Defender'
                    Nom              = 'Antivirus Microsoft Defender'
                    Description      = 'Analyse tes fichiers et tes téléchargements en temps réel. Le couper ne donne aucun FPS en plus : mieux vaut exclure ton dossier de jeux (bouton ci-dessous).'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Risque : plus rien n''analyse tes fichiers ni tes téléchargements en temps réel, et un virus récent passe sans alerte. Windows la remet souvent au redémarrage ; ne la coupe que le temps d''un besoin précis, puis rallume-la.'
                }
                @{
                    Id               = 'SmartScreen'
                    HorsProfil       = $true
                    Nom              = 'SmartScreen'
                    Description      = 'Vérifie les programmes téléchargés avant leur premier lancement. C''est lui qui affiche « Windows a protégé votre ordinateur ».'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Risque : un programme piégé que tu as téléchargé s''ouvrira sans aucun avertissement. Defender continue de l''analyser, mais un virus récent peut lui échapper. Garde-le si tu installes des mods, des cracks ou des outils peu connus.'
                    CoupeSi          = @{ Chemin = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer'; Nom = 'SmartScreenEnabled'; Valeur = 'Off'; Raison = 'il est coupé dans Sécurité Windows, à « Contrôle des applications et du navigateur » : rallume-le là-bas' }
                    Registre         = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'; Nom = 'EnableSmartScreen'; Active = $null; Desactive = 0 }
                    )
                }
                @{
                    Id               = 'Uac'
                    HorsProfil       = $true
                    Nom              = 'Demandes d''autorisation (UAC)'
                    Description      = 'La fenêtre « Voulez-vous autoriser cette application… ». Coupées, les programmes deviennent administrateur sans te demander. Opti Monor aussi.'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Risque : n''importe quel programme, même piégé, pourra modifier tout Windows sans que tu voies rien passer. Cette fenêtre est souvent la dernière chose qui t''avertit. C''est comme le curseur « Ne jamais m''avertir » de Windows.'
                    CoupeSi          = @{ Chemin = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'; Nom = 'EnableLUA'; Valeur = 0; Raison = 'l''UAC est coupé en entier sur ce PC (EnableLUA) : rallume-le avec « Modifier les paramètres de contrôle de compte d''utilisateur », dans Windows' }
                    # Le même réglage que le curseur de Windows. EnableLUA n'est jamais touché : sans lui, les applis du Store ne s'ouvrent plus.
                    Registre         = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System'; Nom = 'ConsentPromptBehaviorAdmin'; Active = 5; Desactive = 0 }
                    )
                }
            )
        }
        @{
            Nom      = 'Windows'
            Reglages = @(
                @{
                    Id               = 'RapportsPlantage'
                    HorsProfil       = $true
                    Nom              = 'Rapports d''écran bleu'
                    Description      = 'Windows garde un petit fichier à chaque écran bleu. L''onglet Événements s''en sert pour trouver le pilote en cause.'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Au prochain écran bleu, impossible de savoir d''où il vient.'
                    Redemarrage      = $true
                    # 3 : les petits rapports. Un PC réglé sur 7 (automatique) ou 2 en garde aussi : il compte comme activé.
                    Registre         = @(
                        @{ Chemin = 'HKLM:\SYSTEM\CurrentControlSet\Control\CrashControl'; Nom = 'CrashDumpEnabled'; Active = 3; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'DemarrageRapide'
                    HorsProfil  = $true
                    Nom         = 'Démarrage rapide'
                    Description = 'Coupé, « Arrêter » éteint vraiment Windows, ce qui évite des bugs de pilotes. Le PC démarre quelques secondes moins vite.'
                    CoupeSi     = @{ Chemin = 'HKLM:\SYSTEM\CurrentControlSet\Control\Power'; Nom = 'HibernateEnabled'; Valeur = 0; Raison = 'l''hibernation est coupée sur ce PC, et le démarrage rapide en a besoin' }
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Power'; Nom = 'HiberbootEnabled'; Active = 1; Desactive = 0 }
                    )
                }
                @{
                    Id               = 'Virtualisation'
                    Nom              = 'Virtualisation (Hyper-V)'
                    Description      = 'Pour Hyper-V, WSL2, Docker et Windows Sandbox. VirtualBox et VMware marchent sans.'
                    Detection        = 'Hyperviseur'
                    Redemarrage      = $true
                    SurDemande       = $true   # pas concerné par le bouton "Tout réactiver"
                    AlerteActiver    = 'Windows va installer ses composants de virtualisation. Ça peut prendre quelques minutes et demande un redémarrage.'
                    AlerteDesactiver = 'WSL2, Docker, Sandbox et Hyper-V ne démarreront plus. L''« intégrité de la mémoire » de Windows, si elle est active, sera coupée aussi.'
                    Demarrage        = @(
                        @{ Nom = 'hypervisorlaunchtype'; Active = 'Auto'; Desactive = 'Off' }
                    )
                    # Installés à l'activation, laissés en place à la désactivation.
                    # Hyper-V-All n'existe pas sur Windows Famille : ignoré dans ce cas.
                    Fonctions        = @('VirtualMachinePlatform', 'HypervisorPlatform', 'Microsoft-Hyper-V-All')
                    Services         = @(
                        @{ Nom = 'HvHost'; Active = 'Manuel'; GarderActif = $true }
                    )
                }
            )
        }
        @{
            Nom      = 'Diagnostics envoyés à Microsoft'
            Onglet   = 'OngletConfidentialite'
            Reglages = @(
                @{
                    Id          = 'Telemetrie'
                    HorsProfil  = $true
                    Nom         = 'Télémétrie'
                    Description = 'Les deux services qui envoient tes données d''utilisation à Microsoft.'
                    Conseil     = 'Desactive'
                    Services    = @(
                        @{ Nom = 'DiagTrack'; Active = 'Auto' }
                        @{ Nom = 'dmwappushservice'; Active = 'Manuel' }
                    )
                }
                @{
                    Id          = 'NiveauDiagnostic'
                    HorsProfil  = $true
                    Nom         = 'Données de diagnostic facultatives'
                    Description = 'Coupé, Windows n''envoie plus que son minimum. Les Paramètres diront « géré par votre organisation » : c''est ce réglage.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; Nom = 'AllowTelemetry'; Active = $null; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'TachesCollecte'
                    HorsProfil  = $true
                    Nom         = 'Collecte en arrière-plan'
                    Description = 'Tâches planifiées qui relèvent tes programmes et ton utilisation. Windows s''en sert aussi pour préparer ses grandes mises à jour.'
                    Conseil     = 'Desactive'
                    Taches      = @(
                        '\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser'
                        '\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser Exp'
                        '\Microsoft\Windows\Application Experience\ProgramDataUpdater'
                        '\Microsoft\Windows\Autochk\Proxy'
                        '\Microsoft\Windows\Customer Experience Improvement Program\Consolidator'
                        '\Microsoft\Windows\Customer Experience Improvement Program\UsbCeip'
                        '\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector'
                        '\Microsoft\Windows\Flighting\FeatureConfig\UsageDataReporting'
                        '\Microsoft\Windows\Flighting\FeatureConfig\BootstrapUsageDataReporting'
                        '\Microsoft\Windows\Sustainability\SustainabilityTelemetry'
                    )
                }
                @{
                    Id               = 'RapportsErreurs'
                    HorsProfil       = $true
                    Nom              = 'Rapports d''erreurs'
                    Description      = 'Quand un programme plante, Windows envoie un rapport à Microsoft.'
                    AlerteDesactiver = 'Windows ne notera plus le détail des plantages : l''onglet Événements aura moins d''informations pour t''aider.'
                    Registre         = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Microsoft\Windows\Windows Error Reporting'; Nom = 'Disabled'; Active = $null; Desactive = 1 }
                    )
                    Services         = @(
                        @{ Nom = 'WerSvc'; Active = 'Manuel' }
                    )
                    Taches           = @(
                        '\Microsoft\Windows\Windows Error Reporting\QueueReporting'
                    )
                }
                @{
                    Id          = 'DemandesAvis'
                    HorsProfil  = $true
                    Nom         = 'Demandes de commentaires'
                    Description = 'Les fenêtres « Donnez-nous votre avis » de Windows, et les tâches qui les préparent.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\Siuf\Rules'; Nom = 'NumberOfSIUFInPeriod'; Active = $null; Desactive = 0 }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\DataCollection'; Nom = 'DoNotShowFeedbackNotifications'; Active = $null; Desactive = 1 }
                    )
                    Taches      = @(
                        '\Microsoft\Windows\Feedback\Siuf\DmClient'
                        '\Microsoft\Windows\Feedback\Siuf\DmClientOnScenarioDownload'
                    )
                }
                @{
                    Id          = 'DiagnosticsApplis'
                    HorsProfil  = $true
                    Nom         = 'Diagnostics lus par les applis'
                    Description = 'Laisse les applis du Store voir quels autres programmes sont ouverts, et ce qu''ils utilisent.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\appDiagnostics'; Nom = 'Value'; Active = 'Allow'; Desactive = 'Deny' }
                    )
                }
            )
        }
        @{
            Nom      = 'Ce que Windows retient de toi'
            Onglet   = 'OngletConfidentialite'
            Reglages = @(
                @{
                    Id          = 'SaisieEcriture'
                    HorsProfil  = $true
                    Nom         = 'Ce que tu tapes et écris'
                    Description = 'Windows garde des mots, des contacts et des exemples d''écriture pour améliorer ses suggestions.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\InputPersonalization'; Nom = 'RestrictImplicitTextCollection'; Active = 0; Desactive = 1 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\InputPersonalization'; Nom = 'RestrictImplicitInkCollection'; Active = 0; Desactive = 1 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\InputPersonalization\TrainedDataStore'; Nom = 'HarvestContacts'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Personalization\Settings'; Nom = 'AcceptedPrivacyPolicy'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Input\TIPC'; Nom = 'Enabled'; Active = 1; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'VoixEnLigne'
                    HorsProfil  = $true
                    Nom         = 'Reconnaissance vocale en ligne'
                    Description = 'Envoie ta voix à Microsoft quand tu dictes (Windows + H). Coupé, cette dictée ne marche plus.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\Speech_OneCore\Settings\OnlineSpeechPrivacy'; Nom = 'HasAccepted'; Active = 1; Desactive = 0; AbsentCoupe = $true }
                    )
                }
                @{
                    Id          = 'HistoriqueActivite'
                    HorsProfil  = $true
                    Nom         = 'Historique d''activité'
                    Description = 'Les applis, les fichiers et les sites que tu ouvres, notés par Windows.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'; Nom = 'EnableActivityFeed'; Active = $null; Desactive = 0 }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'; Nom = 'PublishUserActivities'; Active = $null; Desactive = 0 }
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\System'; Nom = 'UploadUserActivities'; Active = $null; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'SuiviApplis'
                    HorsProfil  = $true
                    Nom         = 'Applis que tu ouvres le plus'
                    Description = 'Retenues sur ton PC pour les proposer dans Démarrer. Coupé, Exécuter (Windows + R) oublie aussi tes dernières commandes.'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; Nom = 'Start_TrackProgs'; Active = 1; Desactive = 0 }
                    )
                }
            )
        }
        @{
            Nom      = 'Publicité et suggestions'
            Onglet   = 'OngletConfidentialite'
            Reglages = @(
                @{
                    Id          = 'Publicite'
                    HorsProfil  = $true
                    Nom         = 'Publicité ciblée'
                    Description = 'Un identifiant qui suit ce que tu fais dans les applis, pour choisir les pubs et les conseils affichés.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo'; Nom = 'Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Privacy'; Nom = 'TailoredExperiencesWithDiagnosticDataEnabled'; Active = 1; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'Suggestions'
                    HorsProfil  = $true
                    Nom         = 'Suggestions de Windows'
                    Description = 'Applis proposées dans Démarrer et parfois installées toutes seules, astuces, offres dans les Paramètres et l''Explorateur.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SilentInstalledAppsEnabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SystemPaneSuggestionsEnabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SubscribedContent-338388Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SubscribedContent-338389Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SubscribedContent-338393Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SubscribedContent-353694Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager'; Nom = 'SubscribedContent-353696Enabled'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; Nom = 'Start_IrisRecommendations'; Active = 1; Desactive = 0 }
                        @{ Chemin = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'; Nom = 'ShowSyncProviderNotifications'; Active = 1; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'RechercheWeb'
                    HorsProfil  = $true
                    Nom         = 'Internet dans la recherche de Démarrer'
                    Description = 'Coupé, Démarrer cherche seulement dans ton PC : c''est plus rapide, et rien n''est envoyé à Bing.'
                    Redemarrage = $true
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Software\Policies\Microsoft\Windows\Explorer'; Nom = 'DisableSearchBoxSuggestions'; Active = $null; Desactive = 1 }
                    )
                }
                @{
                    Id          = 'LangueSites'
                    HorsProfil  = $true
                    Nom         = 'Ta langue donnée aux sites'
                    Description = 'Les sites lisent la liste de tes langues dans Windows. Coupé, certains peuvent s''ouvrir en anglais.'
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Control Panel\International\User Profile'; Nom = 'HttpAcceptLanguageOptOut'; Active = $null; Desactive = 1 }
                    )
                }
            )
        }
        @{
            Nom      = 'Programmes de Microsoft'
            Onglet   = 'OngletConfidentialite'
            Reglages = @(
                @{
                    Id          = 'DiagnosticEdge'
                    HorsProfil  = $true
                    Nom         = 'Diagnostics de Microsoft Edge'
                    Description = 'Coupé, Edge affichera « géré par votre organisation » : c''est ce réglage. À prendre en compte à sa prochaine ouverture.'
                    Presence    = @('%ProgramFiles(x86)%\Microsoft\Edge\Application\msedge.exe', '%ProgramFiles%\Microsoft\Edge\Application\msedge.exe')
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge'; Nom = 'DiagnosticData'; Active = $null; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'DiagnosticVisualStudio'
                    HorsProfil  = $true
                    Nom         = 'Diagnostics de Visual Studio'
                    Description = 'Le « programme d''amélioration de l''expérience » de Visual Studio, pour toutes ses versions.'
                    Conseil     = 'Desactive'
                    Presence    = @('%ProgramFiles%\Microsoft Visual Studio', '%ProgramFiles(x86)%\Microsoft Visual Studio\2019', '%ProgramFiles(x86)%\Microsoft Visual Studio\2017')
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\VisualStudio\SQM'; Nom = 'OptIn'; Active = $null; Desactive = 0 }
                    )
                }
                @{
                    Id          = 'DiagnosticDotNet'
                    HorsProfil  = $true
                    Nom         = 'Télémétrie de .NET'
                    Description = 'Envoyée par la commande « dotnet », pour ceux qui programment.'
                    Conseil     = 'Desactive'
                    Redemarrage = $true
                    Presence    = @('%ProgramFiles%\dotnet\sdk')
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Environment'; Nom = 'DOTNET_CLI_TELEMETRY_OPTOUT'; Active = $null; Desactive = '1' }
                    )
                }
                @{
                    Id          = 'DiagnosticPowerShell'
                    HorsProfil  = $true
                    Nom         = 'Télémétrie de PowerShell 7'
                    Description = 'Envoyée à chaque ouverture de PowerShell 7. Celui de Windows n''est pas concerné.'
                    Conseil     = 'Desactive'
                    Redemarrage = $true
                    Presence    = @('%ProgramFiles%\PowerShell\7\pwsh.exe')
                    Registre    = @(
                        @{ Chemin = 'HKCU:\Environment'; Nom = 'POWERSHELL_TELEMETRY_OPTOUT'; Active = $null; Desactive = '1' }
                    )
                }
            )
        }
        @{
            Nom      = 'Bureautique et appareils'
            Reglages = @(
                @{
                    Id          = 'Impression'
                    Nom         = 'Impression'
                    Description = 'Imprimantes et impression en PDF.'
                    Services    = @(
                        @{ Nom = 'Spooler'; Active = 'Auto' }
                        @{ Nom = 'PrintNotify'; Active = 'Manuel' }
                        @{ Nom = 'PrintWorkflowUserSvc'; Active = 'Manuel' }
                    )
                }
                @{
                    Id               = 'Bluetooth'
                    Nom              = 'Bluetooth'
                    Description      = 'Casques, manettes, claviers et souris sans fil en Bluetooth.'
                    AlerteDesactiver = 'Tout ce qui est connecté en Bluetooth s''arrête, y compris un clavier ou une souris.'
                    Services         = @(
                        @{ Nom = 'bthserv'; Active = 'Manuel'; Demarrer = $true }
                        @{ Nom = 'BTAGService'; Active = 'Manuel' }
                        @{ Nom = 'BluetoothUserService'; Active = 'Manuel' }
                        @{ Nom = 'BthAvctpSvc'; Active = 'Manuel'; GarderActif = $true }
                    )
                }
                @{
                    Id               = 'WiFi'
                    Nom              = 'Wi-Fi'
                    Description      = 'Inutile si le PC est branché en Ethernet.'
                    AlerteDesactiver = 'Si ce PC est connecté en Wi-Fi, Internet sera coupé.'
                    Services         = @(
                        @{ Nom = 'WlanSvc'; Active = 'Auto' }
                    )
                }
                @{
                    Id               = 'PartageReseau'
                    HorsPartage      = $true
                    # PC d'une entreprise : l'ouverture de session passe par ce service.
                    Garde            = @{ Chemin = 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters'; Nom = 'Domain'; Accepte = '^\s*$' }
                    Nom              = 'Partage réseau'
                    Description      = 'Accès à un NAS ou aux dossiers partagés d''un autre PC.'
                    AlerteDesactiver = 'Les lecteurs réseau et le NAS ne seront plus accessibles.'
                    Services         = @(
                        @{ Nom = 'LanmanWorkstation'; Active = 'Auto' }
                        @{ Nom = 'lmhosts'; Active = 'Manuel' }
                        @{ Nom = 'fdPHost'; Active = 'Manuel' }
                        @{ Nom = 'FDResPub'; Active = 'Manuel' }
                        @{ Nom = 'LanmanServer'; Active = 'Auto'; GarderActif = $true }
                    )
                }
                @{
                    Id          = 'BureauDistance'
                    HorsPartage = $true   # ni ouvrir ton PC à un autre
                    Nom         = 'Bureau à distance'
                    Description = 'Pour contrôler ce PC depuis un autre. À couper si tu ne t''en sers pas.'
                    Conseil     = 'Desactive'
                    Services    = @(
                        @{ Nom = 'TermService'; Active = 'Manuel' }
                        @{ Nom = 'UmRdpService'; Active = 'Manuel' }
                        @{ Nom = 'SessionEnv'; Active = 'Manuel' }
                    )
                }
                @{
                    Id          = 'Recherche'
                    Nom         = 'Windows Search (indexation)'
                    Description = 'Coupé, le service est arrêté et désactivé : chercher un fichier marche encore, mais plus lentement. Le mode Jeu le met déjà en pause.'
                    Conseil     = 'Active'
                    Services    = @(
                        @{ Nom = 'WSearch'; Active = 'AutoDiffere' }
                    )
                }
                @{
                    Id          = 'SysMain'
                    Nom         = 'Préchargement des applis (SysMain)'
                    Description = 'Ouvre plus vite les applis habituelles. Peu d''effet avec un SSD.'
                    Services    = @(
                        @{ Nom = 'SysMain'; Active = 'Auto' }
                    )
                }
            )
        }
        @{
            Nom      = 'Avancé : à tester, gain non garanti'
            Reglages = @(
                @{
                    Id          = 'MPO'
                    Nom         = 'Superposition d''affichage (MPO)'
                    Description = 'À couper seulement en cas de scintillement ou d''écran noir bref. Fait la même chose que MPOGPUFIX.'
                    Redemarrage = $true
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Microsoft\Windows\Dwm'; Nom = 'OverlayTestMode'; Active = $null; Desactive = 5 }
                    )
                }
                @{
                    Id          = 'TickDynamique'
                    Nom         = 'Minuterie dynamique (dynamic tick)'
                    Description = 'Réglage de débogage. Compare tes FPS avant et après, et réactive-le si tu ne vois rien.'
                    Redemarrage = $true
                    Demarrage   = @(
                        @{ Nom = 'disabledynamictick'; Active = $null; Desactive = 'Yes' }
                    )
                }
            )
        }
        @{
            Nom      = 'Dans le BIOS'
            Lignes   = @('Iommu', 'Boost')
            Reglages = @()
        }
    )

}
