# Les messages connus de l'Observateur d'événements de Windows, traduits. Lu par Evenements.ps1.
#   Source   nom du journal qui écrit le message (plusieurs possibles), Id : ses numéros (sans Id : tous)
#   Gravite  Grave (à regarder), Surveiller, ou Normal (bruit habituel de Windows)
#   Nom      titre de la ligne ; {0} = le programme ou le service concerné
#   Sujet    où trouver ce programme dans le message : sa position, et Motif s'il faut en extraire une partie
#   Texte    ce que ça veut dire. Faire : quoi essayer. Souvent : devient « à surveiller » seulement à partir de ce nombre de fois
# Le premier qui correspond est gardé. Un message inconnu est classé d'après le niveau que Windows lui donne.
@{
    Evenements = @(
        # ---- Le PC s'arrête ou se fige ----
        @{ Source = 'Microsoft-Windows-Kernel-Power'; Id = 41; Gravite = 'Grave'; Nom = 'Arrêt brutal du PC'
            Texte = 'Le PC a redémarré sans s''être éteint normalement : écran bleu, blocage complet, bouton maintenu ou coupure de courant.'
            Faire = 'Regarde si ça arrive toujours au même moment (en jeu, en veille). Si oui, contrôle les températures, puis remets le BIOS et l''overclocking par défaut pour voir si ça s''arrête.' }
        @{ Source = 'EventLog'; Id = 6008; Gravite = 'Grave'; Nom = 'Arrêt non prévu'; AvecArret = $true
            Texte = 'L''autre trace d''un arrêt brutal : Windows note l''heure à laquelle le PC s''est arrêté.' }
        @{ Source = 'Microsoft-Windows-WER-SystemErrorReporting'; Id = 1001; Gravite = 'Grave'; Nom = 'Écran bleu'
            Texte = 'Windows s''est arrêté pour protéger le PC. Le code du message dit pourquoi.'
            Faire = 'Mets à jour les pilotes (carte graphique, carte mère, réseau). Si les codes changent à chaque fois, pense plutôt à la mémoire : teste sans EXPO ou XMP.' }
        @{ Source = 'BugCheck'; Id = 1001; Gravite = 'Grave'; Nom = 'Écran bleu'; Texte = 'Windows s''est arrêté pour protéger le PC. Le code du message dit pourquoi.' }
        @{ Source = 'volmgr'; Id = 161; Gravite = 'Surveiller'; Nom = 'Rapport d''écran bleu perdu'; Texte = 'Après un plantage, Windows n''a pas pu enregistrer son rapport : la cause restera inconnue.' }
        @{ Source = 'volmgr'; Id = 162; Gravite = 'Normal'; Nom = 'Rapport d''écran bleu enregistré'; Texte = 'Windows a gardé un rapport après un plantage. WhoCrashed sait le lire.' }
        @{ Source = 'Microsoft-Windows-WHEA-Logger'; Id = 17; Gravite = 'Surveiller'; Nom = 'Erreur PCI Express corrigée'
            Texte = 'Un échange avec la carte graphique, un disque NVMe ou une autre carte a dû être refait. Rien n''a planté.'
            Faire = 'Si le compteur monte vite : remets bien la carte dans son emplacement, évite les câbles « riser » et mets à jour le BIOS.' }
        @{ Source = 'Microsoft-Windows-WHEA-Logger'; Gravite = 'Grave'; Nom = 'Erreur du processeur ou de la mémoire'
            Texte = 'Le matériel a signalé une erreur de calcul. C''est le signe classique d''un undervolt, d''un overclocking ou d''un EXPO trop poussé.'
            Faire = 'Remonte un peu le Curve Optimizer, ou reviens aux réglages d''origine du BIOS, puis regarde si l''erreur revient.' }
        @{ Source = 'Microsoft-Windows-MemoryDiagnostics-Results'; Id = 1102, 1202; Gravite = 'Grave'; Nom = 'Le test de la mémoire a trouvé des erreurs'
            Texte = 'Le Diagnostic de mémoire Windows a trouvé des erreurs dans la RAM.'
            Faire = 'Coupe EXPO ou XMP dans le BIOS et refais le test. S''il y a encore des erreurs, teste les barrettes une par une.' }
        @{ Source = 'Microsoft-Windows-Resource-Exhaustion-Detector'; Gravite = 'Surveiller'; Nom = 'Mémoire presque pleine'
            Texte = 'Windows a manqué de mémoire et a dû prévenir. Une appli en prenait beaucoup trop.'; Faire = 'Laisse le fichier d''échange géré par Windows et regarde quelle appli grossit dans le Gestionnaire des tâches.' }

        # ---- Carte graphique ----
        @{ Source = 'Display'; Id = 4101; Gravite = 'Grave'; Nom = 'Le pilote graphique a redémarré'
            Texte = 'La carte graphique n''a pas répondu à temps, Windows l''a relancée. En jeu, ça donne un écran noir ou un plantage.'
            Faire = 'Retire l''undervolt ou l''overclocking de la carte, puis réinstalle le pilote si ça continue.' }
        @{ Source = 'nvlddmkm'; Gravite = 'Grave'; Nom = 'Erreur du pilote NVIDIA'
            Texte = 'Le pilote de la carte graphique a signalé une erreur.'; Faire = 'Retire l''overclocking de la carte, puis fais une installation propre du pilote.' }
        @{ Source = 'amdwddmg', 'amdkmdag', 'amdkmdap', 'atikmdag'; Gravite = 'Grave'; Nom = 'Erreur du pilote AMD'
            Texte = 'Le pilote de la carte graphique a signalé une erreur.'; Faire = 'Retire l''undervolt ou l''overclocking de la carte, puis fais une installation propre du pilote.' }

        # ---- Disques ----
        @{ Source = 'disk'; Id = 7; Gravite = 'Grave'; Nom = 'Zone abîmée sur un disque'
            Texte = 'Un disque n''arrive plus à lire une partie de ses données.'; Faire = 'Copie tout de suite tes fichiers importants ailleurs, puis regarde l''état du disque avec CrystalDiskInfo.' }
        @{ Source = 'disk'; Id = 51; Gravite = 'Surveiller'; Nom = 'Erreur de lecture sur un disque'
            Texte = 'Le plus souvent, une clé USB ou un disque externe débranché pendant qu''il servait.'; Faire = 'Si aucun disque n''a été débranché, regarde son état avec CrystalDiskInfo.' }
        @{ Source = 'disk'; Id = 157; Gravite = 'Normal'; Nom = 'Disque débranché sans prévenir'; Texte = 'Une clé USB ou un disque externe a été retiré sans « Éjecter ».' }
        @{ Source = 'disk'; Gravite = 'Surveiller'; Nom = 'Un disque a eu du mal à répondre'
            Texte = 'Windows a dû recommencer une lecture ou une écriture.'; Faire = 'Si ça revient souvent, contrôle le câble et l''état du disque avec CrystalDiskInfo.' }
        @{ Source = 'storahci', 'stornvme', 'iaStorA', 'iaStorAC', 'iaStorVD', 'amd_sata', 'amdsata', 'nvme', 'secnvme'; Gravite = 'Surveiller'; Nom = 'Un disque n''a pas répondu'
            Texte = 'Windows a dû relancer la liaison avec un disque. Le PC peut se figer quelques secondes.'; Faire = 'Mets à jour le micrologiciel du SSD et le BIOS. Pour un disque SATA, change le câble.' }
        @{ Source = 'Ntfs', 'Microsoft-Windows-Ntfs'; Id = 50, 57, 137, 140; Gravite = 'Surveiller'; Nom = 'Écriture interrompue sur un disque'
            Texte = 'Le plus souvent, une clé USB ou un disque externe retiré sans « Éjecter ».'; Faire = 'Si aucun disque n''a été débranché, regarde son état avec CrystalDiskInfo.' }
        @{ Source = 'Ntfs', 'Microsoft-Windows-Ntfs'; Id = 130, 132, 210; Gravite = 'Normal'; Nom = 'Windows a réparé un disque'; Texte = 'Une petite erreur dans l''organisation des fichiers, trouvée et corrigée toute seule.' }
        @{ Source = 'Ntfs', 'Microsoft-Windows-Ntfs'; Id = 7, 55, 98, 131, 150, 162, 163, 211; Gravite = 'Grave'; Nom = 'Fichiers abîmés sur un disque'
            Texte = 'Windows a trouvé une erreur dans l''organisation des fichiers d''un disque.'; Faire = 'Fais un clic droit sur le disque, Propriétés, Outils, puis « Vérifier ».' }
        @{ Source = 'Microsoft-Windows-Kernel-Processor-Power'; Id = 37; Gravite = 'Surveiller'; Nom = 'Processeur ralenti par le BIOS'
            Texte = 'Le BIOS limite la vitesse du processeur, souvent à cause de la chaleur ou de l''alimentation. C''est courant sur un portable.'; Faire = 'Sur un PC fixe, contrôle la température du processeur et les limites de puissance du BIOS.' }

        # ---- Applis et services ----
        @{ Source = 'Application Error'; Id = 1000; Sujet = 0; Gravite = 'Surveiller'; Nom = '{0} a planté'
            Texte = 'Le programme s''est fermé à cause d''une erreur.'; Faire = 'Mets-le à jour ou réinstalle-le. Si plusieurs jeux différents plantent, pense plutôt à la mémoire, au pilote graphique ou à un undervolt.' }
        @{ Source = 'Application Hang'; Id = 1002; Sujet = 0; Gravite = 'Surveiller'; Nom = '{0} ne répondait plus'
            Texte = 'Le programme est resté figé et a été fermé.'; Faire = 'Rien à faire si c''est rare. Sinon, mets-le à jour.' }
        @{ Source = '.NET Runtime'; Id = 1026; Sujet = 0; Motif = 'Application\s*:\s*(.+?)\s*(?:[\r\n]|$)'; Gravite = 'Surveiller'; Nom = '{0} a planté (.NET)'
            Texte = 'Le programme s''est fermé à cause d''une erreur qu''il n''avait pas prévue.'; Faire = 'Mets-le à jour ou réinstalle-le.' }
        @{ Source = 'Service Control Manager'; Id = 7031, 7034; Sujet = 0; Gravite = 'Surveiller'; Souvent = 3; Nom = 'Le service {0} s''est arrêté tout seul'
            Texte = 'Un programme qui tourne en arrière-plan s''est fermé sans prévenir. Souvent, il redémarre seul.'; Faire = 'Si le logiciel concerné marche mal, réinstalle-le. Sinon, laisse comme ça.' }
        @{ Source = 'Service Control Manager'; Id = 7009, 7011; Sujet = 1; Gravite = 'Surveiller'; Souvent = 3; Nom = 'Le service {0} a été trop lent'
            Texte = 'Il n''a pas répondu assez vite, en général pendant un démarrage chargé.'; Faire = 'Rien à faire si le logiciel concerné marche.' }
        @{ Source = 'Service Control Manager'; Id = 7000, 7001, 7022, 7023, 7024, 7026, 7038; Sujet = 0; Gravite = 'Surveiller'; Souvent = 3; Nom = 'Le service {0} n''a pas marché'
            Texte = 'Windows n''a pas pu le démarrer, ou il s''est arrêté sur une erreur. C''est normal pour un service que tu as désactivé.'; Faire = 'Si le logiciel concerné marche mal, réinstalle-le.' }
        @{ Source = 'Microsoft-Windows-WindowsUpdateClient'; Id = 20; Gravite = 'Surveiller'; Nom = 'Une mise à jour de Windows a échoué'
            Texte = 'Windows réessaie tout seul.'; Faire = 'Si la même mise à jour échoue sans arrêt, lance l''utilitaire de résolution des problèmes de Windows Update.' }
        @{ Source = 'BTHUSB', 'BTHMINI'; Gravite = 'Surveiller'; Souvent = 3; Nom = 'Le Bluetooth a eu une erreur'
            Texte = 'L''adaptateur Bluetooth n''a pas répondu.'; Faire = 'Si tes appareils se déconnectent, mets à jour son pilote depuis le site de la carte mère.' }
        @{ Source = 'Microsoft-Windows-DNS-Client'; Id = 1014; Gravite = 'Surveiller'; Souvent = 10; Nom = 'Internet n''a pas répondu'
            Texte = 'Une adresse n''a pas été trouvée à temps : petite coupure, ou box en train de redémarrer.'; Faire = 'Si c''est fréquent, redémarre ta box ou change de serveur DNS.' }
        @{ Source = 'Microsoft-Windows-DriverFrameworks-UserMode'; Gravite = 'Surveiller'; Souvent = 3; Nom = 'Un pilote d''appareil a été relancé'
            Texte = 'Souvent un appareil USB : Windows a relancé son pilote.'; Faire = 'Si un appareil se déconnecte, change-le de prise USB.' }
        @{ Source = 'MsiInstaller'; Sujet = 0; Motif = 'Produ(?:ct|it)\s*:\s*(.+?)\s+--'; Gravite = 'Normal'; Nom = 'Installation ratée {0}'
            Texte = 'Un programme n''a pas pu s''installer, se mettre à jour ou se retirer.' }

        # ---- Bruit habituel : présent sur presque tous les PC ----
        @{ Source = 'Microsoft-Windows-DistributedCOM', 'DCOM'; Gravite = 'Normal'; Nom = 'Autorisations internes de Windows (DCOM)'
            Texte = 'Présent sur tous les PC. Microsoft conseille de l''ignorer : Windows essaie d''abord une façon de faire, puis une autre.' }
        @{ Source = 'Microsoft-Windows-Perflib', 'Microsoft-Windows-PerfNet', 'Microsoft-Windows-LoadPerf', 'Microsoft-Windows-PerfOS', 'Microsoft-Windows-PerfProc', 'Microsoft-Windows-PerfDisk', 'Perflib'; Gravite = 'Normal'; Nom = 'Compteurs de performance'
            Texte = 'Un compteur utilisé par les outils de mesure n''a pas répondu. Sans effet sur le PC.' }
        @{ Source = 'Microsoft-Windows-MSDTC', 'Microsoft-Windows-MSDTC Client', 'Microsoft-Windows-MSDTC Client 2', 'MSDTC', 'MSDTC Client'; Gravite = 'Normal'; Nom = 'Coordinateur de transactions (MSDTC)'
            Texte = 'Sert aux serveurs de bases de données. Sans effet sur un PC de jeu.' }
        @{ Source = 'VSS', 'volsnap'; Gravite = 'Normal'; Nom = 'Copies de sauvegarde de Windows (VSS)'
            Texte = 'Arrive quand le PC s''éteint pendant une copie. Sans effet, sauf si tes points de restauration échouent.' }
        @{ Source = 'SideBySide'; Gravite = 'Normal'; Nom = 'Un programme mal préparé'
            Texte = 'Un fichier demande un composant qui n''est pas installé. Si une appli refuse de s''ouvrir, réinstalle-la. Sinon, ignore.' }
        @{ Source = 'Microsoft-Windows-User Profiles Service', 'Microsoft-Windows-User Profile Service'; Gravite = 'Normal'; Nom = 'Fermeture de ta session'
            Texte = 'Un programme utilisait encore tes réglages pendant l''arrêt. Windows s''en est occupé.' }
        @{ Source = 'Microsoft-Windows-Search', 'Windows Search Service'; Gravite = 'Normal'; Nom = 'Recherche Windows'
            Texte = 'L''index de recherche a eu un souci et se répare seul. Ton mode Jeu le met aussi en pause.' }
        @{ Source = 'Microsoft-Windows-RestartManager'; Gravite = 'Normal'; Nom = 'Une appli n''a pas été rouverte après une installation'; Texte = 'Une installation a voulu fermer puis rouvrir un programme, sans y arriver.' }
        @{ Source = 'Microsoft-Windows-Defrag'; Gravite = 'Normal'; Nom = 'Optimisation d''un disque ignorée'; Texte = 'Ce disque ne peut pas être optimisé, par exemple une petite partition système.' }
        @{ Source = 'VBScriptDeprecationAlert'; Gravite = 'Normal'; Nom = 'VBScript va disparaître'; Texte = 'Un programme utilise encore un vieux composant que Microsoft va retirer. Rien à faire.' }
        @{ Source = 'winsrvext', 'Winsrv', 'Microsoft-Windows-Winsrv', 'User32'; Gravite = 'Normal'; Nom = 'Une appli a retardé l''arrêt du PC'; Texte = 'Elle était encore ouverte quand tu as éteint.' }
        @{ Source = 'Microsoft-Windows-TPM-WMI'; Gravite = 'Normal'; Nom = 'Clés de démarrage à renouveler'
            Texte = 'Windows veut remplacer les anciens certificats Secure Boot du BIOS. Il le fait avec ses mises à jour, parfois après une mise à jour du BIOS.' }
        @{ Source = 'Microsoft-Windows-Kernel-PnP'; Gravite = 'Normal'; Nom = 'Un pilote chargé en retard'; Texte = 'Au démarrage, un appareil n''était pas prêt. Windows réessaie tout seul.' }
        @{ Source = 'Microsoft-Windows-Kernel-EventTracing'; Gravite = 'Normal'; Nom = 'Enregistrement interne arrêté'; Texte = 'Un journal technique de Windows était plein ou déjà ouvert.' }
        @{ Source = 'Microsoft-Windows-FilterManager'; Gravite = 'Normal'; Nom = 'Filtre de disque non utilisé'; Texte = 'Un antivirus ou un outil n''a pas pu surveiller un disque particulier. Sans effet.' }
        @{ Source = 'Microsoft-Windows-Time-Service', 'W32Time'; Gravite = 'Normal'; Nom = 'Mise à l''heure'; Texte = 'Windows n''a pas pu joindre le serveur de l''heure. Il réessaie plus tard.' }
        @{ Source = 'Microsoft-Windows-DeviceSetupManager'; Gravite = 'Normal'; Nom = 'Informations d''appareil introuvables'; Texte = 'Windows n''a pas pu télécharger l''image ou la description d''un appareil.' }
        @{ Source = 'Microsoft-Windows-Security-SPP', 'SecurityCenter', 'Microsoft-Windows-WMI', 'WinMgmt', 'Microsoft-Windows-CAPI2', 'ESENT', 'Microsoft-Windows-CertificateServicesClient-AutoEnrollment', 'Microsoft-Windows-CertificateServicesClient-CertEnroll', 'LsaSrv', 'Microsoft-Windows-LSA'; Gravite = 'Normal'; Nom = 'Entretien interne de Windows'
            Texte = 'Une tâche de fond de Windows a échoué une fois. Elle recommence toute seule.' }
        @{ Source = 'Microsoft-Windows-Hyper-V-Hypervisor', 'Microsoft-Windows-Hyper-V-VmSwitch', 'Microsoft-Windows-Hyper-V-Netvsc', 'Microsoft-Windows-IsolatedUserMode'; Gravite = 'Normal'; Nom = 'Virtualisation de Windows'; Texte = 'Message du système de virtualisation. Sans effet en jeu.' }
    )

    # Écrans bleus les plus courants. Nom : à chercher sur Internet. Texte : ce que ça veut dire.
    #   Genre : quoi essayer quand aucun pilote ne ressort du rapport (EcransBleus.psd1). Faire : à essayer d'abord, propre à ce code.
    Codes = @{
        '0x19'  = @{ Nom = 'BAD_POOL_HEADER'; Texte = 'un pilote ou la mémoire (RAM)'; Genre = 'Pilote' }
        '0x4E'  = @{ Nom = 'PFN_LIST_CORRUPT'; Texte = 'la mémoire (RAM) : teste sans EXPO ou XMP'; Genre = 'Memoire' }
        '0x7B'  = @{ Nom = 'INACCESSIBLE_BOOT_DEVICE'; Texte = 'le disque de Windows, ou un réglage du disque changé dans le BIOS'; Genre = 'Disque' }
        '0xBE'  = @{ Nom = 'ATTEMPTED_WRITE_TO_READONLY_MEMORY'; Texte = 'un pilote'; Genre = 'Pilote' }
        '0xC4'  = @{ Nom = 'DRIVER_VERIFIER_DETECTED_VIOLATION'; Texte = 'un pilote pris en faute par le vérificateur de Windows'; Genre = 'Pilote' }
        '0xC5'  = @{ Nom = 'DRIVER_CORRUPTED_EXPOOL'; Texte = 'un pilote'; Genre = 'Pilote' }
        '0xE2'  = @{ Nom = 'MANUALLY_INITIATED_CRASH'; Texte = 'un plantage déclenché exprès, au clavier ou par un outil'; Genre = 'Pilote' }
        '0xEA'  = @{ Nom = 'THREAD_STUCK_IN_DEVICE_DRIVER'; Texte = 'la carte graphique ou son pilote'; Genre = 'Graphique' }
        '0xF4'  = @{ Nom = 'CRITICAL_OBJECT_TERMINATION'; Texte = 'un disque qui n''a pas répondu, ou un fichier de Windows abîmé'; Genre = 'Disque' }
        '0xFC'  = @{ Nom = 'ATTEMPTED_EXECUTE_OF_NOEXECUTE_MEMORY'; Texte = 'un pilote ou la mémoire (RAM)'; Genre = 'Pilote' }
        '0x10D' = @{ Nom = 'WDF_VIOLATION'; Texte = 'le pilote d''un appareil, souvent USB'; Genre = 'Usb' }
        '0x113' = @{ Nom = 'VIDEO_DXGKRNL_FATAL_ERROR'; Texte = 'la carte graphique ou son pilote'; Genre = 'Graphique' }
        '0x117' = @{ Nom = 'VIDEO_TDR_TIMEOUT_DETECTED'; Texte = 'la carte graphique ou son pilote'; Genre = 'Graphique' }
        '0x12B' = @{ Nom = 'FAULTY_HARDWARE_CORRUPTED_PAGE'; Texte = 'la mémoire (RAM) : teste sans EXPO ou XMP'; Genre = 'Memoire' }
        '0x144' = @{ Nom = 'BUGCODE_USB3_DRIVER'; Texte = 'un appareil USB ou son pilote'; Genre = 'Usb' }
        '0x15F' = @{ Nom = 'CONNECTED_STANDBY_WATCHDOG_TIMEOUT_LIVEDUMP'; Texte = 'un pilote resté bloqué pendant la veille'; Genre = 'Pilote' }
        '0xC000021A' = @{ Nom = 'WINLOGON_FATAL_ERROR'; Texte = 'un fichier de Windows abîmé'; Genre = 'Windows' }
        '0xA'   = @{ Nom = 'IRQL_NOT_LESS_OR_EQUAL'; Texte = 'un pilote ou la mémoire (RAM)'; Genre = 'Pilote' }
        '0x1A'  = @{ Nom = 'MEMORY_MANAGEMENT'; Texte = 'la mémoire (RAM) : teste sans EXPO ou XMP'; Genre = 'Memoire' }
        '0x1E'  = @{ Nom = 'KMODE_EXCEPTION_NOT_HANDLED'; Texte = 'un pilote'; Genre = 'Pilote' }
        '0x24'  = @{ Nom = 'NTFS_FILE_SYSTEM'; Texte = 'le disque ou ses fichiers'; Genre = 'Disque' }
        '0x3B'  = @{ Nom = 'SYSTEM_SERVICE_EXCEPTION'; Texte = 'un pilote, souvent celui de la carte graphique'; Genre = 'Pilote' }
        '0x50'  = @{ Nom = 'PAGE_FAULT_IN_NONPAGED_AREA'; Texte = 'la mémoire (RAM) ou un pilote'; Genre = 'Memoire' }
        '0x7A'  = @{ Nom = 'KERNEL_DATA_INPAGE_ERROR'; Texte = 'un disque qui n''a pas répondu'; Genre = 'Disque' }
        '0x7E'  = @{ Nom = 'SYSTEM_THREAD_EXCEPTION_NOT_HANDLED'; Texte = 'un pilote'; Genre = 'Pilote' }
        '0x9F'  = @{ Nom = 'DRIVER_POWER_STATE_FAILURE'; Texte = 'un pilote resté bloqué pendant une mise en veille, un réveil ou un arrêt'; Genre = 'Pilote'
            Faire = @(
                @{ Nom = 'Mets à jour le réseau, le Wi-Fi et la carte graphique'; Detail = 'Ce sont les appareils que Windows endort et réveille le plus souvent.'; Bouton = 'Voir les mises à jour'; Onglet = 'OngletMaj' }
                @{ Nom = 'Débranche les appareils USB dont tu ne te sers pas'; Detail = 'Si ça ne recommence plus, rebranche-les un par un.' }
            )
        }
        '0xC2'  = @{ Nom = 'BAD_POOL_CALLER'; Texte = 'un pilote'; Genre = 'Pilote' }
        '0xD1'  = @{ Nom = 'DRIVER_IRQL_NOT_LESS_OR_EQUAL'; Texte = 'un pilote, souvent réseau ou USB'; Genre = 'Pilote' }
        '0xEF'  = @{ Nom = 'CRITICAL_PROCESS_DIED'; Texte = 'un fichier de Windows abîmé ou un disque fatigué'; Genre = 'Windows' }
        '0x101' = @{ Nom = 'CLOCK_WATCHDOG_TIMEOUT'; Texte = 'le processeur : undervolt ou overclocking trop poussé'; Genre = 'Materiel' }
        '0x109' = @{ Nom = 'CRITICAL_STRUCTURE_CORRUPTION'; Texte = 'la mémoire (RAM) ou un programme qui modifie Windows'; Genre = 'Memoire' }
        '0x116' = @{ Nom = 'VIDEO_TDR_FAILURE'; Texte = 'la carte graphique ou son pilote'; Genre = 'Graphique' }
        '0x119' = @{ Nom = 'VIDEO_SCHEDULER_INTERNAL_ERROR'; Texte = 'la carte graphique ou son pilote'; Genre = 'Graphique' }
        '0x124' = @{ Nom = 'WHEA_UNCORRECTABLE_ERROR'; Texte = 'le matériel : processeur, mémoire ou tension trop basse'; Genre = 'Materiel' }
        '0x133' = @{ Nom = 'DPC_WATCHDOG_VIOLATION'; Texte = 'un pilote trop lent, souvent celui d''un disque ou du réseau'; Genre = 'Pilote' }
        '0x139' = @{ Nom = 'KERNEL_SECURITY_CHECK_FAILURE'; Texte = 'un pilote ou la mémoire (RAM)'; Genre = 'Pilote' }
        '0x13A' = @{ Nom = 'KERNEL_MODE_HEAP_CORRUPTION'; Texte = 'un pilote'; Genre = 'Pilote' }
        '0x154' = @{ Nom = 'UNEXPECTED_STORE_EXCEPTION'; Texte = 'le disque ou la mémoire (RAM)'; Genre = 'Disque' }
    }
}
