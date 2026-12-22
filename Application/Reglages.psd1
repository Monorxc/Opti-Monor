@{
    # ============================================================================
    #  RÉGLAGES DE L'APPLICATION
    #  "Active"    = la fonction Windows marche normalement (état d'origine de Windows).
    #  "Desactive" = la fonction est coupée.
    #
    #  Conseil     : ce que fait le bouton "Conseillé pour jouer". Absent = selon ton usage.
    #  Registre    : Active = $null veut dire "supprimer la valeur" (Windows reprend son défaut).
    #                NettoyageSeul = $true : effacé à l'activation, jamais réécrit.
    #                Gene = valeur qui empêche la fonction de marcher.
    #  Services    : Active = type de démarrage normal. N'est utilisé que si le service est désactivé.
    #                GarderActif = $true : réparé à l'activation, jamais désactivé.
    #  HorsProfil  : $true = les profils Jeu et Bureautique n'y touchent pas.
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
            Nom      = 'Windows'
            Reglages = @(
                @{
                    Id               = 'MisesAJour'
                    Nom              = 'Mises à jour Windows automatiques'
                    Description      = 'Correctifs de sécurité et nouveautés. Le Mode Jeu les met déjà en pause pendant que tu joues.'
                    Conseil          = 'Active'
                    AlerteDesactiver = 'Windows ne recevra plus ses correctifs de sécurité tout seul. Pense à les chercher à la main de temps en temps.'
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
                    Id          = 'PilotesWindowsUpdate'
                    Nom         = 'Pilotes par Windows Update'
                    Description = 'Coupé, Windows ne remplace pas le pilote graphique que tu as installé toi-même.'
                    Conseil     = 'Desactive'
                    Registre    = @(
                        @{ Chemin = 'HKLM:\SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate'; Nom = 'ExcludeWUDriversInQualityUpdate'; Active = $null; Desactive = 1 }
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
            Nom      = 'Confidentialité'
            Reglages = @(
                @{
                    Id          = 'Telemetrie'
                    HorsProfil  = $true
                    Nom         = 'Télémétrie'
                    Description = 'Envoi de données d''utilisation à Microsoft.'
                    Conseil     = 'Desactive'
                    Services    = @(
                        @{ Nom = 'DiagTrack'; Active = 'Auto' }
                        @{ Nom = 'dmwappushservice'; Active = 'Manuel' }
                    )
                }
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
                    Nom         = 'Indexation de la recherche'
                    Description = 'Recherche rapide de fichiers. Le Mode Jeu la met déjà en pause.'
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
    )

}
