# Les services de Windows que l'onglet Applis propose de couper. Services.ps1 ne montre que ceux de ce PC, et que Windows laisse changer.
# Ne sont pas ici : ceux dont Windows a besoin pour démarrer, se connecter, afficher ou se protéger, et ceux qu'un réglage d'Opti Monor gère déjà
# (télémétrie, recherche, mises à jour, imprimante, Bluetooth, Bureau à distance, Xbox : Reglages.psd1).
#   Noms : le ou les services. Avis : Inutile (presque personne ne s'en sert) ou Usage (dépend de toi).
@{
    Windows = @(
        @{ Id = 'Cartes'; Noms = 'MapsBroker'; Nom = 'Cartes téléchargées'; Avis = 'Inutile'; Texte = 'Met à jour les cartes hors connexion de l''appli Cartes de Windows.' }
        @{ Id = 'Demo'; Noms = 'RetailDemo'; Nom = 'Mode démonstration de magasin'; Avis = 'Inutile'; Texte = 'Fait tourner la démo des PC exposés en magasin.' }
        @{ Id = 'Fax'; Noms = 'Fax'; Nom = 'Fax'; Avis = 'Inutile'; Texte = 'Envoie et reçoit des fax.' }
        @{ Id = 'Insider'; Noms = 'wisvc'; Nom = 'Windows Insider'; Avis = 'Inutile'; Texte = 'Sert à recevoir les versions d''essai de Windows. À garder si tu es inscrit au programme Insider.' }
        @{ Id = 'Inventaire'; Noms = 'InventorySvc'; Nom = 'Inventaire de compatibilité'; Avis = 'Inutile'; Texte = 'Fait la liste de tes programmes et pilotes pour Microsoft, avant une grande mise à jour de Windows.' }
        @{ Id = 'Portefeuille'; Noms = 'WalletService'; Nom = 'Portefeuille Windows'; Avis = 'Inutile'; Texte = 'Un ancien portefeuille de Microsoft, presque plus utilisé.' }
        @{ Id = 'Paiement'; Noms = 'SEMgrSvc'; Nom = 'Paiement sans contact (NFC)'; Avis = 'Inutile'; Texte = 'Paiement avec la puce NFC du PC. Un PC de bureau n''en a pas.' }
        @{ Id = 'Telephone'; Noms = 'PhoneSvc', 'SmsRouter', 'autotimesvc'; Nom = 'Téléphone et SMS'; Avis = 'Inutile'; Texte = 'Pour les PC avec une carte SIM. À garder si tu passes tes appels avec Mobile connecté.' }
        @{ Id = 'RegistreDistance'; Noms = 'RemoteRegistry'; Nom = 'Registre à distance'; Avis = 'Inutile'; Texte = 'Laisse un autre PC du réseau changer les réglages profonds de celui-ci. Désactivé, c''est plus sûr.' }
        @{ Id = 'CartePuce'; Noms = 'SCardSvr', 'ScDeviceEnum', 'SCPolicySvc', 'CertPropSvc'; Nom = 'Cartes à puce'; Avis = 'Inutile'; Texte = 'Lecteurs de cartes à puce, surtout en entreprise. À garder si tu te connectes avec une carte ou une clé de sécurité à puce.' }
        @{ Id = 'BranchCache'; Noms = 'PeerDistSvc'; Nom = 'BranchCache'; Avis = 'Inutile'; Texte = 'Partage des téléchargements entre les PC d''une entreprise.' }
        @{ Id = 'DossiersTravail'; Noms = 'workfolderssvc'; Nom = 'Dossiers de travail'; Avis = 'Inutile'; Texte = 'Synchronise des fichiers avec le serveur d''une entreprise.' }
        @{ Id = 'HorsConnexion'; Noms = 'CscService'; Nom = 'Fichiers hors connexion'; Avis = 'Inutile'; Texte = 'Garde une copie des dossiers réseau d''une entreprise.' }
        @{ Id = 'LecteurMultimedia'; Noms = 'WMPNetworkSvc'; Nom = 'Partage du Lecteur Windows Media'; Avis = 'Inutile'; Texte = 'Partage ta musique et tes vidéos avec d''autres appareils du réseau.' }
        @{ Id = 'Parental'; Noms = 'WpcMonSvc'; Nom = 'Contrôle parental'; Avis = 'Usage'; Texte = 'À garder si un compte enfant est surveillé sur ce PC.' }
        @{ Id = 'Position'; Noms = 'lfsvc'; Nom = 'Position géographique'; Avis = 'Usage'; Texte = 'Donne ta position aux applis : météo, cartes, « Localiser mon appareil ».' }
        @{ Id = 'PointAcces'; Noms = 'icssvc'; Nom = 'Point d''accès mobile'; Avis = 'Usage'; Texte = 'Partage la connexion de ce PC en Wi-Fi.' }
        @{ Id = 'Biometrie'; Noms = 'WbioSrvc'; Nom = 'Visage et empreinte (Windows Hello)'; Avis = 'Usage'; Texte = 'À garder si tu ouvres ta session avec ton visage ou ton doigt. Le code PIN marche sans.' }
        @{ Id = 'Scanner'; Noms = 'stisvc', 'WiaRpc'; Nom = 'Scanners et appareils photo'; Avis = 'Usage'; Texte = 'À garder si tu numérises des papiers, ou si tu branches un appareil photo.' }
        @{ Id = 'Capteurs'; Noms = 'SensorService', 'SensrSvc', 'SensorDataService'; Nom = 'Capteurs'; Avis = 'Usage'; Texte = 'Rotation de l''écran et luminosité automatique, sur les portables et les tablettes. Rien à perdre sur un PC de bureau.' }
        @{ Id = 'Liens'; Noms = 'TrkWks'; Nom = 'Suivi des raccourcis'; Avis = 'Usage'; Texte = 'Retrouve le fichier d''un raccourci quand tu l''as déplacé. Sans lui, un raccourci peut ne plus trouver son fichier.' }
        @{ Id = 'Compatibilite'; Noms = 'PcaSvc'; Nom = 'Aide à la compatibilité'; Avis = 'Usage'; Texte = 'Repère les vieux programmes qui marchent mal et propose une solution. Peut servir pour d''anciens jeux.' }
        @{ Id = 'WebDav'; Noms = 'WebClient'; Nom = 'Dossiers WebDAV'; Avis = 'Usage'; Texte = 'Ouvre un dossier d''un site Internet ou d''un NAS comme un disque.' }
        @{ Id = 'Donnees'; Noms = 'DusmSvc'; Nom = 'Consommation des données'; Avis = 'Usage'; Texte = 'Compte ce que chaque appli télécharge, dans les Paramètres de Windows.' }
    )
}
